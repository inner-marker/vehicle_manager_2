//! Help (decision #096): the help pages built into the app, and the ⓘ that explains a box or
//! heading where it is.
//!
//! - **The Help screen** is sketch 1A of `docs/ui-sketches/p6m9-help-options.svg`: the topics in
//!   a column beside the page, as Settings (it shares Settings' layout classes). On a narrow
//!   window, `/help` is the list of topics, and `/help/<topic>` the page alone with ← Help.
//! - **An ⓘ** ([`InfoButton`]) is sketch 2B: a short summary in a popover beside it, closing on a
//!   click outside it or Escape, with **More in Help →** for its topic.
//! - **The help panel** ([`HelpPanelDialog`]) shows a topic's page over the screen, so a form
//!   behind it keeps what's typed; links between pages change the panel's page.
//!
//! Pages are drawn from [`domain::markdown_utils`]' blocks as elements, never as HTML.

use dioxus::prelude::*;
use domain::help::{HelpTopic, linked_topic};
use domain::i18n::{MessageId, messages};
use domain::log_area;
use domain::markdown_utils::{Block, Inline, ListItem};

use crate::ui::routes::Route;
use crate::ui::tr;

/// The language the pages are shown in: English, the only one so far (#022), as [`tr`]'s.
const LANGUAGE: &str = "en-US";

/// The topic shown when none is chosen: the first in the list.
const FIRST_TOPIC: HelpTopic = HelpTopic::ALL[0];

/// Where a link in a page goes.
#[derive(Debug, Clone, PartialEq, Eq)]
enum LinkTo {
    /// Another help page (`help:formulas`).
    Topic(HelpTopic),
    /// A web page, opened outside the app.
    Web(String),
    /// Anything else: the link's text alone.
    Nowhere,
}

/// Where a link with `target` goes. Only `help:` topics and `https://` pages are links; a
/// page can't link anywhere else (an unknown topic, `javascript:`, a relative path).
fn link_to(target: &str) -> LinkTo {
    if let Some(topic) = linked_topic(target) {
        LinkTo::Topic(topic)
    } else if target.starts_with("https://") {
        LinkTo::Web(target.to_owned())
    } else {
        LinkTo::Nowhere
    }
}

/// The help panel over the screen: the topic it shows, while it's open.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct HelpPanel {
    topic: Signal<Option<HelpTopic>>,
}

impl HelpPanel {
    /// Shows `topic`'s page over the screen.
    pub(crate) fn open(mut self, topic: HelpTopic) {
        tracing::debug!(target: log_area::UI, topic = topic.slug(), "help panel opened");
        self.topic.set(Some(topic));
    }

    /// Closes the panel.
    fn close(mut self) {
        self.topic.set(None);
    }
}

/// Puts a [`HelpPanel`] in context; call once, in the shell.
pub(crate) fn provide_help_panel() -> HelpPanel {
    use_context_provider(|| HelpPanel {
        topic: Signal::new(None),
    })
}

/// The [`HelpPanel`], from context.
pub(crate) fn use_help_panel() -> HelpPanel {
    use_context::<HelpPanel>()
}

/// Help with the first topic open (on a narrow window, the list of topics).
#[component]
pub(crate) fn Help() -> Element {
    rsx! {
        HelpSplit { open: None }
    }
}

/// Help with `topic` open (on a narrow window, the page alone). An unknown topic shows the
/// list, as `/help` does.
#[component]
pub(crate) fn HelpPage(topic: String) -> Element {
    let open = HelpTopic::from_slug(&topic);
    if open.is_none() {
        tracing::debug!(target: log_area::UI, slug = %topic, "no help topic by this name");
    }
    rsx! {
        HelpSplit { open }
    }
}

/// The topics beside the page (sketch 1A), `open` marking a page as chosen.
#[component]
fn HelpSplit(open: Option<HelpTopic>) -> Element {
    let shown = open.unwrap_or(FIRST_TOPIC);
    rsx! {
        div { class: if open.is_some() { "settings-split section-open" } else { "settings-split" },
            nav { class: "settings-nav help-nav", "aria-label": tr(messages::HELP_TOPICS),
                for topic in HelpTopic::ALL {
                    Link {
                        key: "{topic.slug()}",
                        class: if topic == shown { "settings-nav-item on" } else { "settings-nav-item" },
                        to: Route::HelpPage { topic: topic.slug().to_owned() },
                        span { {tr(topic.title())} }
                        span { class: "settings-nav-chevron", "aria-hidden": "true", "›" }
                    }
                }
            }
            div { class: "settings",
                Link { class: "link-button settings-back", to: Route::Help {}, {tr(messages::HELP_BACK)} }
                HelpBody { topic: shown, in_panel: false }
            }
        }
    }
}

/// The help panel, while it's open (rendered by the shell): the page over the screen, closing
/// on ✕, a click outside it, or Escape.
#[expect(
    unused_qualifications,
    reason = "false positive in rsx! event-handler expansion"
)]
#[component]
pub(crate) fn HelpPanelDialog() -> Element {
    let panel = use_help_panel();
    let Some(topic) = (panel.topic)() else {
        return rsx! {};
    };
    rsx! {
        div { class: "dialog-scrim", onclick: move |_| panel.close(),
            div {
                class: "dialog help-panel",
                role: "dialog",
                "aria-modal": "true",
                "aria-label": tr(topic.title()),
                tabindex: "-1",
                onmounted: move |event| async move { let _ = event.set_focus(true).await; },
                onkeydown: move |event| {
                    if event.key() == Key::Escape {
                        panel.close();
                    }
                },
                onclick: move |event| event.stop_propagation(),
                div { class: "help-panel-head",
                    button { class: "icon-button", r#type: "button", "aria-label": tr(messages::HELP_PANEL_CLOSE), onclick: move |_| panel.close(), "✕" }
                }
                HelpBody { key: "{topic.slug()}", topic, in_panel: true }
            }
        }
    }
}

/// An **ⓘ** (#085, #096): `summary` in a popover beside it (sketch 2B), and, for a `topic`,
/// **More in Help →** to open its page in the help panel. A click outside the popover or
/// Escape closes it.
#[expect(
    unused_qualifications,
    reason = "false positive in rsx! event-handler expansion"
)]
#[component]
pub(crate) fn InfoButton(summary: MessageId, topic: Option<HelpTopic>) -> Element {
    let mut open = use_signal(|| false);
    let panel = use_help_panel();
    rsx! {
        span {
            class: "info-anchor",
            onkeydown: move |event| {
                if event.key() == Key::Escape {
                    open.set(false);
                }
            },
            button {
                class: if open() { "info-button on" } else { "info-button" },
                r#type: "button",
                "aria-label": tr(messages::INFO_LABEL),
                "aria-expanded": open(),
                onclick: move |_| open.set(!open()),
                "ⓘ"
            }
            if open() {
                // Catches a click anywhere outside the popover, to close it.
                div { class: "info-backdrop", onclick: move |_| open.set(false) }
                div {
                    class: "info-popover",
                    role: "note",
                    tabindex: "-1",
                    // Focused, so Escape reaches it (WebKit doesn't focus a clicked button).
                    onmounted: move |event| async move { let _ = event.set_focus(true).await; },
                    p { {tr(summary)} }
                    if let Some(topic) = topic {
                        button {
                            class: "link-button",
                            r#type: "button",
                            onclick: move |_| {
                                open.set(false);
                                panel.open(topic);
                            },
                            {tr(messages::HELP_MORE)}
                        }
                    }
                }
            }
        }
    }
}

/// A topic's page, drawn from its blocks. In the panel, links between pages change the panel's
/// page; on the Help screen, they go to the page's address.
#[component]
fn HelpBody(topic: HelpTopic, in_panel: bool) -> Element {
    rsx! {
        article { class: "help-page",
            for (index, block) in topic.page(LANGUAGE).into_iter().enumerate() {
                BlockView { key: "{index}", block, in_panel }
            }
        }
    }
}

/// One block of a page. The page's `#` heading is an `h2`, under the top bar's title.
#[component]
fn BlockView(block: Block, in_panel: bool) -> Element {
    match block {
        Block::Heading { level, text } => {
            let text = rsx! { InlinesView { inlines: text, in_panel } };
            match level {
                1 => rsx! { h2 { class: "help-title", {text} } },
                2 => rsx! { h3 { {text} } },
                _ => rsx! { h4 { {text} } },
            }
        }
        Block::Paragraph(text) => rsx! { p { InlinesView { inlines: text, in_panel } } },
        Block::List { numbered, items } => {
            let items = rsx! {
                for (index, item) in items.into_iter().enumerate() {
                    ListItemView { key: "{index}", item, in_panel }
                }
            };
            if numbered {
                rsx! { ol { {items} } }
            } else {
                rsx! { ul { {items} } }
            }
        }
        Block::Table { headings, rows } => rsx! {
            // Scrolls sideways on its own when wider than the page.
            div { class: "help-table",
                table {
                    thead {
                        tr {
                            for (index, cell) in headings.into_iter().enumerate() {
                                th { key: "{index}", InlinesView { inlines: cell, in_panel } }
                            }
                        }
                    }
                    tbody {
                        for (index, row) in rows.into_iter().enumerate() {
                            tr { key: "{index}",
                                for (column, cell) in row.into_iter().enumerate() {
                                    td { key: "{column}", InlinesView { inlines: cell, in_panel } }
                                }
                            }
                        }
                    }
                }
            }
        },
    }
}

/// One list item: its text, then anything indented under it.
#[component]
fn ListItemView(item: ListItem, in_panel: bool) -> Element {
    rsx! {
        li {
            InlinesView { inlines: item.text, in_panel }
            for (index, block) in item.blocks.into_iter().enumerate() {
                BlockView { key: "{index}", block, in_panel }
            }
        }
    }
}

/// A run of text, bold, code and links.
#[component]
fn InlinesView(inlines: Vec<Inline>, in_panel: bool) -> Element {
    rsx! {
        for (index, inline) in inlines.into_iter().enumerate() {
            InlineView { key: "{index}", inline, in_panel }
        }
    }
}

/// One piece of a run of text.
#[expect(
    unused_qualifications,
    reason = "false positive in rsx! event-handler expansion"
)]
#[component]
fn InlineView(inline: Inline, in_panel: bool) -> Element {
    let panel = use_help_panel();
    match inline {
        Inline::Text(text) => rsx! { {text} },
        Inline::Bold(inner) => rsx! { strong { InlinesView { inlines: inner, in_panel } } },
        Inline::Code(code) => rsx! { code { {code} } },
        Inline::Link { text, target } => match link_to(&target) {
            LinkTo::Topic(topic) if in_panel => rsx! {
                button { class: "link-button help-link", r#type: "button", onclick: move |_| panel.open(topic), {text} }
            },
            LinkTo::Topic(topic) => rsx! {
                Link { to: Route::HelpPage { topic: topic.slug().to_owned() }, {text} }
            },
            LinkTo::Web(url) => rsx! {
                a { href: url, target: "_blank", rel: "noopener noreferrer", {text} }
            },
            LinkTo::Nowhere => rsx! { {text} },
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn help_links_open_their_topic() {
        assert_eq!(link_to("help:formulas"), LinkTo::Topic(HelpTopic::Formulas));
    }

    #[test]
    fn https_links_open_outside_the_app() {
        assert_eq!(
            link_to("https://example.com/guide"),
            LinkTo::Web("https://example.com/guide".to_owned())
        );
    }

    #[test]
    fn other_links_are_only_text() {
        for target in [
            "help:no-such-topic",
            "javascript:alert(1)",
            "http://example.com",
            "../docs/plan.md",
            "",
        ] {
            assert_eq!(link_to(target), LinkTo::Nowhere, "{target}");
        }
    }

    #[test]
    fn every_page_draws_its_links_somewhere() {
        // Every link a page has goes to a topic or the web, never to only its text, so a
        // page's link that broke would show here.
        fn links(blocks: &[Block]) -> Vec<String> {
            fn of_inlines(inlines: &[Inline], found: &mut Vec<String>) {
                for inline in inlines {
                    match inline {
                        Inline::Link { target, .. } => found.push(target.clone()),
                        Inline::Bold(inner) => of_inlines(inner, found),
                        Inline::Text(_) | Inline::Code(_) => {}
                    }
                }
            }
            let mut found = Vec::new();
            for block in blocks {
                match block {
                    Block::Heading { text, .. } | Block::Paragraph(text) => {
                        of_inlines(text, &mut found);
                    }
                    Block::List { items, .. } => {
                        for item in items {
                            of_inlines(&item.text, &mut found);
                            found.extend(links(&item.blocks));
                        }
                    }
                    Block::Table { headings, rows } => {
                        for cell in headings.iter().chain(rows.iter().flatten()) {
                            of_inlines(cell, &mut found);
                        }
                    }
                }
            }
            found
        }
        for topic in HelpTopic::ALL {
            for target in links(&topic.page(LANGUAGE)) {
                assert_ne!(link_to(&target), LinkTo::Nowhere, "{topic:?}: {target}");
            }
        }
    }

    #[test]
    fn a_page_starts_with_its_title() {
        for topic in HelpTopic::ALL {
            let page = topic.page(LANGUAGE);
            assert!(
                matches!(page.first(), Some(Block::Heading { level: 1, .. })),
                "{topic:?}"
            );
        }
    }
}
