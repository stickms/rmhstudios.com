//! The frame every site page sits in (`components/shell/`): the phone's bar, the sidebar, the page, the margin and the
//! globe. On a page that loads no script (`viewer::scripted`) every control in it is a link, and nothing is drawn
//! that would need script to work.

mod bar;
pub mod cookie;
mod fab;
mod globe;
mod margin;
mod sidebar;
mod still;
pub mod tree;

use leptos::prelude::*;

use crate::i18n::use_t;
use crate::viewer::{scripted, use_user};

#[component]
pub fn SiteShell(children: Children) -> impl IntoView {
    view! {
        <div class="vibe-app site-shell" data-member=use_user().map(|user| user.id)>
            <a href="#main-content" class="site-skip">
                {use_t("common").s("skipToContent", "Skip to content")}
            </a>
            <bar::ShellBar />
            <div class="site-shell__frame">
                <sidebar::Sidebar />
                // Before the page: a page may be sent while its lists are on their way, and the way out of it is there.
                <globe::GlobeNav />
                <main id="main-content" tabindex="-1" class="site-main page-root">
                    {children()}
                </main>
                <margin::MarginColumn />
            </div>
            {scripted().then(|| view! { <fab::FabLane /> })}
            // Its buttons are script's.
            {scripted().then(|| view! { <cookie::CookieNotice /> })}
        </div>
    }
}
