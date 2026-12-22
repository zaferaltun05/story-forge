//! Counting and searching that respect Turkish letters.

/// Number of words. Apostrophes and hyphens inside a word do not split it: "Ayşe'nin", "e-posta".
pub fn words(text: &str) -> u32 {
    let mut count = 0;
    let mut inside = false;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c.is_alphanumeric() {
            if !inside {
                count += 1;
            }
            inside = true;
        } else if !(inside && matches!(c, '\'' | '’' | '-' | '\u{301}' | '\u{307}') && chars.peek().is_some_and(|n| n.is_alphanumeric())) {
            inside = false;
        }
    }
    count
}

/// Lower case for searching. In Turkish I becomes ı and İ becomes i. One character stays one character.
pub fn fold(c: char, turkish: bool) -> char {
    match c {
        'I' if turkish => 'ı',
        'İ' => 'i',
        '’' => '\'',
        _ => c.to_lowercase().next().unwrap_or(c),
    }
}

/// Character positions (not bytes) of every match, ignoring case.
pub fn find_all(text: &str, query: &str, turkish: bool) -> Vec<usize> {
    let hay: Vec<char> = text.chars().map(|c| fold(c, turkish)).collect();
    let needle: Vec<char> = query.chars().map(|c| fold(c, turkish)).collect();
    let mut found = Vec::new();
    if needle.is_empty() || needle.len() > hay.len() {
        return found;
    }
    let mut i = 0;
    while i + needle.len() <= hay.len() {
        if hay[i..i + needle.len()] == needle[..] {
            found.push(i);
            i += needle.len();
        } else {
            i += 1;
        }
    }
    found
}

/// How often a name is mentioned. Case matters ("Can" is a person, "can" is a word) and the name must stand
/// alone or be followed by an apostrophe, as Turkish suffixes on names are.
pub fn mentions(text: &str, name: &str) -> u32 {
    let name = name.trim();
    if name.is_empty() {
        return 0;
    }
    text.match_indices(name)
        .filter(|(at, _)| {
            !text[..*at].chars().next_back().is_some_and(char::is_alphanumeric)
                && !text[at + name.len()..].chars().next().is_some_and(char::is_alphanumeric)
        })
        .count() as u32
}

/// The match with a little text on both sides.
pub fn excerpt(text: &str, at: usize, len: usize) -> (String, String, String) {
    const AROUND: usize = 45;
    let chars: Vec<char> = text.chars().collect();
    let piece = |a: usize, b: usize| chars[a..b].iter().map(|c| if *c == '\n' { ' ' } else { *c }).collect::<String>();
    let mut start = at.saturating_sub(AROUND);
    let mut end = (at + len + AROUND).min(chars.len());
    // Begin and end at a whole word where there is one.
    if start > 0 {
        start = (start..at).find(|&i| chars[i - 1].is_whitespace()).unwrap_or(start);
    }
    if end < chars.len() {
        end = (at + len..=end).rev().find(|&i| chars[i].is_whitespace()).unwrap_or(end);
    }
    let mut before = piece(start, at);
    let mut after = piece(at + len, end);
    if start > 0 {
        before.insert(0, '…');
    }
    if end < chars.len() {
        after.push('…');
    }
    (before, piece(at, at + len), after)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_are_counted_like_a_reader_would() {
        for (text, n) in [
            ("", 0),
            ("Ayşe'nin e-postası geldi.", 3),
            ("— Gel, dedi. — Neden?", 3),
            ("I don’t know…", 3),
            ("1923 yılında, saat 9'da", 4),
            ("a - b -- c", 3),
            ("son'\nilk", 2),
        ] {
            assert_eq!(words(text), n, "{text}");
        }
    }

    #[test]
    fn turkish_search_keeps_dotted_and_dotless_i_apart() {
        assert_eq!(find_all("IŞIK ışık", "ışık", true), [0, 5]);
        assert_eq!(find_all("İzmir izmir", "İZMİR", true), [0, 6]);
        assert!(find_all("ılık", "ilik", true).is_empty());
        assert_eq!(find_all("INK ink", "ink", false), [0, 4]);
    }

    #[test]
    fn names_match_with_suffixes_but_not_inside_words() {
        assert_eq!(mentions("Can geldi. Can'ın canı sıkkındı; Canan güldü, Can’a baktı.", "Can"), 3);
        assert_eq!(mentions("Mehmet Can", " Mehmet Can "), 1);
        assert_eq!(mentions("x", " "), 0);
    }

    #[test]
    fn excerpt_never_cuts_a_letter() {
        let text = "ğ".repeat(100) + "ŞŞ" + &"ı".repeat(100);
        let (before, hit, after) = excerpt(&text, 100, 2);
        assert_eq!((before.chars().count(), hit.as_str(), after.chars().count()), (46, "ŞŞ", 46));
    }

    #[test]
    fn excerpt_shows_whole_words() {
        let text = "sekiz harf ".repeat(10) + "IŞIK" + &" dokuz kelime".repeat(10);
        let (before, _, after) = excerpt(&text, 110, 4);
        assert!(before.starts_with("…sekiz") || before.starts_with("…harf"), "{before}");
        assert!(after.ends_with("dokuz…") || after.ends_with("kelime…"), "{after}");
    }
}
