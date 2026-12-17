//! Reading the small Markdown the help pages are written in (decision #096) into blocks the
//! app draws itself.
//!
//! **What it reads:**
//! - headings `#`, `##`, and `###`;
//! - paragraphs (lines run together until a blank line);
//! - bullet lists (`-` or `*`) and numbered lists (`1.`), nested by indenting, with a
//!   paragraph or list inside an item indented under it;
//! - tables (`| a | b |`, a `|---|` line under the headings);
//! - inside text: `**bold**`, `` `code` ``, `[text](target)`, and `\` before a mark to keep it.
//!
//! **Anything else** is kept as plain text, so a page never fails to show; and nothing is ever
//! read as HTML, so a page can't carry markup. Link targets are kept as written: the help
//! module and the app decide what each one may open.

/// A part of a page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Block {
    /// A heading, level 1 to 3.
    Heading {
        /// 1 for `#`, 2 for `##`, 3 for `###`.
        level: u8,
        /// Its text.
        text: Vec<Inline>,
    },
    /// A paragraph.
    Paragraph(Vec<Inline>),
    /// A bullet or numbered list.
    List {
        /// Numbered (`1.`) rather than bullets.
        numbered: bool,
        /// Its items, in order.
        items: Vec<ListItem>,
    },
    /// A table: its headings, then its rows, each a list of cells.
    Table {
        /// The heading cells.
        headings: Vec<Vec<Inline>>,
        /// The rows' cells.
        rows: Vec<Vec<Vec<Inline>>>,
    },
}

/// One item of a list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListItem {
    /// The item's own text.
    pub text: Vec<Inline>,
    /// What's indented under it: lists and paragraphs.
    pub blocks: Vec<Block>,
}

/// A run of text inside a block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Inline {
    /// Plain text.
    Text(String),
    /// `**bold**`, which may hold code and links.
    Bold(Vec<Inline>),
    /// `` `code` ``, shown as written.
    Code(String),
    /// `[text](target)`.
    Link {
        /// What's shown.
        text: String,
        /// Where it goes, as written (`help:fuel-economy`, `https://…`).
        target: String,
    },
}

/// Spaces a tab counts as when measuring indents.
const TAB_WIDTH: usize = 4;

/// The deepest heading read as one (`####` and deeper are plain text).
const DEEPEST_HEADING: usize = 3;

/// One line of the page, with its indent measured.
#[derive(Debug, Clone, Copy)]
struct Line<'a> {
    /// Leading spaces (a tab counts as [`TAB_WIDTH`]).
    indent: usize,
    /// The text after the indent, with trailing spaces off.
    text: &'a str,
}

impl Line<'_> {
    fn blank(&self) -> bool {
        self.text.is_empty()
    }
}

/// The blocks of the Markdown `text`.
#[must_use]
pub fn parse(text: &str) -> Vec<Block> {
    let lines: Vec<Line<'_>> = text.lines().map(measure).collect();
    blocks(&lines)
}

/// Every word of `blocks`' text, in order (for search and tests).
#[must_use]
pub fn plain_text(blocks: &[Block]) -> String {
    let mut out = String::new();
    for block in blocks {
        match block {
            Block::Heading { text, .. } | Block::Paragraph(text) => push_inlines(&mut out, text),
            Block::List { items, .. } => {
                for item in items {
                    push_inlines(&mut out, &item.text);
                    out.push(' ');
                    out.push_str(&plain_text(&item.blocks));
                }
            }
            Block::Table { headings, rows } => {
                for cell in headings.iter().chain(rows.iter().flatten()) {
                    push_inlines(&mut out, cell);
                }
            }
        }
        out.push(' ');
    }
    out
}

/// Adds the words of `inlines` to `out`.
fn push_inlines(out: &mut String, inlines: &[Inline]) {
    for inline in inlines {
        match inline {
            Inline::Text(text) | Inline::Code(text) | Inline::Link { text, .. } => {
                out.push_str(text);
            }
            Inline::Bold(inner) => push_inlines(out, inner),
        }
        out.push(' ');
    }
}

/// `raw` with its indent measured and trailing spaces off.
fn measure(raw: &str) -> Line<'_> {
    let mut indent = 0;
    for character in raw.chars() {
        match character {
            ' ' => indent += 1,
            '\t' => indent += TAB_WIDTH,
            _ => break,
        }
    }
    Line {
        indent,
        text: raw.trim(),
    }
}

/// The blocks in `lines`.
fn blocks(lines: &[Line<'_>]) -> Vec<Block> {
    let mut out = Vec::new();
    let mut at = 0;
    while let Some(line) = lines.get(at) {
        if line.blank() {
            at += 1;
            continue;
        }
        let rest = lines.get(at..).unwrap_or_default();
        let (block, used) = if let Some(heading) = heading(line.text) {
            (heading, 1)
        } else if starts_table(rest) {
            table(rest)
        } else if marker(line.text).is_some() {
            list(rest)
        } else {
            paragraph(rest)
        };
        out.push(block);
        // Every reader takes at least its first line, so this always moves on.
        at += used.max(1);
    }
    out
}

/// `text` as a heading, if it is one (`#` to `###` and a space).
fn heading(text: &str) -> Option<Block> {
    let level = text
        .chars()
        .take_while(|character| *character == '#')
        .count();
    let rest = text.get(level..)?;
    if level == 0 || level > DEEPEST_HEADING || !rest.starts_with(' ') {
        return None;
    }
    Some(Block::Heading {
        level: u8::try_from(level).ok()?,
        text: inlines(rest.trim()),
    })
}

/// A list item's marker: whether it's numbered, and the text after it.
fn marker(text: &str) -> Option<(bool, &str)> {
    if let Some(rest) = text.strip_prefix("- ").or_else(|| text.strip_prefix("* ")) {
        return Some((false, rest));
    }
    let digits = text.chars().take_while(char::is_ascii_digit).count();
    let rest = text.get(digits..)?.strip_prefix(". ")?;
    (digits > 0).then_some((true, rest))
}

/// Whether `lines` start with a table: a `|` row, then a `|---|` row.
fn starts_table(lines: &[Line<'_>]) -> bool {
    let (Some(first), Some(second)) = (lines.first(), lines.get(1)) else {
        return false;
    };
    first.text.starts_with('|') && separator(second.text)
}

/// Whether `text` is a table's line under its headings (`|---|:--:|`).
fn separator(text: &str) -> bool {
    text.starts_with('|')
        && text.contains('-')
        && text
            .chars()
            .all(|character| matches!(character, '|' | '-' | ':' | ' '))
}

/// The table at the start of `lines`, and how many lines it took.
fn table(lines: &[Line<'_>]) -> (Block, usize) {
    let used = lines
        .iter()
        .take_while(|line| line.text.starts_with('|'))
        .count();
    let mut rows = lines
        .iter()
        .take(used)
        .filter(|line| !separator(line.text))
        .map(|line| cells(line.text));
    let headings = rows.next().unwrap_or_default();
    (
        Block::Table {
            headings,
            rows: rows.collect(),
        },
        used,
    )
}

/// The cells of a table row, `| a | b |`: split at each `|` that isn't inside code or after `\`.
fn cells(text: &str) -> Vec<Vec<Inline>> {
    let inner = text.strip_prefix('|').unwrap_or(text);
    let inner = inner.strip_suffix('|').unwrap_or(inner);
    let mut cells = Vec::new();
    let mut cell = String::new();
    let mut in_code = false;
    let mut escaped = false;
    for character in inner.chars() {
        match character {
            '|' if !in_code && !escaped => {
                cells.push(inlines(cell.trim()));
                cell.clear();
                continue;
            }
            '`' if !escaped => in_code = !in_code,
            _ => {}
        }
        escaped = character == '\\' && !escaped;
        cell.push(character);
    }
    cells.push(inlines(cell.trim()));
    cells
}

/// The list at the start of `lines` (its first line a marker), and how many lines it took.
fn list(lines: &[Line<'_>]) -> (Block, usize) {
    let Some(first) = lines.first() else {
        return (Block::Paragraph(Vec::new()), 0);
    };
    let indent = first.indent;
    let numbered = marker(first.text).is_some_and(|(numbered, _)| numbered);
    let mut items = Vec::new();
    let mut at = 0;
    while let Some(line) = lines.get(at) {
        let item_marker = (line.indent == indent)
            .then(|| marker(line.text))
            .flatten()
            .filter(|(kind, _)| *kind == numbered);
        let Some((_, first_text)) = item_marker else {
            break;
        };
        let rest = lines.get(at + 1..).unwrap_or_default();
        let (item, used) = list_item(first_text, indent, rest);
        items.push(item);
        at += 1 + used;
    }
    (Block::List { numbered, items }, at)
}

/// One list item: its first line's text, then what follows it in `rest` (at most), given
/// the item's marker sat at `indent`. Returns the item and how many of `rest` it took.
fn list_item(first_text: &str, indent: usize, rest: &[Line<'_>]) -> (ListItem, usize) {
    // The item's own text: its first line, and the lines straight after it that don't start
    // a block of their own, however far they're indented (a long item wrapped by hand).
    let continued = rest
        .iter()
        .take_while(|line| !line.blank() && starts_text(line.text))
        .count();
    let text_lines = std::iter::once(first_text)
        .chain(rest.iter().take(continued).map(|line| line.text))
        .collect::<Vec<_>>()
        .join(" ");
    // Then the lines indented under it, with blank lines between them.
    let mut used = continued;
    while let Some(line) = rest.get(used) {
        let under_item = line.indent > indent
            || (line.blank() && next_indent(rest.get(used..).unwrap_or_default()) > indent);
        if !under_item {
            break;
        }
        used += 1;
    }
    let under = rest.get(continued..used).unwrap_or_default();
    (
        ListItem {
            text: inlines(&text_lines),
            blocks: blocks(&dedent(under)),
        },
        used,
    )
}

/// Whether a line with `text` goes on the text before it (rather than starting a block).
fn starts_text(text: &str) -> bool {
    heading(text).is_none() && marker(text).is_none() && !text.starts_with('|')
}

/// The indent of the first line in `lines` that isn't blank (0 when none is).
fn next_indent(lines: &[Line<'_>]) -> usize {
    lines
        .iter()
        .find(|line| !line.blank())
        .map_or(0, |line| line.indent)
}

/// `lines` moved left by the smallest indent among them.
fn dedent<'a>(lines: &[Line<'a>]) -> Vec<Line<'a>> {
    let least = lines
        .iter()
        .filter(|line| !line.blank())
        .map(|line| line.indent)
        .min()
        .unwrap_or(0);
    lines
        .iter()
        .map(|line| Line {
            indent: line.indent.saturating_sub(least),
            text: line.text,
        })
        .collect()
}

/// The paragraph at the start of `lines`, and how many lines it took.
fn paragraph(lines: &[Line<'_>]) -> (Block, usize) {
    // The first line always belongs (it was read as nothing else); then each line that
    // doesn't start a block of its own.
    let used = 1 + lines
        .iter()
        .skip(1)
        .take_while(|line| !line.blank() && starts_text(line.text))
        .count();
    let text = lines
        .iter()
        .take(used)
        .map(|line| line.text)
        .collect::<Vec<_>>()
        .join(" ");
    (Block::Paragraph(inlines(&text)), used)
}

/// The runs of `text`: bold, code, links, and plain text between them.
fn inlines(text: &str) -> Vec<Inline> {
    let mut out = Vec::new();
    let mut plain = String::new();
    let mut rest = text;
    while let Some(character) = rest.chars().next() {
        let (inline, used) = match character {
            '\\' => {
                // `\` keeps the character after it as text.
                let kept = rest.chars().nth(1);
                plain.push(kept.unwrap_or('\\'));
                rest = rest
                    .get(1 + kept.map_or(0, char::len_utf8)..)
                    .unwrap_or_default();
                continue;
            }
            '`' => code(rest),
            '*' if rest.starts_with("**") => bold(rest),
            '[' => link(rest),
            _ => (None, 0),
        };
        if let Some(inline) = inline {
            if !plain.is_empty() {
                out.push(Inline::Text(std::mem::take(&mut plain)));
            }
            out.push(inline);
            rest = rest.get(used..).unwrap_or_default();
        } else {
            plain.push(character);
            rest = rest.get(character.len_utf8()..).unwrap_or_default();
        }
    }
    if !plain.is_empty() {
        out.push(Inline::Text(plain));
    }
    out
}

/// `` `code` `` at the start of `text`, and its length; none without a closing mark.
fn code(text: &str) -> (Option<Inline>, usize) {
    let Some(end) = text.get(1..).and_then(|inner| inner.find('`')) else {
        return (None, 0);
    };
    let inner = text.get(1..=end).unwrap_or_default();
    (Some(Inline::Code(inner.to_owned())), end + 2)
}

/// `**bold**` at the start of `text`, and its length; none without a closing mark.
fn bold(text: &str) -> (Option<Inline>, usize) {
    let Some(end) = text.get(2..).and_then(|inner| inner.find("**")) else {
        return (None, 0);
    };
    let inner = text.get(2..2 + end).unwrap_or_default();
    if inner.is_empty() {
        return (None, 0);
    }
    (Some(Inline::Bold(inlines(inner))), end + 4)
}

/// `[text](target)` at the start of `text`, and its length; none if it isn't one.
fn link(text: &str) -> (Option<Inline>, usize) {
    let Some(middle) = text.find("](") else {
        return (None, 0);
    };
    let Some(close) = text.get(middle + 2..).and_then(|after| after.find(')')) else {
        return (None, 0);
    };
    let shown = text.get(1..middle).unwrap_or_default();
    let target = text.get(middle + 2..middle + 2 + close).unwrap_or_default();
    // A `[` that closes later on, or a target with spaces, isn't a link.
    if shown.is_empty() || shown.contains('[') || target.is_empty() || target.contains(' ') {
        return (None, 0);
    }
    (
        Some(Inline::Link {
            text: shown.to_owned(),
            target: target.to_owned(),
        }),
        middle + 3 + close,
    )
}

#[cfg(test)]
mod tests;
