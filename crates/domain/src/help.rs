//! The help pages built into the app (decision #096): one Markdown page per topic and
//! language, under `locales/<language>/help/`, read with [`crate::markdown_utils`].
//!
//! A language without a page shows the English one. Pages link to each other as
//! `[text](help:<slug>)`; the tests check every such link names a topic.

use crate::i18n::{MessageId, messages};
use crate::markdown_utils::{self, Block};

/// What a `help:` link's target starts with.
pub const LINK_PREFIX: &str = "help:";

/// One help topic.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HelpTopic {
    /// Calculated fields and derived meters (#085's guide, moved in from `docs/help/`).
    Formulas,
}

/// Pages translated from English: the language, the topic, and the page. None yet.
const TRANSLATED: [(&str, HelpTopic, &str); 0] = [];

impl HelpTopic {
    /// Every topic, in the order the Help screen lists them.
    pub const ALL: [Self; 1] = [Self::Formulas];

    /// The topic's name in addresses and links (`help:formulas`, `/help/formulas`).
    #[must_use]
    pub const fn slug(self) -> &'static str {
        match self {
            Self::Formulas => "formulas",
        }
    }

    /// The topic named `slug`, if there is one.
    #[must_use]
    pub fn from_slug(slug: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|topic| topic.slug() == slug)
    }

    /// The topic's name in the list of topics.
    #[must_use]
    pub const fn title(self) -> MessageId {
        match self {
            Self::Formulas => messages::HELP_TOPIC_FORMULAS,
        }
    }

    /// The topic's page in English, as written.
    #[must_use]
    pub const fn english(self) -> &'static str {
        match self {
            Self::Formulas => include_str!("../locales/en-US/help/formulas.md"),
        }
    }

    /// The topic's page in `language` (`en-US`), as written; the English one when it
    /// hasn't been translated.
    #[must_use]
    pub fn source(self, language: &str) -> &'static str {
        TRANSLATED
            .iter()
            .find(|(translated, topic, _)| *translated == language && *topic == self)
            .map_or_else(|| self.english(), |(_, _, page)| page)
    }

    /// The topic's page in `language`, read into blocks.
    #[must_use]
    pub fn page(self, language: &str) -> Vec<Block> {
        markdown_utils::parse(self.source(language))
    }
}

/// The topic a link's `target` opens, if it's a help link (`help:formulas`).
#[must_use]
pub fn linked_topic(target: &str) -> Option<HelpTopic> {
    HelpTopic::from_slug(target.strip_prefix(LINK_PREFIX)?)
}

#[cfg(test)]
mod tests;
