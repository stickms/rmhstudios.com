use leptos::prelude::*;

use super::bar::Account;
use crate::i18n::use_t;
use crate::icons::{Icon, icon};
use crate::layout::SkeletonLine;
use crate::link::Link;
use crate::nav::foot_links;
use crate::viewer::{scripted, use_user};

/// The desktop's end column: search, the account, the room of the lists that come with script, and the footer links.
#[component]
pub fn MarginColumn() -> impl IntoView {
    let t = use_t("feed");
    let search = t.s("search", "Search");
    let to_top = use_t("c-ui").s("back-to-top", "Back to top");
    let member = use_user().is_some();
    view! {
        <div class="back-to-top-sentinel" style="top:4px" aria-hidden="true"></div>
        <div class="back-to-top-sentinel" style="top:600px" aria-hidden="true"></div>
        <aside class="site-margin" aria-label=t.s("shell-margin-label", "Search and what is new")>
            <div class="site-margin__pin">
                <div class="site-margin__top">
                    <form role="search" class="site-margin__search lq-capsule" action="/explore" method="get">
                        {icon(Icon::Search, "")}
                        <label for="margin-search" class="sr-only">
                            {search}
                        </label>
                        <input
                            data-slot="input"
                            type="search"
                            class="flex h-10 w-full rounded-site border border-site-border bg-site-surface px-3 text-base sm:text-sm text-site-text transition-[border-color] duration-(--m1) ease-[ease] placeholder:text-site-text-muted aria-invalid:border-site-danger disabled:cursor-not-allowed disabled:opacity-50 lq-capsule__field field-bare"
                            id="margin-search"
                            autocomplete="off"
                            placeholder=search
                            name="q"
                        />
                        <kbd class="lq-kbd" aria-hidden="true">
                            "/"
                        </kbd>
                    </form>
                    <Account />
                </div>
            </div>
            <div class="site-margin__track">
                <div class="site-margin__body">
                    <div class="site-margin__notes">
                        <div class="site-margin__page"></div>
                        <ListsReserve />
                    </div>
                    <div class="site-margin__dock">
                        <div class="site-margin__actions">
                            // The composer is not ported: /share opens it, as this link does without script.
                            {member
                                .then(|| {
                                    view! {
                                        <a href="/share" class="site-margin__write">
                                            {icon(Icon::PenLine, "h-5 w-5 shrink-0")}
                                            <span>{t.s("shell-write-post", "Write a post")}</span>
                                        </a>
                                    }
                                })}
                            <button
                                type="button"
                                data-solo=(!member).then_some("true")
                                inert=""
                                aria-label=to_top
                                title=to_top
                                class="site-margin__to-top flex h-11 items-center justify-center rounded-full text-site-text"
                            >
                                {icon(Icon::ArrowUp, "h-5 w-5 shrink-0")}
                            </button>
                        </div>
                        <nav class="site-margin__foot" aria-label=t.s("shell-margin-foot-label", "More pages")>
                            {foot_links(t)
                                .map(|(to, word)| {
                                    view! {
                                        <Link to=to class="site-margin__foot-link">
                                            {word}
                                        </Link>
                                    }
                                })
                                .collect_view()}
                        </nav>
                    </div>
                </div>
            </div>
        </aside>
        // The icons of the rows that `browser/margin.rs` draws.
        {scripted()
            .then(|| {
                view! {
                    <template id="margin-icons">
                        {icon(Icon::ChevronRight, "rtl:-scale-x-100")} {icon(Icon::Circle, "")}
                        {icon(Icon::CircleCheck, "")} {icon(Icon::BookOpen, "")}
                    </template>
                }
            })}
    }
}

/// The lists' room, cut by the pre-paint script to the rows this device last saw (lib/prepaint/margin-lists.ts).
#[component]
fn ListsReserve() -> impl IntoView {
    let t = use_t("feed");
    let lists = [
        ("today", 4, t.s("today-title", "Today")),
        ("tags", 5, t.s("trending", "Trending")),
        ("posts", 3, t.s("margin-popular", "Popular posts")),
        ("people", 3, t.s("who-to-follow", "Who to follow")),
        ("communities", 3, t.s("margin-communities", "Communities")),
        ("library", 3, t.s("margin-library", "From the library")),
    ];
    view! {
        <div aria-hidden="true" class="site-margin__reserve">
            {lists
                .map(|(id, rows, title)| {
                    let tall = matches!(id, "posts" | "people");
                    view! {
                        <section
                            class="site-margin__group"
                            data-tall=tall.then_some("true")
                            style=format!("--rows:var(--margin-{id}, 0)")
                        >
                            <h2 class="site-margin__head">{title}</h2>
                            <ul>
                                {(0..rows)
                                    .map(|row| {
                                        view! {
                                            <li class="site-margin__row">
                                                {(id == "people")
                                                    .then(|| {
                                                        view! {
                                                            <div
                                                                data-slot="skeleton"
                                                                class="bg-site-bg-subtle size-8 shrink-0 rounded-full"
                                                            ></div>
                                                        }
                                                    })} <SkeletonLine width=if row % 2 == 1 { "62%" } else { "46%" } />
                                            </li>
                                        }
                                    })
                                    .collect_view()}
                            </ul>
                        </section>
                    }
                })
                .collect_view()}
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calc::margin::SECTIONS;
    use crate::i18n::Locale;

    #[test]
    fn the_reserve_holds_the_most_rows_of_every_section() {
        let owner = Owner::new();
        let html = owner.with(|| {
            provide_context(Locale::ENGLISH);
            view! { <ListsReserve /> }.to_html()
        });
        for (id, _) in SECTIONS {
            assert!(html.contains(&format!("--rows:var(--margin-{id}, 0)")), "{id}");
        }
        assert_eq!(html.matches("<li").count(), SECTIONS.iter().map(|s| s.1).sum::<usize>());
    }
}
