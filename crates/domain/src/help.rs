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
    /// Full and partial fill-ups, stretches, averages, and the bands.
    FuelEconomy,
    /// Requirements and their rules, the warnings, messages, and squawks.
    DueSoon,
    /// Roles, custom roles, and the modes.
    RolesAndModes,
    /// Backups, restoring, vehicle files, CSV, importing fuel-ups, and standalone's backups.
    ImportingAndBackups,
    /// Calculated fields and derived meters (#085's guide, moved in from `docs/help/`).
    Formulas,
}

/// Pages translated from English: the language, the topic, and the page. None yet.
const TRANSLATED: [(&str, HelpTopic, &str); 0] = [];

impl HelpTopic {
    /// Every topic, in the order the Help screen lists them.
    pub const ALL: [Self; 5] = [
        Self::FuelEconomy,
        Self::DueSoon,
        Self::RolesAndModes,
        Self::ImportingAndBackups,
        Self::Formulas,
    ];

    /// The topic's name in addresses and links (`help:formulas`, `/help/formulas`).
    #[must_use]
    pub const fn slug(self) -> &'static str {
        match self {
            Self::FuelEconomy => "fuel-economy",
            Self::DueSoon => "due-soon",
            Self::RolesAndModes => "roles-and-modes",
            Self::ImportingAndBackups => "importing-and-backups",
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
            Self::FuelEconomy => messages::HELP_TOPIC_FUEL_ECONOMY,
            Self::DueSoon => messages::HELP_TOPIC_DUE_SOON,
            Self::RolesAndModes => messages::HELP_TOPIC_ROLES_AND_MODES,
            Self::ImportingAndBackups => messages::HELP_TOPIC_IMPORTING_AND_BACKUPS,
            Self::Formulas => messages::HELP_TOPIC_FORMULAS,
        }
    }

    /// The topic's page in English, as written.
    #[must_use]
    pub const fn english(self) -> &'static str {
        match self {
            Self::FuelEconomy => include_str!("../locales/en-US/help/fuel-economy.md"),
            Self::DueSoon => include_str!("../locales/en-US/help/due-soon.md"),
            Self::RolesAndModes => include_str!("../locales/en-US/help/roles-and-modes.md"),
            Self::ImportingAndBackups => {
                include_str!("../locales/en-US/help/importing-and-backups.md")
            }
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

/// Every **ⓘ** in the app (sketch part 3 of `p6m9-help-options.svg`): a short summary shown
/// beside it, and the topic its **More in Help →** opens. The formula box's own help is apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Info {
    /// The fuel-up form's Filled to full (#085).
    FilledFull,
    /// The fuel-up form's Missed a fill-up (#085).
    Missed,
    /// The Fuel tab's Economy by stretch.
    FuelTab,
    /// Due & squawks, beside its filters.
    Due,
    /// A requirement's rules: Due when, whichever comes first.
    ScheduleRules,
    /// The mode menu.
    Modes,
    /// The Roles screen.
    Roles,
    /// A person's roles, in Users.
    PersonRoles,
    /// Backup and import: Back up the household.
    Backup,
    /// Backup and import: Restore a backup.
    Restore,
    /// Backup and import: Import a vehicle.
    ImportVehicle,
    /// Import fuel-ups, step 1.
    FuelImport,
    /// Standalone's Export backup….
    ExportBackup,
}

impl Info {
    /// Every ⓘ.
    pub const ALL: [Self; 13] = [
        Self::FilledFull,
        Self::Missed,
        Self::FuelTab,
        Self::Due,
        Self::ScheduleRules,
        Self::Modes,
        Self::Roles,
        Self::PersonRoles,
        Self::Backup,
        Self::Restore,
        Self::ImportVehicle,
        Self::FuelImport,
        Self::ExportBackup,
    ];

    /// What the popover says.
    #[must_use]
    pub const fn summary(self) -> MessageId {
        match self {
            Self::FilledFull => messages::FUEL_INFO_FULL,
            Self::Missed => messages::FUEL_INFO_MISSED,
            Self::FuelTab => messages::INFO_FUEL_TAB,
            Self::Due => messages::INFO_DUE,
            Self::ScheduleRules => messages::INFO_SCHEDULE_RULES,
            Self::Modes => messages::INFO_MODES,
            Self::Roles => messages::INFO_ROLES,
            Self::PersonRoles => messages::INFO_PERSON_ROLES,
            Self::Backup => messages::INFO_BACKUP,
            Self::Restore => messages::INFO_RESTORE,
            Self::ImportVehicle => messages::INFO_IMPORT_VEHICLE,
            Self::FuelImport => messages::INFO_FUEL_IMPORT,
            Self::ExportBackup => messages::INFO_EXPORT_BACKUP,
        }
    }

    /// The topic **More in Help →** opens.
    #[must_use]
    pub const fn topic(self) -> HelpTopic {
        match self {
            Self::FilledFull | Self::Missed | Self::FuelTab => HelpTopic::FuelEconomy,
            Self::Due | Self::ScheduleRules => HelpTopic::DueSoon,
            Self::Modes | Self::Roles | Self::PersonRoles => HelpTopic::RolesAndModes,
            Self::Backup
            | Self::Restore
            | Self::ImportVehicle
            | Self::FuelImport
            | Self::ExportBackup => HelpTopic::ImportingAndBackups,
        }
    }
}

/// The topic a link's `target` opens, if it's a help link (`help:formulas`).
#[must_use]
pub fn linked_topic(target: &str) -> Option<HelpTopic> {
    HelpTopic::from_slug(target.strip_prefix(LINK_PREFIX)?)
}

#[cfg(test)]
mod tests;
