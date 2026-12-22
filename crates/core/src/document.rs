//! The chapter format: the JSON tree of the editor, read with a fixed set of known parts.

use crate::{fail, Result};
use serde_json::{json, Value};

pub const MAX_BYTES: usize = 20_000_000;
const MAX_DEPTH: usize = 40;

#[derive(Debug, Clone, PartialEq)]
pub enum Block {
    Paragraph(Vec<Run>),
    Heading(u8, Vec<Run>),
    Quote(Vec<Block>),
    List { ordered: bool, items: Vec<Vec<Block>> },
    SceneBreak,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Run {
    pub text: String,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strike: bool,
}

pub fn empty() -> String {
    json!({"type": "doc", "content": [{"type": "paragraph"}]}).to_string()
}

/// Reads editor JSON. Unknown parts are refused, because dropping them silently would lose text.
pub fn parse(source: &str) -> Result<Vec<Block>> {
    if source.len() > MAX_BYTES {
        return fail("chapterTooLarge", source.len());
    }
    let value: Value = serde_json::from_str(source).or_else(|e| fail("chapterInvalid", e))?;
    if value["type"] != "doc" {
        return fail("chapterInvalid", "doc");
    }
    blocks(&value, 0)
}

fn children(v: &Value) -> &[Value] {
    v["content"].as_array().map_or(&[], Vec::as_slice)
}

fn blocks(parent: &Value, depth: usize) -> Result<Vec<Block>> {
    if depth > MAX_DEPTH {
        return fail("chapterInvalid", "depth");
    }
    children(parent)
        .iter()
        .map(|v| {
            Ok(match v["type"].as_str().unwrap_or("") {
                "paragraph" => Block::Paragraph(runs(v)?),
                "heading" => Block::Heading(v["attrs"]["level"].as_u64().unwrap_or(2).clamp(1, 6) as u8, runs(v)?),
                "blockquote" => Block::Quote(blocks(v, depth + 1)?),
                "horizontalRule" => Block::SceneBreak,
                kind @ ("bulletList" | "orderedList") => Block::List {
                    ordered: kind == "orderedList",
                    items: children(v).iter().map(|item| blocks(item, depth + 1)).collect::<Result<_>>()?,
                },
                other => return fail("chapterInvalid", other),
            })
        })
        .collect()
}

fn runs(parent: &Value) -> Result<Vec<Run>> {
    children(parent)
        .iter()
        .map(|v| match v["type"].as_str().unwrap_or("") {
            "text" => {
                let has = |mark: &str| v["marks"].as_array().is_some_and(|m| m.iter().any(|x| x["type"] == mark));
                Ok(Run { text: v["text"].as_str().unwrap_or("").into(), bold: has("bold"), italic: has("italic"), underline: has("underline"), strike: has("strike") })
            }
            "hardBreak" => Ok(Run { text: "\n".into(), ..Default::default() }),
            other => fail("chapterInvalid", other),
        })
        .collect()
}

pub fn write(blocks: &[Block]) -> String {
    json!({"type": "doc", "content": if blocks.is_empty() { vec![json!({"type": "paragraph"})] } else { blocks.iter().map(value).collect() }}).to_string()
}

fn value(block: &Block) -> Value {
    match block {
        Block::Paragraph(r) => json!({"type": "paragraph", "content": inline(r)}),
        Block::Heading(level, r) => json!({"type": "heading", "attrs": {"level": level}, "content": inline(r)}),
        Block::Quote(b) => json!({"type": "blockquote", "content": b.iter().map(value).collect::<Vec<_>>()}),
        Block::SceneBreak => json!({"type": "horizontalRule"}),
        Block::List { ordered, items } => json!({
            "type": if *ordered { "orderedList" } else { "bulletList" },
            "content": items.iter().map(|i| json!({"type": "listItem", "content": i.iter().map(value).collect::<Vec<_>>()})).collect::<Vec<_>>(),
        }),
    }
}

fn inline(runs: &[Run]) -> Vec<Value> {
    let mut out = Vec::new();
    for r in runs {
        let marks: Vec<Value> = [("bold", r.bold), ("italic", r.italic), ("underline", r.underline), ("strike", r.strike)]
            .iter().filter(|m| m.1).map(|m| json!({"type": m.0})).collect();
        for (i, line) in r.text.split('\n').enumerate() {
            if i > 0 {
                out.push(json!({"type": "hardBreak"}));
            }
            if !line.is_empty() {
                out.push(if marks.is_empty() { json!({"type": "text", "text": line}) } else { json!({"type": "text", "text": line, "marks": marks}) });
            }
        }
    }
    out
}

/// One line per paragraph; used for counting and searching.
pub fn plain(blocks: &[Block]) -> String {
    let mut lines = Vec::new();
    collect(blocks, &mut lines);
    lines.join("\n")
}

fn collect(blocks: &[Block], lines: &mut Vec<String>) {
    for b in blocks {
        match b {
            Block::Paragraph(r) | Block::Heading(_, r) => lines.push(r.iter().map(|x| x.text.as_str()).collect()),
            Block::Quote(inner) => collect(inner, lines),
            Block::List { items, .. } => items.iter().for_each(|i| collect(i, lines)),
            Block::SceneBreak => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_known_part_survives_a_round_trip() {
        let run = |t: &str| Run { text: t.into(), ..Default::default() };
        let doc = vec![
            Block::Heading(2, vec![run("Baş")]),
            Block::Paragraph(vec![run("a "), Run { bold: true, italic: true, ..run("b") }, Run { underline: true, strike: true, ..run("c") }]),
            Block::Quote(vec![Block::Paragraph(vec![run("q")])]),
            Block::SceneBreak,
            Block::List { ordered: true, items: vec![vec![Block::Paragraph(vec![run("1")])], vec![Block::Paragraph(vec![run("2")])]] },
            Block::Paragraph(vec![]),
        ];
        assert_eq!(parse(&write(&doc)).unwrap(), doc);
        assert_eq!(plain(&doc), "Baş\na bc\nq\n1\n2\n");
    }

    #[test]
    fn broken_or_unknown_content_is_an_error_and_not_a_loss() {
        for bad in ["", "[]", r#"{"type":"x"}"#, r#"{"type":"doc","content":[{"type":"table"}]}"#, r#"{"type":"doc","content":[{"type":"paragraph","content":[{"type":"image"}]}]}"#] {
            assert_eq!(parse(bad).unwrap_err().key, "chapterInvalid", "{bad}");
        }
        let deep = r#"{"type":"doc","content":["#.to_string() + &r#"{"type":"blockquote","content":["#.repeat(60) + &"]}".repeat(60) + "]}";
        assert_eq!(parse(&deep).unwrap_err().key, "chapterInvalid");
        assert_eq!(parse(&empty()).unwrap(), [Block::Paragraph(vec![])]);
    }
}
