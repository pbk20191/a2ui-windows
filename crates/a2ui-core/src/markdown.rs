//! The "simple Markdown" of the basic catalog's `Text`: headings, paragraphs, bullet and
//! numbered lists, block quotes, fenced code, and inline bold, italic, strikethrough and code.
//! HTML, images and links are not supported by the catalog: a link shows its label only, and
//! everything else is shown as written.
//!
//! The parser is line based and never recurses; unmatched markers are literal text.

#[derive(Clone, Debug, PartialEq)]
pub enum BlockKind {
    Paragraph,
    Heading(u8),
    Bullet,
    Numbered(u32),
    Quote,
    Code,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Span {
    pub text: String,
    pub bold: bool,
    pub italic: bool,
    pub strike: bool,
    pub code: bool,
}

impl Span {
    fn plain(&self) -> bool {
        !(self.bold || self.italic || self.strike || self.code)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Block {
    pub kind: BlockKind,
    /// For `Code`, one span per line.
    pub spans: Vec<Span>,
}

/// True when the text renders as a single run of unformatted text (possibly a heading), so a
/// plain text element is enough.
pub fn is_plain(blocks: &[Block]) -> bool {
    match blocks {
        [] => true,
        [block] => {
            matches!(block.kind, BlockKind::Paragraph | BlockKind::Heading(_)) && block.spans.iter().all(Span::plain)
        }
        _ => false,
    }
}

/// Plain text of a block (spans joined).
pub fn text_of(block: &Block) -> String {
    block.spans.iter().map(|s| s.text.as_str()).collect()
}

pub fn parse(text: &str) -> Vec<Block> {
    let mut blocks = Vec::new();
    // Block being collected: kind and its raw text.
    let mut open: Option<(BlockKind, String)> = None;
    let mut code: Option<Vec<String>> = None;

    let flush = |open: &mut Option<(BlockKind, String)>, blocks: &mut Vec<Block>| {
        if let Some((kind, raw)) = open.take() {
            blocks.push(Block { kind, spans: inlines(raw.trim()) });
        }
    };

    for line in text.lines() {
        let trimmed = line.trim_start();
        if let Some(lines) = code.as_mut() {
            if trimmed.starts_with("```") {
                let spans = lines.drain(..).map(|text| Span { text, code: true, ..Span::default() }).collect();
                blocks.push(Block { kind: BlockKind::Code, spans });
                code = None;
            } else {
                lines.push(line.to_string());
            }
            continue;
        }
        if trimmed.starts_with("```") {
            flush(&mut open, &mut blocks);
            code = Some(Vec::new());
            continue;
        }
        if trimmed.is_empty() {
            flush(&mut open, &mut blocks);
            continue;
        }
        if let Some((kind, rest)) = block_start(trimmed) {
            flush(&mut open, &mut blocks);
            if matches!(kind, BlockKind::Heading(_)) {
                blocks.push(Block { kind, spans: inlines(rest.trim()) });
            } else {
                open = Some((kind, rest.to_string()));
            }
            continue;
        }
        // Continuation of the open block (a soft line break reads as a space).
        match open.as_mut() {
            Some((_, raw)) => {
                raw.push(' ');
                raw.push_str(trimmed);
            }
            None => open = Some((BlockKind::Paragraph, trimmed.to_string())),
        }
    }
    if let Some(lines) = code {
        // Unclosed fence: keep what was written.
        let spans = lines.into_iter().map(|text| Span { text, code: true, ..Span::default() }).collect();
        blocks.push(Block { kind: BlockKind::Code, spans });
    }
    flush(&mut open, &mut blocks);
    blocks
}

/// Recognizes the start of a heading, list item or quote; returns the kind and the rest.
fn block_start(line: &str) -> Option<(BlockKind, &str)> {
    let hashes = line.chars().take_while(|c| *c == '#').count();
    if (1..=6).contains(&hashes) && line[hashes..].starts_with(' ') {
        return Some((BlockKind::Heading(hashes as u8), &line[hashes + 1..]));
    }
    for marker in ["- ", "* ", "+ "] {
        if let Some(rest) = line.strip_prefix(marker) {
            return Some((BlockKind::Bullet, rest));
        }
    }
    if let Some(rest) = line.strip_prefix("> ").or_else(|| (line == ">").then_some("")) {
        return Some((BlockKind::Quote, rest));
    }
    let digits = line.chars().take_while(char::is_ascii_digit).count();
    if (1..=9).contains(&digits) {
        let rest = &line[digits..];
        if (rest.starts_with(". ") || rest.starts_with(") "))
            && let Ok(n) = line[..digits].parse() {
                return Some((BlockKind::Numbered(n), &rest[2..]));
            }
    }
    None
}

#[derive(Clone, Copy)]
enum Mark {
    Bold,
    Italic,
    Strike,
}

impl Mark {
    fn flag(self, span: &mut Span) -> &mut bool {
        match self {
            Mark::Bold => &mut span.bold,
            Mark::Italic => &mut span.italic,
            Mark::Strike => &mut span.strike,
        }
    }
}

/// Inline formatting of one block's text.
fn inlines(text: &str) -> Vec<Span> {
    let chars: Vec<char> = text.chars().collect();
    let mut spans = Vec::new();
    let mut style = Span::default();
    let mut i = 0;

    let flush = |spans: &mut Vec<Span>, style: &mut Span| {
        if !style.text.is_empty() {
            spans.push(style.clone());
            style.text.clear();
        }
    };
    let find = |from: usize, marker: &[char]| -> Option<usize> {
        (from..chars.len().saturating_sub(marker.len() - 1)).find(|&j| chars[j..j + marker.len()] == *marker)
    };

    while i < chars.len() {
        let c = chars[i];
        let next = chars.get(i + 1).copied();
        if c == '\\' && next.is_some_and(|n| n.is_ascii_punctuation()) {
            style.text.push(next.unwrap());
            i += 2;
            continue;
        }
        if c == '`'
            && let Some(end) = find(i + 1, &['`']) {
                flush(&mut spans, &mut style);
                let text: String = chars[i + 1..end].iter().collect();
                spans.push(Span { text, code: true, ..style.clone() });
                i = end + 1;
                continue;
            }
        if c == '[' {
            // [label](url) → label
            if let Some(close) = find(i + 1, &[']', '('])
                && let Some(end) = find(close + 2, &[')']) {
                    style.text.extend(&chars[i + 1..close]);
                    i = end + 1;
                    continue;
                }
        }
        // Delimiters: "**"/"__" bold, "~~" strike, "*"/"_" italic.
        let double = next == Some(c) && matches!(c, '*' | '_' | '~');
        if double || matches!(c, '*' | '_') {
            let marker: &[char] = if double { &chars[i..i + 2] } else { &chars[i..i + 1] };
            let prev = i.checked_sub(1).map(|p| chars[p]);
            let after = chars.get(i + marker.len()).copied();
            // Snake_case words keep their underscores.
            let intraword = c == '_' && prev.is_some_and(char::is_alphanumeric) && after.is_some_and(char::is_alphanumeric);
            let mark = match (c, double) {
                ('~', _) => Mark::Strike,
                (_, true) => Mark::Bold,
                (_, false) => Mark::Italic,
            };
            if !intraword {
                let on = *mark.flag(&mut style);
                let opens = !on && after.is_some_and(|a| !a.is_whitespace()) && find(i + marker.len() + 1, marker).is_some();
                if on || opens {
                    flush(&mut spans, &mut style);
                    *mark.flag(&mut style) = !on;
                    i += marker.len();
                    continue;
                }
            }
        }
        style.text.push(c);
        i += 1;
    }
    flush(&mut spans, &mut style);
    spans
}

#[cfg(test)]
mod tests {
    use super::*;

    fn styled(blocks: &[Block]) -> Vec<(String, bool, bool)> {
        blocks[0].spans.iter().map(|s| (s.text.clone(), s.bold, s.italic)).collect()
    }

    #[test]
    fn blocks_of_the_spec_example() {
        let blocks = parse("# Heading 1\n\nThis is **bold** text and *italic* text.\n\n- List item 1\n- List item 2\n\n[Link to Google](https://google.com)");
        let kinds: Vec<_> = blocks.iter().map(|b| b.kind.clone()).collect();
        assert_eq!(
            kinds,
            [BlockKind::Heading(1), BlockKind::Paragraph, BlockKind::Bullet, BlockKind::Bullet, BlockKind::Paragraph]
        );
        assert_eq!(
            styled(&blocks[1..]),
            [
                ("This is ".into(), false, false),
                ("bold".into(), true, false),
                (" text and ".into(), false, false),
                ("italic".into(), false, true),
                (" text.".into(), false, false)
            ]
        );
        assert_eq!(text_of(&blocks[4]), "Link to Google");
        assert!(!is_plain(&blocks));
    }

    #[test]
    fn unmatched_markers_and_snake_case_stay_literal() {
        let blocks = parse("2 * 3 = 6 and snake_case_name, a ** b");
        assert!(is_plain(&blocks));
        assert_eq!(text_of(&blocks[0]), "2 * 3 = 6 and snake_case_name, a ** b");
    }

    #[test]
    fn code_lists_and_soft_breaks() {
        let blocks = parse("1. first\n   wrapped\n2) second\n\n```\nlet x = 1;\n```\nUse `cargo build`.");
        assert_eq!(blocks[0].kind, BlockKind::Numbered(1));
        assert_eq!(text_of(&blocks[0]), "first wrapped");
        assert_eq!(blocks[1].kind, BlockKind::Numbered(2));
        assert_eq!(blocks[2].kind, BlockKind::Code);
        assert_eq!(blocks[2].spans[0].text, "let x = 1;");
        assert!(blocks[3].spans[1].code);
    }
}
