//! The frame of every med page (`ui/shell/MedApp.tsx`): the bar over the main column, and the live rail from 1280px.

mod bar;
pub mod source;
pub mod theme;

use leptos::prelude::*;
use site_ui::i18n::use_t;

use crate::app::{Route, use_med};
use crate::views::rail::{ActivityRail, TodayRail};

pub use source::{Source, use_source};

/// What the frame and the page inside it both read. Before the page: a page is built before its frame.
pub(crate) fn provide(med: crate::app::Med) {
    Source::provide(med);
    theme::Mode::provide();
}

#[component]
pub fn Frame(children: Children) -> impl IntoView {
    let med = use_med();
    let t = use_t("medschools");
    let rail = if med.route == Route::Live {
        view! {
            <aside class="medapp-rail" aria-label=t.s("live-today-label", "Today")>
                <TodayRail />
            </aside>
        }
        .into_any()
    } else {
        view! {
            <aside class="medapp-rail" aria-label=t.s("shell-rail-label", "Live activity")>
                <ActivityRail />
            </aside>
        }
        .into_any()
    };
    // `AppShell`'s root, which the app tier's sheet reads.
    view! {
        <div class="app-theme medapp-theme" data-app-theme="dark" data-tier="app" data-fluid-press-scope="">
            <div class="app-page medapp-page">
                <div class="medapp-frame">
                    <div class="medapp-grid">
                        <div class="medapp-col">
                            <bar::TopBar />
                            <main id="main-content" class="medapp-main">
                                {children()}
                            </main>
                        </div>
                        {rail}
                    </div>
                </div>
            </div>
        </div>
    }
}
