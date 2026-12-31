//! The overview pages: the home, Today, Insights, the practice log and the sound credits.

pub mod cards;
pub mod charts;
pub mod credits;
mod credits_data;
pub mod format;
pub mod history;
pub mod insights;
pub mod landing;
pub mod names;
pub mod today;

use kit::cx::Answer;
use serde::{Deserialize, Serialize};

use super::learner::Instrument;

/// What happens on these pages.
#[derive(Serialize, Deserialize)]
pub enum Msg {
    #[serde(skip)]
    Cards(Answer),
    /// The profile and the cards are asked for again.
    Reload,
    Retention(String),
    NewPerDay(i64),
    Instrument(Instrument),
    Lesson(String),
    #[serde(skip)]
    Streak(Answer),
    StreakGaveUp,
    #[serde(skip)]
    Friends(Answer),
    History(history::Msg),
}

/// The app's tabs (`components/ui/tabs.tsx` under an app's tier), with their icons when they have any. Every tab is
/// reached with Tab: a screen is not told where the keyboard stands, so arrow keys cannot move along them.
pub(crate) fn tabs(label: &str, base: Option<&str>, chosen: &str, tabs: &[Tab]) -> kit::Html {
    use crate::ui::shell::icon;
    kit::html! {
        div data-slot="liquid-tabs-sheet" class="surface-field w-full min-w-0 max-w-full rounded-[var(--site-control-radius)]" {
            div role="tablist" aria-label=(label) data-slot="liquid-tabs" data-tab-size="default"
                data-tab-fit=(if tabs.len() <= 4 { "equal" } else { "auto" }) data-tab-appearance="thumb" data-tab-dense="" {
                @for tab in tabs {
                    @let on = tab.id == chosen;
                    button id=[base.map(|b| [b, "-tab-", tab.id].concat())] type="button" role="tab"
                        aria-selected=(if on { "true" } else { "false" })
                        aria-controls=[base.map(|b| [b, "-panel-", tab.id].concat())] data-tab=(tab.id)
                        data-tab-active=(if on { "true" } else { "false" }) data-do=[tab.press.as_deref()]
                        class={ "relative flex min-w-max shrink-0 items-center justify-center gap-1.5 rounded-[var(--tab-radius,var(--site-control-radius))] font-medium whitespace-nowrap transition-colors min-h-8 pointer-coarse:min-h-8 py-1 px-4 text-sm "
                            (if on { "text-[color:var(--app-text,var(--site-text))]" } else { "text-[color:var(--app-text-muted,var(--site-text-muted))] hover:text-[color:var(--app-text,var(--site-text))]" }) } {
                        @if on {
                            span aria-hidden="true" data-tab-capsule="" class="absolute inset-0" {
                                span data-tab-thumb="" class="absolute inset-0 rounded-[var(--tab-radius,var(--site-control-radius))]" {}
                            }
                        }
                        @if let Some(name) = tab.icon { (icon(name, "relative z-1 h-4 w-4 shrink-0")) }
                        span class="liquid-tabs__label relative z-1" { (tab.label) }
                    }
                }
            }
        }
    }
}

pub(crate) struct Tab<'a> {
    pub id: &'a str,
    pub label: &'a str,
    pub icon: Option<crate::ui::shell::Icon>,
    /// The message a press sends, as written in the page; none while a press could do nothing.
    pub press: Option<String>,
}
