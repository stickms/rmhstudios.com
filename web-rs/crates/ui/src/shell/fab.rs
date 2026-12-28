//! The phone's floating actions (`components/shell/FabLane.tsx`): one pill in the bottom-right lane holding "Back to
//! top", once the page is scrolled, and on the feed "Write a post". `browser/scrolled.rs` shows and works it.

use leptos::prelude::*;

use crate::i18n::use_t;
use crate::icons::{Icon, icon};
use crate::link::current_path;
use crate::viewer::use_user;

#[component]
pub fn FabLane() -> impl IntoView {
    let t = use_t("feed");
    let to_top = use_t("c-ui").s("back-to-top", "Back to top");
    let write = t.s("shell-write-post", "Write a post");
    let compose = use_user().is_some() && &*current_path() == "/";
    view! {
        <div class="back-to-top-sentinel" style="top:600px" aria-hidden="true"></div>
        <div
            data-floating="fab"
            data-shown=compose.then_some("true")
            inert=(!compose).then_some("")
            class="fab-lane floating-fab-lane surface-overlay fixed z-40 flex rounded-full xl:hidden"
        >
            <button
                type="button"
                data-solo=(!compose).then_some("true")
                inert=""
                aria-label=to_top
                title=to_top
                class="fab-lane__top flex size-11 items-center justify-center rounded-full text-site-text hover:bg-site-bg-subtle"
            >
                {icon(Icon::ArrowUp, "h-5 w-5 shrink-0")}
            </button>
            {compose
                .then(|| {
                    view! {
                        <a
                            href="/share"
                            aria-label=write
                            title=write
                            class="flex size-11 items-center justify-center rounded-full text-site-text hover:bg-site-bg-subtle"
                        >
                            {icon(Icon::PenLine, "h-5 w-5 shrink-0")}
                        </a>
                    }
                })}
        </div>
    }
}
