//! Tests for the help pages: every topic has a page, and every link between pages resolves.

use super::*;
use crate::markdown_utils::{Inline, ListItem, plain_text};

/// Every link target in `blocks`, in order.
fn targets(blocks: &[Block]) -> Vec<String> {
    fn from_inlines(inlines: &[Inline], out: &mut Vec<String>) {
        for inline in inlines {
            match inline {
                Inline::Link { target, .. } => out.push(target.clone()),
                Inline::Bold(inner) => from_inlines(inner, out),
                Inline::Text(_) | Inline::Code(_) => {}
            }
        }
    }
    let mut out = Vec::new();
    for block in blocks {
        match block {
            Block::Heading { text, .. } | Block::Paragraph(text) => from_inlines(text, &mut out),
            Block::List { items, .. } => {
                for ListItem { text, blocks } in items {
                    from_inlines(text, &mut out);
                    out.extend(targets(blocks));
                }
            }
            Block::Table { headings, rows } => {
                for cell in headings.iter().chain(rows.iter().flatten()) {
                    from_inlines(cell, &mut out);
                }
            }
        }
    }
    out
}

#[test]
fn every_topic_has_a_page_starting_with_a_heading() {
    for topic in HelpTopic::ALL {
        let page = topic.page("en-US");
        assert!(
            matches!(page.first(), Some(Block::Heading { level: 1, .. })),
            "{topic:?}"
        );
        assert!(page.len() > 1, "{topic:?}");
    }
}

#[test]
fn every_link_between_pages_names_a_topic_and_others_are_https() {
    for topic in HelpTopic::ALL {
        for target in targets(&topic.page("en-US")) {
            assert!(
                linked_topic(&target).is_some() || target.starts_with("https://"),
                "{topic:?} links to {target}"
            );
        }
    }
}

#[test]
fn topics_round_trip_through_their_slugs() {
    for topic in HelpTopic::ALL {
        assert_eq!(HelpTopic::from_slug(topic.slug()), Some(topic));
        assert_eq!(linked_topic(&format!("help:{}", topic.slug())), Some(topic));
    }
    assert_eq!(HelpTopic::from_slug("nothing"), None);
    assert_eq!(linked_topic("formulas"), None);
}

#[test]
fn a_language_without_the_page_shows_the_english_one() {
    assert_eq!(
        HelpTopic::Formulas.source("fr-FR"),
        HelpTopic::Formulas.english()
    );
}

#[test]
fn the_formulas_page_reads_its_tables_and_lists() {
    let page = HelpTopic::Formulas.page("en-US");
    let tables = page
        .iter()
        .filter(|block| matches!(block, Block::Table { .. }))
        .count();
    assert_eq!(tables, 2);
    // Nothing of the page is lost: its words all come through, marks aside.
    let read = plain_text(&page);
    for word in [
        "harmonic_mean(…)",
        "cumulative",
        "distance-since-last(odometer)",
        "stddev",
    ] {
        assert!(read.contains(word), "{word}");
    }
}

#[test]
fn every_topic_and_info_has_its_english_text() {
    let english = crate::i18n::Translator::english();
    for topic in HelpTopic::ALL {
        assert!(english.has(topic.title()), "{topic:?}");
    }
    for info in Info::ALL {
        assert!(english.has(info.summary()), "{info:?}");
    }
}

#[test]
fn every_topic_but_formulas_has_an_info_leading_to_it() {
    // Formulas has the formula box's own help, which opens it.
    for topic in HelpTopic::ALL {
        let reached = Info::ALL.iter().any(|info| info.topic() == topic);
        assert_eq!(reached, topic != HelpTopic::Formulas, "{topic:?}");
    }
}

#[test]
fn every_table_row_has_a_cell_for_each_heading() {
    for topic in HelpTopic::ALL {
        for block in topic.page("en-US") {
            if let Block::Table { headings, rows } = block {
                for row in &rows {
                    assert_eq!(row.len(), headings.len(), "{topic:?}: {row:?}");
                }
            }
        }
    }
}

#[test]
fn the_new_pages_link_where_they_say() {
    let links = |topic: HelpTopic| targets(&topic.page("en-US"));
    assert_eq!(
        links(HelpTopic::FuelEconomy),
        ["help:importing-and-backups"]
    );
    assert_eq!(links(HelpTopic::DueSoon), ["help:roles-and-modes"]);
    assert_eq!(
        links(HelpTopic::RolesAndModes),
        ["help:importing-and-backups"]
    );
}
