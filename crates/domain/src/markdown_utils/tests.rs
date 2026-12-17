//! Tests for reading the help pages' Markdown.

use super::*;
use proptest::prelude::*;

fn text(text: &str) -> Inline {
    Inline::Text(text.to_owned())
}

fn paragraph(words: &str) -> Block {
    Block::Paragraph(vec![text(words)])
}

fn item(words: &str, blocks: Vec<Block>) -> ListItem {
    ListItem {
        text: vec![text(words)],
        blocks,
    }
}

#[test]
fn headings_paragraphs_and_blank_lines() {
    let page = "# Fuel economy\n\nEconomy runs from one\nfull fill-up to the next.\n\n## Missed\n### Why\n#### Too deep\n#nospace";
    assert_eq!(
        parse(page),
        [
            Block::Heading {
                level: 1,
                text: vec![text("Fuel economy")]
            },
            paragraph("Economy runs from one full fill-up to the next."),
            Block::Heading {
                level: 2,
                text: vec![text("Missed")]
            },
            Block::Heading {
                level: 3,
                text: vec![text("Why")]
            },
            // Deeper than ### and a # without a space are plain text.
            paragraph("#### Too deep #nospace"),
        ]
    );
}

#[test]
fn bold_code_and_links_inside_text() {
    assert_eq!(
        inlines(
            "Use **`+ − × ÷`** and `cost`; see [Formulas](help:formulas) or [the site](https://example.com)."
        ),
        [
            text("Use "),
            Inline::Bold(vec![Inline::Code("+ − × ÷".to_owned())]),
            text(" and "),
            Inline::Code("cost".to_owned()),
            text("; see "),
            Inline::Link {
                text: "Formulas".to_owned(),
                target: "help:formulas".to_owned()
            },
            text(" or "),
            Inline::Link {
                text: "the site".to_owned(),
                target: "https://example.com".to_owned()
            },
            text("."),
        ]
    );
}

#[test]
fn marks_left_open_or_escaped_stay_text() {
    assert_eq!(inlines("a `b and **c"), [text("a `b and **c")]);
    assert_eq!(inlines("[not](a link) [x]"), [text("[not](a link) [x]")]);
    assert_eq!(inlines(r"2 \* 3 \`x\` \\"), [text(r"2 * 3 `x` \")]);
    assert_eq!(inlines("****"), [text("****")]);
    // Nothing is HTML.
    assert_eq!(inlines("<b>hi</b>"), [text("<b>hi</b>")]);
}

#[test]
fn bullet_and_numbered_lists_nest_and_hold_paragraphs() {
    let page = "\
- **since the last event**:
  - `time-since-last`: how long
  - first

  The first event has no earlier one.
- wrapped by
  hand
* star

1. one
2. two";
    assert_eq!(
        parse(page),
        [
            Block::List {
                numbered: false,
                items: vec![
                    ListItem {
                        text: vec![Inline::Bold(vec![text("since the last event")]), text(":")],
                        blocks: vec![
                            Block::List {
                                numbered: false,
                                items: vec![
                                    ListItem {
                                        text: vec![
                                            Inline::Code("time-since-last".to_owned()),
                                            text(": how long")
                                        ],
                                        blocks: vec![]
                                    },
                                    item("first", vec![]),
                                ]
                            },
                            paragraph("The first event has no earlier one."),
                        ]
                    },
                    item("wrapped by hand", vec![]),
                    item("star", vec![]),
                ]
            },
            Block::List {
                numbered: true,
                items: vec![item("one", vec![]), item("two", vec![])]
            },
        ]
    );
}

#[test]
fn tables_with_their_headings_and_rows() {
    let page = "\
| Function | What it gives |
|---|:--|
| `min(…)`, `max(…)` | The smallest, **the largest**. |
| `a \\| b` | `x | y` |

After.";
    assert_eq!(
        parse(page),
        [
            Block::Table {
                headings: vec![vec![text("Function")], vec![text("What it gives")]],
                rows: vec![
                    vec![
                        vec![
                            Inline::Code("min(…)".to_owned()),
                            text(", "),
                            Inline::Code("max(…)".to_owned())
                        ],
                        vec![
                            text("The smallest, "),
                            Inline::Bold(vec![text("the largest")]),
                            text(".")
                        ],
                    ],
                    // An escaped bar, and a bar inside code, stay in their cell.
                    vec![
                        vec![Inline::Code(r"a \| b".to_owned())],
                        vec![Inline::Code("x | y".to_owned())]
                    ],
                ]
            },
            paragraph("After."),
        ]
    );
}

#[test]
fn a_bar_line_without_a_separator_is_text() {
    assert_eq!(parse("| a | b |"), [paragraph("| a | b |")]);
}

#[test]
fn plain_text_keeps_every_word_in_order() {
    let page = "# Title\n\n- **one** `two`\n  - [three](help:x)\n\n| four | five |\n|---|---|\n| six | seven |";
    let words: Vec<String> = plain_text(&parse(page))
        .split_whitespace()
        .map(str::to_owned)
        .collect();
    assert_eq!(
        words,
        [
            "Title", "one", "two", "three", "four", "five", "six", "seven"
        ]
    );
}

proptest! {
    /// Any text reads without panicking, however its marks are mixed.
    #[test]
    fn any_text_reads(page in r"[a-z #*`\-\[\]()|:\\.0-9\t\n]{0,300}") {
        let _ = parse(&page);
    }

    /// Text with no marks keeps every word, in order.
    #[test]
    fn unmarked_text_keeps_its_words(page in r"[a-z ,\n]{0,300}") {
        let read = plain_text(&parse(&page));
        let words: Vec<&str> = read.split_whitespace().collect();
        let expected: Vec<&str> = page.split_whitespace().collect();
        prop_assert_eq!(words, expected);
    }
}
