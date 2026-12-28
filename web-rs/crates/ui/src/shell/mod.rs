//! The frame every site page sits in (`components/shell/`): the phone's bar, the sidebar, the page, the margin and the
//! globe. This is its form in a page that loads no script, for a signed-out reader: every control in it is a link, and
//! nothing is drawn that would need script to work.

mod bar;
mod globe;
mod margin;
mod sidebar;

use leptos::prelude::*;

use crate::i18n::use_t;

#[component]
pub fn SiteShell(children: Children) -> impl IntoView {
    view! {
        <div class="vibe-app site-shell">
            <a href="#main-content" class="site-skip">
                {use_t("common").s("skipToContent", "Skip to content")}
            </a>
            <bar::ShellBar />
            <div class="site-shell__frame">
                <sidebar::Sidebar />
                <main id="main-content" tabindex="-1" class="site-main page-root">
                    {children()}
                </main>
                <margin::MarginColumn />
                <globe::GlobeNav />
            </div>
        </div>
    }
}
