//! The A2UI regex dialect (A2UI v1.0 protocol, "The `regex` function"): a portable subset of
//! ECMAScript `Pattern` syntax in Unicode mode, a static safety check, and translation to
//! `fancy-regex` (which adds the lookahead and lookbehind the translation needs).
//!
//! The parser is a loop over code points with an explicit stack of open groups, and every
//! property the safety check needs (nullable, first characters, consumed characters, nested
//! unbounded quantifiers) is computed when a node is built, from its children's, so nothing
//! walks the tree recursively. Semantics follow the reference SDKs (`regex_subset.py`).

use std::cell::RefCell;
use std::collections::HashMap;

/// Patterns longer than this many code points are rejected.
pub const MAX_PATTERN: usize = 256;
/// Values longer than this many code points do not match (no error).
pub const MAX_VALUE: usize = 4096;
const MAX_BOUND: u32 = 65_535;
const MAX_CODE_POINT: u32 = 0x10_FFFF;

/// Why a pattern was rejected: the stable token the protocol defines.
pub type Rejection = &'static str;
pub const PATTERN_TOO_LONG: Rejection = "PATTERN_TOO_LONG";
pub const UNSUPPORTED_SYNTAX: Rejection = "UNSUPPORTED_SYNTAX";
pub const NESTED_QUANTIFIER: Rejection = "NESTED_QUANTIFIER";
pub const OVERLAPPING_ALTERNATION: Rejection = "OVERLAPPING_ALTERNATION";
pub const ADJACENT_OVERLAP: Rejection = "ADJACENT_OVERLAP";

/// Patterns already checked and compiled (or rejected), by pattern; at most 256 are kept.
#[derive(Default)]
pub struct RegexCache(HashMap<String, Result<fancy_regex::Regex, Rejection>>);

/// Whether `pattern` matches anywhere in `value` (search semantics). A value longer than
/// `MAX_VALUE` code points does not match. With a `cache`, a pattern is compiled once.
pub fn test(pattern: &str, value: &str, cache: Option<&RefCell<RegexCache>>) -> Result<bool, Rejection> {
    let compile = || translate(pattern).and_then(|source| fancy_regex::Regex::new(&source).map_err(|_| UNSUPPORTED_SYNTAX));
    let compiled = match cache {
        None => compile(),
        Some(cache) => {
            let mut cache = cache.borrow_mut();
            match cache.0.get(pattern) {
                Some(entry) => entry.clone(),
                None => {
                    if cache.0.len() >= 256 {
                        cache.0.clear();
                    }
                    let entry = compile();
                    cache.0.insert(pattern.to_string(), entry.clone());
                    entry
                }
            }
        }
    }?;
    if value.chars().count() > MAX_VALUE {
        return Ok(false);
    }
    // A backtracking limit hit counts as no match; the safety check makes it unlikely.
    Ok(compiled.is_match(value).unwrap_or(false))
}

/// Parses and checks `pattern`, returning the equivalent `fancy-regex` source.
pub fn translate(pattern: &str) -> Result<String, Rejection> {
    if pattern.chars().count() > MAX_PATTERN {
        return Err(PATTERN_TOO_LONG);
    }
    let tree = Parser::new(pattern).parse().map_err(|_| UNSUPPORTED_SYNTAX)?;
    if tree.nested {
        Err(NESTED_QUANTIFIER)
    } else if tree.overlapping {
        Err(OVERLAPPING_ALTERNATION)
    } else if tree.adjacent {
        Err(ADJACENT_OVERLAP)
    } else {
        Ok(tree.out)
    }
}

// ---------------------------------------------------------------------------------------------
// Code point sets: sorted, merged, inclusive ranges without surrogates.

type Ranges = Vec<(u32, u32)>;

const DIGIT: &[(u32, u32)] = &[(0x30, 0x39)];
const WORD: &[(u32, u32)] = &[(0x30, 0x39), (0x41, 0x5A), (0x5F, 0x5F), (0x61, 0x7A)];
const SPACE: &[(u32, u32)] = &[
    (0x09, 0x0D),
    (0x20, 0x20),
    (0xA0, 0xA0),
    (0x1680, 0x1680),
    (0x2000, 0x200A),
    (0x2028, 0x2029),
    (0x202F, 0x202F),
    (0x205F, 0x205F),
    (0x3000, 0x3000),
    (0xFEFF, 0xFEFF),
];
const LINE_TERMINATORS: &[(u32, u32)] = &[(0x0A, 0x0A), (0x0D, 0x0D), (0x2028, 0x2029)];

fn normalize(mut ranges: Ranges) -> Ranges {
    let mut split = Vec::with_capacity(ranges.len());
    for (start, end) in ranges.drain(..) {
        if start > end {
            continue;
        }
        if end < 0xD800 || start > 0xDFFF {
            split.push((start, end));
            continue;
        }
        if start < 0xD800 {
            split.push((start, 0xD7FF));
        }
        if end > 0xDFFF {
            split.push((0xE000, end));
        }
    }
    split.sort_unstable();
    let mut merged: Ranges = Vec::with_capacity(split.len());
    for (start, end) in split {
        match merged.last_mut() {
            Some(last) if start <= last.1 + 1 => last.1 = last.1.max(end),
            _ => merged.push((start, end)),
        }
    }
    merged
}

fn complement(ranges: &[(u32, u32)]) -> Ranges {
    let excluded = normalize(ranges.iter().copied().chain([(0xD800, 0xDFFF)]).collect());
    let mut result = Vec::new();
    let mut cursor = 0;
    for (start, end) in excluded {
        if start > cursor {
            result.push((cursor, start - 1));
        }
        cursor = end + 1;
    }
    if cursor <= MAX_CODE_POINT {
        result.push((cursor, MAX_CODE_POINT));
    }
    normalize(result)
}

fn union(sets: impl IntoIterator<Item = Ranges>) -> Ranges {
    normalize(sets.into_iter().flatten().collect())
}

fn overlap(a: &[(u32, u32)], b: &[(u32, u32)]) -> bool {
    let (mut i, mut j) = (0, 0);
    while i < a.len() && j < b.len() {
        if a[i].1 < b[j].0 {
            i += 1;
        } else if b[j].1 < a[i].0 {
            j += 1;
        } else {
            return true;
        }
    }
    false
}

// ---------------------------------------------------------------------------------------------
// Nodes, with the analysis computed from their children.

#[derive(Clone, Default)]
struct Node {
    /// `fancy-regex` source.
    out: String,
    /// A single character set (no wrapping needed before a quantifier).
    is_set: bool,
    /// A group (no wrapping needed before a quantifier).
    is_group: bool,
    /// An anchor or lookahead (cannot be quantified).
    is_assertion: bool,
    nullable: bool,
    /// Code points that can start a non-empty match.
    first: Ranges,
    /// Code points consumed anywhere outside lookaheads.
    chars: Ranges,
    /// Contains an unbounded quantifier (`*`, `+`, `{n,}`), lookaheads included.
    unbounded: bool,
    /// After unwrapping groups: the first sets of an alternation's branches.
    alternation: Option<Vec<Ranges>>,
    /// After unwrapping groups: an unbounded repetition, with the characters its body consumes.
    unbounded_repeat: Option<Ranges>,
    // Safety rule violations anywhere in the subtree.
    nested: bool,
    overlapping: bool,
    adjacent: bool,
}

impl Node {
    fn empty() -> Self {
        Self { nullable: true, ..Self::default() }
    }

    fn set(ranges: Ranges) -> Self {
        let out = if ranges.is_empty() {
            r"[^\x{0}-\x{10FFFF}]".to_string()
        } else {
            let mut out = String::from("[");
            for &(start, end) in &ranges {
                if start == end {
                    out.push_str(&format!(r"\x{{{start:X}}}"));
                } else {
                    out.push_str(&format!(r"\x{{{start:X}}}-\x{{{end:X}}}"));
                }
            }
            out.push(']');
            out
        };
        Self { out, is_set: true, first: ranges.clone(), chars: ranges, ..Self::default() }
    }

    fn anchor(out: String) -> Self {
        Self { out, is_assertion: true, nullable: true, ..Self::default() }
    }

    fn group(child: Node, capturing: bool) -> Self {
        Self {
            out: format!("{}{})", if capturing { "(" } else { "(?:" }, child.out),
            is_set: false,
            is_group: true,
            is_assertion: false,
            ..child
        }
    }

    fn lookahead(child: Node, negated: bool) -> Self {
        Self {
            out: format!("{}{})", if negated { "(?!" } else { "(?=" }, child.out),
            is_assertion: true,
            nullable: true,
            unbounded: child.unbounded,
            nested: child.nested,
            overlapping: child.overlapping,
            adjacent: child.adjacent,
            ..Self::default()
        }
    }

    fn repeat(child: Node, min: u32, max: Option<u32>, lazy: bool) -> Self {
        let quantifier = match (min, max) {
            (0, None) => "*".to_string(),
            (1, None) => "+".to_string(),
            (0, Some(1)) => "?".to_string(),
            (min, None) => format!("{{{min},}}"),
            (min, Some(max)) if min == max => format!("{{{min}}}"),
            (min, Some(max)) => format!("{{{min},{max}}}"),
        };
        let body = if child.is_set || child.is_group { child.out.clone() } else { format!("(?:{})", child.out) };
        let unbounded_body = max.is_none();
        let multi = max.is_none_or(|m| m > 1);
        let overlapping_alternation = unbounded_body
            && child.alternation.as_ref().is_some_and(|firsts| {
                firsts.iter().enumerate().any(|(i, a)| firsts[i + 1..].iter().any(|b| overlap(a, b)))
            });
        let consumed = max != Some(0);
        Self {
            out: format!("{body}{quantifier}{}", if lazy { "?" } else { "" }),
            nullable: min == 0 || child.nullable,
            first: if consumed { child.first.clone() } else { Vec::new() },
            chars: if consumed { child.chars.clone() } else { Vec::new() },
            unbounded: unbounded_body || child.unbounded,
            unbounded_repeat: unbounded_body.then(|| child.chars.clone()),
            nested: child.nested || (multi && child.unbounded),
            overlapping: child.overlapping || overlapping_alternation,
            adjacent: child.adjacent,
            ..Self::default()
        }
    }

    fn concat(items: Vec<Node>) -> Self {
        match items.len() {
            0 => return Self::empty(),
            1 => return items.into_iter().next().unwrap(),
            _ => {}
        }
        let mut first = Vec::new();
        for item in &items {
            first.extend(item.first.iter().copied());
            if !item.nullable {
                break;
            }
        }
        // Rule 4: an unbounded repetition followed, across nullable items only, by another
        // whose characters overlap.
        let adjacent_here = items.iter().enumerate().any(|(i, x)| {
            let Some(x_chars) = &x.unbounded_repeat else { return false };
            for y in &items[i + 1..] {
                if y.unbounded_repeat.as_ref().is_some_and(|y_chars| overlap(x_chars, y_chars)) {
                    return true;
                }
                if !y.nullable {
                    break;
                }
            }
            false
        });
        Self {
            out: items.iter().map(|i| i.out.as_str()).collect(),
            nullable: items.iter().all(|i| i.nullable),
            first: normalize(first),
            chars: union(items.iter().map(|i| i.chars.clone())),
            unbounded: items.iter().any(|i| i.unbounded),
            nested: items.iter().any(|i| i.nested),
            overlapping: items.iter().any(|i| i.overlapping),
            adjacent: adjacent_here || items.iter().any(|i| i.adjacent),
            ..Self::default()
        }
    }

    fn alternation(branches: Vec<Node>) -> Self {
        if branches.len() == 1 {
            return branches.into_iter().next().unwrap();
        }
        Self {
            out: branches.iter().map(|b| b.out.as_str()).collect::<Vec<_>>().join("|"),
            nullable: branches.iter().any(|b| b.nullable),
            first: union(branches.iter().map(|b| b.first.clone())),
            chars: union(branches.iter().map(|b| b.chars.clone())),
            unbounded: branches.iter().any(|b| b.unbounded),
            alternation: Some(branches.iter().map(|b| b.first.clone()).collect()),
            nested: branches.iter().any(|b| b.nested),
            overlapping: branches.iter().any(|b| b.overlapping),
            adjacent: branches.iter().any(|b| b.adjacent),
            ..Self::default()
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Parser.

struct SyntaxError;

enum Opener {
    Top,
    Group { capturing: bool },
    Lookahead { negated: bool },
}

struct Frame {
    opener: Opener,
    branches: Vec<Node>,
    items: Vec<Node>,
}

impl Frame {
    fn new(opener: Opener) -> Self {
        Self { opener, branches: Vec::new(), items: Vec::new() }
    }

    fn close(mut self) -> (Opener, Node) {
        self.branches.push(Node::concat(self.items));
        (self.opener, Node::alternation(self.branches))
    }
}

enum Escape {
    Char(u32),
    Set(Ranges),
    Anchor(String),
}

const WORD_CLASS: &str = "[0-9A-Z_a-z]";

struct Parser {
    cps: Vec<u32>,
    pos: usize,
}

impl Parser {
    fn new(pattern: &str) -> Self {
        Self { cps: pattern.chars().map(u32::from).collect(), pos: 0 }
    }

    fn peek(&self, offset: usize) -> Option<u32> {
        self.cps.get(self.pos + offset).copied()
    }

    fn next(&mut self) -> Result<u32, SyntaxError> {
        let cp = self.peek(0).ok_or(SyntaxError)?;
        self.pos += 1;
        Ok(cp)
    }

    fn eat(&mut self, cp: u32) -> bool {
        if self.peek(0) == Some(cp) {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    fn parse(mut self) -> Result<Node, SyntaxError> {
        let mut stack = vec![Frame::new(Opener::Top)];
        while let Some(cp) = self.peek(0) {
            match char::from_u32(cp).unwrap_or('\0') {
                '|' => {
                    self.pos += 1;
                    let frame = stack.last_mut().unwrap();
                    let items = std::mem::take(&mut frame.items);
                    frame.branches.push(Node::concat(items));
                }
                '(' => {
                    self.pos += 1;
                    let opener = if self.eat('?' as u32) {
                        match char::from_u32(self.next()?).unwrap_or('\0') {
                            ':' => Opener::Group { capturing: false },
                            '=' => Opener::Lookahead { negated: false },
                            '!' => Opener::Lookahead { negated: true },
                            _ => return Err(SyntaxError),
                        }
                    } else {
                        Opener::Group { capturing: true }
                    };
                    stack.push(Frame::new(opener));
                }
                ')' => {
                    self.pos += 1;
                    if stack.len() == 1 {
                        return Err(SyntaxError);
                    }
                    let node = match stack.pop().unwrap().close() {
                        (Opener::Group { capturing }, body) => Node::group(body, capturing),
                        (Opener::Lookahead { negated }, body) => Node::lookahead(body, negated),
                        (Opener::Top, _) => unreachable!(),
                    };
                    self.push_term(stack.last_mut().unwrap(), node)?;
                }
                _ => {
                    let atom = self.atom()?;
                    self.push_term(stack.last_mut().unwrap(), atom)?;
                }
            }
        }
        if stack.len() != 1 {
            return Err(SyntaxError);
        }
        Ok(stack.pop().unwrap().close().1)
    }

    /// Adds an atom to the current alternative, with the quantifier that follows it.
    fn push_term(&mut self, frame: &mut Frame, atom: Node) -> Result<(), SyntaxError> {
        let Some(q) = self.peek(0).filter(|&q| is_quantifier_start(q)) else {
            frame.items.push(atom);
            return Ok(());
        };
        if atom.is_assertion {
            return Err(SyntaxError);
        }
        self.pos += 1;
        let (min, max) = match char::from_u32(q).unwrap_or('\0') {
            '*' => (0, None),
            '+' => (1, None),
            '?' => (0, Some(1)),
            _ => self.braced_bounds()?,
        };
        let lazy = self.eat('?' as u32);
        if self.peek(0).is_some_and(is_quantifier_start) {
            return Err(SyntaxError);
        }
        frame.items.push(Node::repeat(atom, min, max, lazy));
        Ok(())
    }

    fn braced_bounds(&mut self) -> Result<(u32, Option<u32>), SyntaxError> {
        let min = self.decimal().ok_or(SyntaxError)?;
        if self.eat('}' as u32) {
            return Ok((min, Some(min)));
        }
        if !self.eat(',' as u32) {
            return Err(SyntaxError);
        }
        if self.eat('}' as u32) {
            return Ok((min, None));
        }
        let max = self.decimal().ok_or(SyntaxError)?;
        if !self.eat('}' as u32) || max < min {
            return Err(SyntaxError);
        }
        Ok((min, Some(max)))
    }

    fn decimal(&mut self) -> Option<u32> {
        let start = self.pos;
        let mut value: u32 = 0;
        while let Some(d) = self.peek(0).and_then(|cp| char::from_u32(cp)?.to_digit(10)) {
            value = value.saturating_mul(10).saturating_add(d);
            self.pos += 1;
        }
        (self.pos > start && value <= MAX_BOUND).then_some(value)
    }

    fn atom(&mut self) -> Result<Node, SyntaxError> {
        let cp = self.next()?;
        Ok(match char::from_u32(cp).unwrap_or('\0') {
            '^' => Node::anchor(r"\A".to_string()),
            '$' => Node::anchor(r"\z".to_string()),
            '.' => Node::set(complement(LINE_TERMINATORS)),
            '[' => Node::set(self.class()?),
            '\\' => match self.escape(false)? {
                Escape::Char(c) => Node::set(vec![(c, c)]),
                Escape::Set(ranges) => Node::set(ranges),
                Escape::Anchor(out) => Node::anchor(out),
            },
            '{' | '}' | ']' | '*' | '+' | '?' => return Err(SyntaxError),
            _ => Node::set(normalize(vec![(cp, cp)])),
        })
    }

    fn escape(&mut self, in_class: bool) -> Result<Escape, SyntaxError> {
        let cp = self.next()?;
        let c = char::from_u32(cp).unwrap_or('\0');
        Ok(match c {
            'b' if in_class => Escape::Char(0x08),
            'b' => Escape::Anchor(word_boundary(false)),
            'B' if in_class => return Err(SyntaxError),
            'B' => Escape::Anchor(word_boundary(true)),
            'd' => Escape::Set(DIGIT.to_vec()),
            'D' => Escape::Set(complement(DIGIT)),
            'w' => Escape::Set(WORD.to_vec()),
            'W' => Escape::Set(complement(WORD)),
            's' => Escape::Set(SPACE.to_vec()),
            'S' => Escape::Set(complement(SPACE)),
            't' => Escape::Char(0x09),
            'n' => Escape::Char(0x0A),
            'v' => Escape::Char(0x0B),
            'f' => Escape::Char(0x0C),
            'r' => Escape::Char(0x0D),
            '0' if self.peek(0).is_some_and(|d| char::from_u32(d).is_some_and(|d| d.is_ascii_digit())) => {
                return Err(SyntaxError)
            }
            '0' => Escape::Char(0),
            '1'..='9' => return Err(SyntaxError),
            'x' => Escape::Char(self.hex(2)?),
            'u' => Escape::Char(self.unicode_escape()?),
            '^' | '$' | '\\' | '.' | '*' | '+' | '?' | '(' | ')' | '[' | ']' | '{' | '}' | '|' | '/' => Escape::Char(cp),
            '-' if in_class => Escape::Char(cp),
            _ => return Err(SyntaxError),
        })
    }

    fn hex(&mut self, digits: usize) -> Result<u32, SyntaxError> {
        let mut value = 0;
        for _ in 0..digits {
            let d = self.peek(0).and_then(|cp| char::from_u32(cp)?.to_digit(16)).ok_or(SyntaxError)?;
            self.pos += 1;
            value = value << 4 | d;
        }
        Ok(value)
    }

    fn unicode_escape(&mut self) -> Result<u32, SyntaxError> {
        let value = if self.eat('{' as u32) {
            let mut value: u32 = 0;
            let mut count = 0;
            while let Some(d) = self.peek(0).and_then(|cp| char::from_u32(cp)?.to_digit(16)) {
                self.pos += 1;
                value = value * 16 + d;
                count += 1;
                if value > MAX_CODE_POINT {
                    return Err(SyntaxError);
                }
            }
            if count == 0 || !self.eat('}' as u32) {
                return Err(SyntaxError);
            }
            value
        } else {
            self.hex(4)?
        };
        if (0xD800..=0xDFFF).contains(&value) {
            return Err(SyntaxError);
        }
        Ok(value)
    }

    /// A character class after its `[`.
    fn class(&mut self) -> Result<Ranges, SyntaxError> {
        let negated = self.eat('^' as u32);
        let mut ranges = Vec::new();
        while self.peek(0).is_some_and(|cp| cp != ']' as u32) {
            let (first_single, first_ranges) = self.class_atom()?;
            if self.peek(0) != Some('-' as u32) || self.peek(1) == Some(']' as u32) {
                ranges.extend(first_ranges);
                continue;
            }
            self.pos += 1;
            if self.peek(0) == Some('-' as u32) {
                return Err(SyntaxError);
            }
            let (second_single, _) = self.class_atom()?;
            match (first_single, second_single) {
                (Some(a), Some(b)) if a <= b => ranges.push((a, b)),
                _ => return Err(SyntaxError),
            }
        }
        if !self.eat(']' as u32) || ranges.is_empty() {
            return Err(SyntaxError);
        }
        let ranges = normalize(ranges);
        Ok(if negated { complement(&ranges) } else { ranges })
    }

    fn class_atom(&mut self) -> Result<(Option<u32>, Ranges), SyntaxError> {
        let cp = self.peek(0).ok_or(SyntaxError)?;
        if cp == '\\' as u32 {
            self.pos += 1;
            return match self.escape(true)? {
                Escape::Char(c) => Ok((Some(c), vec![(c, c)])),
                Escape::Set(ranges) => Ok((None, ranges)),
                Escape::Anchor(_) => Err(SyntaxError),
            };
        }
        if cp == '[' as u32 || (cp == '&' as u32 && self.peek(1) == Some('&' as u32)) {
            return Err(SyntaxError);
        }
        self.pos += 1;
        Ok((Some(cp), vec![(cp, cp)]))
    }
}

fn is_quantifier_start(cp: u32) -> bool {
    matches!(char::from_u32(cp), Some('*' | '+' | '?' | '{'))
}

/// ASCII word boundary (`\b`) or its negation (`\B`) as lookarounds.
fn word_boundary(negated: bool) -> String {
    let w = WORD_CLASS;
    if negated {
        format!("(?:(?<={w})(?={w})|(?<!{w})(?!{w}))")
    } else {
        format!("(?:(?<={w})(?!{w})|(?<!{w})(?={w}))")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spec_examples() {
        for accepted in [r"^[a-z]+@[a-z]+\.com$", r"^(?=.*\d).{8,}$", r"\w+\s+\w+"] {
            assert!(translate(accepted).is_ok(), "{accepted}");
        }
        assert_eq!(translate(r"(a+)+$"), Err(NESTED_QUANTIFIER));
        assert_eq!(translate(r"(a|ab)*c"), Err(OVERLAPPING_ALTERNATION));
        assert_eq!(translate(r"\d+\s*\d+"), Err(ADJACENT_OVERLAP));
        assert_eq!(translate(r"(\w)\1"), Err(UNSUPPORTED_SYNTAX));
        assert_eq!(test(r"^(?=.*\d).{8,}$", "password1", None), Ok(true));
        assert_eq!(test(r"^\d+$", "12\n", None), Ok(false));
        assert_eq!(test(r"\bcat\b", "a cat.", None), Ok(true));
    }
}
