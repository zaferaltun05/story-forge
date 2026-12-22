//! EPUB 3, Markdown and plain text.

use crate::book::{Book, Info};
use crate::document::{self, Block, Run};
use crate::{fail, Result};
use serde::Deserialize;
use std::io::{Cursor, Write};
use std::path::Path;
use zip::write::SimpleFileOptions;

#[derive(Debug, Clone, Copy, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    Epub,
    Markdown,
    Text,
}

/// Writes next to the target first; an existing file is replaced only by a complete one.
pub fn write(book: &Book, format: Format, path: &Path) -> Result<()> {
    if path == book.path {
        return fail("invalid", "path");
    }
    let info = book.info()?;
    let chapters: Vec<(String, Vec<Block>)> = book
        .chapters()?
        .into_iter()
        .map(|c| Ok((c.title, document::parse(&book.chapter(c.id)?.doc)?)))
        .collect::<Result<_>>()?;
    if chapters.is_empty() {
        return fail("nothingToExport", "");
    }
    let bytes = match format {
        Format::Epub => epub(&info, &chapters)?,
        Format::Markdown => markdown(&info, &chapters).into_bytes(),
        Format::Text => plain(&info, &chapters).into_bytes(),
    };
    let mut part = path.as_os_str().to_owned();
    part.push(".part");
    std::fs::write(&part, bytes)?;
    std::fs::rename(&part, path).inspect_err(|_| {
        let _ = std::fs::remove_file(&part);
    })?;
    Ok(())
}

// ---- Markdown -------------------------------------------------------------------------------------

pub fn markdown(info: &Info, chapters: &[(String, Vec<Block>)]) -> String {
    let mut out = format!("# {}\n\n", escape_md(&info.title));
    if !info.author.is_empty() {
        out.push_str(&format!("*{}*\n\n", escape_md(&info.author)));
    }
    for (title, blocks) in chapters {
        out.push_str(&format!("## {}\n\n", escape_md(title)));
        out.push_str(&md_blocks(blocks));
        out.push_str("\n\n");
    }
    out.trim_end().to_string() + "\n"
}

/// Blocks separated by one empty line, without a line end at the end.
fn md_blocks(blocks: &[Block]) -> String {
    let parts: Vec<String> = blocks
        .iter()
        .filter_map(|b| {
            Some(match b {
                Block::Paragraph(r) if r.is_empty() => return None,
                Block::Paragraph(r) => md_runs(r),
                Block::Heading(level, r) => format!("{} {}", "#".repeat(usize::from(*level).clamp(2, 5) + 1), md_runs(r).replace('\n', " ")),
                Block::SceneBreak => "***".into(),
                Block::Quote(inner) => md_blocks(inner).split('\n').map(|l| if l.is_empty() { ">".into() } else { format!("> {l}") }).collect::<Vec<_>>().join("\n"),
                Block::List { ordered, items } => items
                    .iter()
                    .enumerate()
                    .map(|(i, item)| {
                        let sign = if *ordered { format!("{}. ", i + 1) } else { "- ".into() };
                        let pad = format!("\n{}", " ".repeat(sign.len()));
                        sign + &md_blocks(item).replace('\n', &pad).replace(&format!("{pad}\n"), "\n\n")
                    })
                    .collect::<Vec<_>>()
                    .join("\n"),
            })
        })
        .collect();
    parts.join("\n\n")
}

fn md_runs(runs: &[Run]) -> String {
    let mut out = String::new();
    for r in runs {
        if r.text == "\n" {
            out.push_str("\\\n");
            continue;
        }
        // Markers must touch the text, so spaces at the edges stay outside. Underline has no Markdown form.
        let core = r.text.trim();
        if core.is_empty() || !(r.bold || r.italic || r.strike) {
            out.push_str(&escape_md(&r.text));
            continue;
        }
        let start = r.text.len() - r.text.trim_start().len();
        let marks = [("**", r.bold), ("*", r.italic), ("~~", r.strike)];
        out.push_str(&r.text[..start]);
        marks.iter().filter(|m| m.1).for_each(|m| out.push_str(m.0));
        out.push_str(&escape_md(core));
        marks.iter().rev().filter(|m| m.1).for_each(|m| out.push_str(m.0));
        out.push_str(&r.text[start + core.len()..]);
    }
    // A line that starts like a list, heading or quote would be read as one.
    out.split('\n').map(guard_start).collect::<Vec<_>>().join("\n")
}

fn guard_start(line: &str) -> String {
    let first = line.trim_start();
    let at = line.len() - first.len();
    let digits = first.chars().take_while(char::is_ascii_digit).count();
    let mut out = line.to_string();
    if first.starts_with(['#', '>', '+', '-']) {
        out.insert(at, '\\');
    } else if digits > 0 && first[digits..].starts_with(['.', ')']) {
        out.insert(at + digits, '\\');
    }
    out
}

fn escape_md(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        if matches!(c, '\\' | '*' | '_' | '`' | '[' | ']' | '<' | '~') {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

// ---- plain text -----------------------------------------------------------------------------------

pub fn plain(info: &Info, chapters: &[(String, Vec<Block>)]) -> String {
    let mut out = format!("{}\n", info.title);
    if !info.author.is_empty() {
        out.push_str(&format!("{}\n", info.author));
    }
    for (title, blocks) in chapters {
        out.push_str(&format!("\n\n{title}\n\n"));
        txt_blocks(blocks, "", &mut out);
    }
    // A byte order mark lets old Windows programs recognise UTF-8.
    format!("\u{feff}{}\r\n", out.trim_end().replace('\n', "\r\n"))
}

fn txt_blocks(blocks: &[Block], indent: &str, out: &mut String) {
    for b in blocks {
        match b {
            Block::Paragraph(r) | Block::Heading(_, r) => {
                let text: String = r.iter().map(|x| x.text.as_str()).collect();
                if !text.is_empty() {
                    out.push_str(&format!("{indent}{}\n\n", text.replace('\n', &format!("\n{indent}"))));
                }
            }
            Block::SceneBreak => out.push_str("* * *\n\n"),
            Block::Quote(inner) => txt_blocks(inner, &format!("{indent}    "), out),
            Block::List { ordered, items } => {
                for (i, item) in items.iter().enumerate() {
                    let mut body = String::new();
                    txt_blocks(item, "", &mut body);
                    let sign = if *ordered { format!("{}. ", i + 1) } else { "- ".into() };
                    out.push_str(&format!("{indent}{sign}{}\n", body.trim_end()));
                }
                out.push('\n');
            }
        }
    }
}

// ---- EPUB -----------------------------------------------------------------------------------------

const STYLE: &str = "body{margin:0 5%;line-height:1.5}
h1{text-align:center;margin:3em 0 2em;font-weight:normal}
h2,h3{margin:1.5em 0 .5em}
p{margin:0;text-indent:1.4em;text-align:justify}
h1+p,h2+p,h3+p,hr+p,blockquote p,li p{text-indent:0}
hr{border:0;margin:1.5em auto;text-align:center}
hr::after{content:'* * *'}
blockquote{margin:1em 1.4em}
.title{text-align:center;margin-top:30%}
.title h1{margin:0 0 1em}
.title p{text-indent:0;text-align:center}
";

const CONTAINER: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container"><rootfiles><rootfile full-path="EPUB/package.opf" media-type="application/oebps-package+xml"/></rootfiles></container>
"#;

pub fn epub(info: &Info, chapters: &[(String, Vec<Block>)]) -> Result<Vec<u8>> {
    let tr = info.language == "tr";
    let lang = if tr { "tr" } else { "en" };
    let (contents, title_page) = if tr { ("İçindekiler", "Kapak") } else { ("Contents", "Title page") };
    let title = xml(&info.title);
    let author = xml(info.author.trim());
    let page = |head: &str, body: &str, kind: &str| {
        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE html>
<html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops" lang="{lang}" xml:lang="{lang}">
<head><title>{head}</title><link rel="stylesheet" type="text/css" href="style.css"/></head>
<body epub:type="{kind}">
{body}
</body>
</html>
"#
        )
    };
    let names: Vec<String> = chapters.iter().enumerate().map(|(i, c)| if c.0.trim().is_empty() { format!("{}", i + 1) } else { xml(&c.0) }).collect();
    let file = |i: usize| format!("chapter-{:03}.xhtml", i + 1);

    let creator = if author.is_empty() { String::new() } else { format!("<dc:creator>{author}</dc:creator>") };
    let modified = chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ");
    let manifest: String = (0..chapters.len()).map(|i| format!("<item id=\"c{i}\" href=\"{}\" media-type=\"application/xhtml+xml\"/>\n", file(i))).collect();
    let spine: String = (0..chapters.len()).map(|i| format!("<itemref idref=\"c{i}\"/>")).collect();
    let package = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<package xmlns="http://www.idpf.org/2007/opf" version="3.0" unique-identifier="id" xml:lang="{lang}">
<metadata xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:identifier id="id">urn:storyforge:{:016x}</dc:identifier><dc:title>{title}</dc:title><dc:language>{lang}</dc:language>{creator}<meta property="dcterms:modified">{modified}</meta></metadata>
<manifest>
<item id="nav" href="nav.xhtml" media-type="application/xhtml+xml" properties="nav"/>
<item id="css" href="style.css" media-type="text/css"/>
<item id="title" href="title.xhtml" media-type="application/xhtml+xml"/>
{manifest}</manifest>
<spine><itemref idref="title"/>{spine}</spine>
</package>
"#,
        identity(info)
    );
    let entries: String = names.iter().enumerate().map(|(i, n)| format!("<li><a href=\"{}\">{n}</a></li>\n", file(i))).collect();
    let nav = format!("<nav epub:type=\"toc\" id=\"toc\"><h1>{contents}</h1>\n<ol>\n<li><a href=\"title.xhtml\">{title_page}</a></li>\n{entries}</ol></nav>");
    let by = if author.is_empty() { String::new() } else { format!("<p>{author}</p>") };

    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let stored = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    let packed = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    // The standard wants this entry first and uncompressed.
    zip.start_file("mimetype", stored)?;
    zip.write_all(b"application/epub+zip")?;
    let mut add = |name: &str, text: &str| -> Result<()> {
        zip.start_file(name, packed)?;
        Ok(zip.write_all(text.as_bytes())?)
    };
    add("META-INF/container.xml", CONTAINER)?;
    add("EPUB/package.opf", &package)?;
    add("EPUB/nav.xhtml", &page(contents, &nav, "frontmatter"))?;
    add("EPUB/style.css", STYLE)?;
    add("EPUB/title.xhtml", &page(&title, &format!("<section class=\"title\"><h1>{title}</h1>{by}</section>"), "frontmatter"))?;
    for (i, (_, blocks)) in chapters.iter().enumerate() {
        let mut body = format!("<section epub:type=\"chapter\"><h1>{}</h1>\n", names[i]);
        html(blocks, &mut body);
        body.push_str("</section>");
        add(&format!("EPUB/{}", file(i)), &page(&names[i], &body, "bodymatter"))?;
    }
    Ok(zip.finish()?.into_inner())
}

/// Stays the same for the same title and author, so readers replace the old copy (FNV-1a).
fn identity(info: &Info) -> u64 {
    format!("{}\n{}", info.title, info.author).bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3))
}

fn html(blocks: &[Block], out: &mut String) {
    for b in blocks {
        match b {
            Block::Paragraph(r) if r.is_empty() => {}
            Block::Paragraph(r) => out.push_str(&format!("<p>{}</p>\n", html_runs(r))),
            Block::Heading(level, r) => {
                let l = (*level).clamp(2, 3);
                out.push_str(&format!("<h{l}>{}</h{l}>\n", html_runs(r)));
            }
            Block::SceneBreak => out.push_str("<hr/>\n"),
            Block::Quote(inner) => {
                out.push_str("<blockquote>\n");
                html(inner, out);
                out.push_str("</blockquote>\n");
            }
            Block::List { ordered, items } => {
                let tag = if *ordered { "ol" } else { "ul" };
                out.push_str(&format!("<{tag}>\n"));
                for item in items {
                    out.push_str("<li>");
                    html(item, out);
                    out.push_str("</li>\n");
                }
                out.push_str(&format!("</{tag}>\n"));
            }
        }
    }
}

fn html_runs(runs: &[Run]) -> String {
    runs.iter()
        .map(|r| {
            let mut t = xml(&r.text).replace('\n', "<br/>");
            for (tag, on) in [("s", r.strike), ("u", r.underline), ("em", r.italic), ("strong", r.bold)] {
                if on {
                    t = format!("<{tag}>{t}</{tag}>");
                }
            }
            t
        })
        .collect()
}

/// Escapes markup and drops control characters, which XML does not allow at all.
fn xml(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\u{fffe}' | '\u{ffff}' => {}
            c if c.is_control() && !matches!(c, '\n' | '\t') => {}
            c => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;

    fn run(t: &str) -> Run {
        Run { text: t.into(), ..Default::default() }
    }
    fn para(t: &str) -> Block {
        Block::Paragraph(vec![run(t)])
    }
    fn info() -> Info {
        Info { title: "Gün & <Gece>".into(), author: "Ş. Yazar".into(), language: "tr".into(), ..Default::default() }
    }
    fn sample() -> Vec<(String, Vec<Block>)> {
        vec![
            (
                "Bir \"iki\"".into(),
                vec![
                    Block::Paragraph(vec![run("— Gel, dedi "), Run { italic: true, ..run("usulca ") }, run("*yıldız* <b>\u{1}")]),
                    Block::SceneBreak,
                    Block::Quote(vec![para("alıntı"), para("iki")]),
                    Block::List { ordered: true, items: vec![vec![para("elma")], vec![para("ayva")]] },
                    para("1. değil"),
                    Block::Paragraph(vec![run("satır"), run("\n"), run("sonu")]),
                ],
            ),
            ("".into(), vec![Block::Paragraph(vec![])]),
        ]
    }

    #[test]
    fn markdown_can_be_read_back() {
        let text = markdown(&info(), &sample()[..1]);
        for part in ["— Gel, dedi *usulca* \\*yıldız\\*", "\n1. elma\n2. ayva\n", "\n1\\. değil\n", "> alıntı\n>\n> iki\n"] {
            assert!(text.contains(part), "{part:?} in\n{text}");
        }
        let two = [
            ("A".to_string(), vec![Block::Paragraph(vec![run("x"), Run { bold: true, ..run("y") }]), Block::SceneBreak, Block::Quote(vec![para("q *")])]),
            ("B".into(), vec![Block::Paragraph(vec![run("- z"), run("\n"), run("# w")])]),
        ];
        let back = crate::import::markdown(&markdown(&Info { author: String::new(), ..info() }, &two), "-");
        assert_eq!(back.len(), 2);
        assert_eq!(back[0].blocks, two[0].1);
        assert_eq!(document::plain(&back[1].blocks), "- z\n# w");
    }

    #[test]
    fn plain_text_has_windows_lines_and_no_marks() {
        let text = plain(&info(), &sample());
        assert!(text.starts_with("\u{feff}Gün & <Gece>\r\nŞ. Yazar\r\n"));
        assert!(text.contains("* * *\r\n") && text.contains("    alıntı\r\n") && !text.replace("\r\n", "").contains('\n'));
    }

    #[test]
    fn epub_has_the_required_structure_and_escapes_text() {
        let bytes = epub(&info(), &sample()).unwrap();
        // The first entry must be readable at a fixed place in the file.
        assert_eq!(&bytes[30..58], b"mimetypeapplication/epub+zip");
        let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
        let mut read = |n: &str| {
            let mut s = String::new();
            zip.by_name(n).unwrap().read_to_string(&mut s).unwrap();
            s
        };
        let c = read("EPUB/chapter-001.xhtml");
        assert!(c.contains("<h1>Bir &quot;iki&quot;</h1>") && c.contains("<em>usulca </em>*yıldız* &lt;b&gt;</p>") && c.contains("satır<br/>sonu"), "{c}");
        assert!(read("EPUB/package.opf").contains("<dc:title>Gün &amp; &lt;Gece&gt;</dc:title><dc:language>tr</dc:language>"));
        assert!(read("EPUB/nav.xhtml").contains("<a href=\"chapter-002.xhtml\">2</a>"), "a chapter without a title gets its number");
    }
}
