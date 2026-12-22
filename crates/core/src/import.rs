//! Reads Markdown or plain text: first-level headings start chapters.

use crate::document::{Block, Run};

pub struct Imported { pub title: String, pub blocks: Vec<Block> }

/// `untitled` names text that stands before the first heading.
pub fn markdown(source: &str, untitled: &str) -> Vec<Imported> {
    let source = source.trim_start_matches('\u{feff}').replace("\r\n", "\n");
    // A file with one "# Title" and several "## Chapter" lines is a book title with chapters.
    let first = source.lines().filter(|l| l.starts_with("# ")).count();
    let second = source.lines().filter(|l| l.starts_with("## ")).count();
    let mark = if first <= 1 && second > 1 { "## " } else { "# " };

    let mut chapters: Vec<Imported> = vec![];
    let mut paragraph: Vec<String> = vec![];
    let mut quoted = false;
    fn flush(chapters: &mut Vec<Imported>, lines: &mut Vec<String>, quoted: bool, untitled: &str) {
        if lines.is_empty() {
            return;
        }
        let mut text = String::new();
        for l in lines.drain(..) {
            if !text.is_empty() && !text.ends_with('\n') {
                text.push(' ');
            }
            match l.strip_suffix("  ").or(l.strip_suffix('\\')) {
                Some(hard) => { text.push_str(hard.trim_end()); text.push('\n') }
                None => text.push_str(l.trim()),
            }
        }
        let p = Block::Paragraph(inline(text.trim_end()));
        push(chapters, untitled, if quoted { Block::Quote(vec![p]) } else { p });
    }
    fn push(chapters: &mut Vec<Imported>, untitled: &str, block: Block) {
        if chapters.is_empty() {
            chapters.push(Imported { title: untitled.into(), blocks: vec![] });
        }
        chapters.last_mut().unwrap().blocks.push(block);
    }

    for line in source.lines() {
        let bare = line.trim();
        let title = line.strip_prefix(mark);
        if title.is_some() || bare.is_empty() || bare.starts_with('#') || matches!(bare.replace(' ', "").as_str(), "***" | "---" | "___" | "* * *") {
            flush(&mut chapters, &mut paragraph, quoted, untitled);
            quoted = false;
            if let Some(t) = title {
                chapters.push(Imported { title: unescape(t.trim()), blocks: vec![] });
            } else if bare.starts_with('#') {
                let level = bare.chars().take_while(|c| *c == '#').count();
                let rest = &bare[level..];
                if rest.starts_with(' ') && level <= 6 {
                    // The book title above "##" chapters is not a chapter of its own.
                    if !(mark == "## " && level == 1) {
                        push(&mut chapters, untitled, Block::Heading((level as u8).clamp(2, 3), inline(rest.trim())));
                    }
                } else {
                    paragraph.push(line.to_string());
                }
            } else if !bare.is_empty() {
                push(&mut chapters, untitled, Block::SceneBreak);
            }
            continue;
        }
        let (now_quoted, content) = match line.trim_start().strip_prefix('>') { Some(q) => (true, q.strip_prefix(' ').unwrap_or(q)), None => (false, line) };
        if now_quoted != quoted {
            flush(&mut chapters, &mut paragraph, quoted, untitled);
            quoted = now_quoted;
        }
        paragraph.push(content.to_string());
    }
    flush(&mut chapters, &mut paragraph, quoted, untitled);
    chapters
}

fn unescape(s: &str) -> String {
    let mut out = String::new();
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\\' && chars.peek().is_some_and(char::is_ascii_punctuation) { out.push(chars.next().unwrap()) } else { out.push(c) }
    }
    out
}

/// **bold**, *italic*, ~~strike~~ and backslash escapes. A star without a partner stays a star.
fn inline(text: &str) -> Vec<Run> {
    let chars: Vec<char> = text.chars().collect();
    let mut runs: Vec<Run> = vec![];
    let mut now = Run::default();
    let mut i = 0;
    let closes = |from: usize, mark: &[char]| (from..chars.len()).any(|k| chars[k..].starts_with(mark) && chars[k - 1] != '\\' && !chars[k - 1].is_whitespace());
    while i < chars.len() {
        if chars[i] == '\\' && chars.get(i + 1).is_some_and(char::is_ascii_punctuation) {
            now.text.push(chars[i + 1]);
            i += 2;
            continue;
        }
        let mark: &[char] = if chars[i..].starts_with(&['*', '*']) { &['*', '*'] } else if chars[i..].starts_with(&['~', '~']) { &['~', '~'] } else if chars[i] == '*' { &['*'] } else { &[] };
        if !mark.is_empty() {
            let on = match mark { ['*', '*'] => now.bold, ['~', '~'] => now.strike, _ => now.italic };
            let next = i + mark.len();
            if on || (chars.get(next).is_some_and(|c| !c.is_whitespace()) && closes(next + 1, mark)) {
                let mut following = Run { text: String::new(), ..now.clone() };
                match mark { ['*', '*'] => following.bold = !on, ['~', '~'] => following.strike = !on, _ => following.italic = !on }
                if !now.text.is_empty() { runs.push(now) }
                now = following;
                i = next;
                continue;
            }
        }
        now.text.push(chars[i]);
        i += 1;
    }
    if !now.text.is_empty() { runs.push(now) }
    runs
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn headings_make_chapters_and_formatting_is_read() {
        let c = markdown("Önsöz satırı\ndevamı\n\n# Bir\n\n**Kalın** ve *eğik* \\*yıldız\\* 2 * 3\n\n***\n\n> Alıntı\n\n### Ara\n\n# İki", "Giriş");
        assert_eq!(c.iter().map(|x| x.title.as_str()).collect::<Vec<_>>(), ["Giriş", "Bir", "İki"]);
        assert_eq!(c[0].blocks, [Block::Paragraph(vec![Run { text: "Önsöz satırı devamı".into(), ..Default::default() }])]);
        let Block::Paragraph(r) = &c[1].blocks[0] else { panic!() };
        assert!(r[0].bold && r[2].italic);
        assert_eq!(r[3].text, " *yıldız* 2 * 3");
        assert_eq!(c[1].blocks[1], Block::SceneBreak);
        assert!(matches!(c[1].blocks[2], Block::Quote(_)) && matches!(c[1].blocks[3], Block::Heading(3, _)));
        assert!(c[2].blocks.is_empty());
    }

    #[test]
    fn book_title_above_second_level_chapters_is_skipped() {
        let c = markdown("# Kitap\n\n## A\n\nx\n\n## B\n\ny", "-");
        assert_eq!(c.iter().map(|x| x.title.as_str()).collect::<Vec<_>>(), ["A", "B"]);
    }

    #[test]
    fn plain_text_becomes_one_chapter_and_unclosed_marks_stay() {
        let c = markdown("\u{feff}a **b\r\n\r\nc", "T");
        assert_eq!((c.len(), c[0].blocks.len()), (1, 2));
        assert_eq!(c[0].blocks[0], Block::Paragraph(vec![Run { text: "a **b".into(), ..Default::default() }]));
        assert!(markdown("", "T").is_empty());
    }
}
