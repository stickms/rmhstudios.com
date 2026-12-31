//! The rows of the live feed and the placeholders in the shapes of what they stand for (`LiveRow.tsx`,
//! `skeletons.tsx`, `rail/RailSkeleton.tsx`, `rail/TodaySkeleton.tsx`).

use leptos::prelude::*;
use site_ui::i18n::use_t;

use super::SchoolCrest;
use super::labels;
use super::status::{Status, StatusIcon};
use super::when::EventTime;
use crate::engine::listing::{LiveEvent, is_day_only};

/// One reported event. `compact` is the rail's: name, status and time only.
#[component]
pub fn LiveRow(event: LiveEvent, #[prop(default = false)] compact: bool, arrived: bool) -> impl IntoView {
    let t = use_t("medschools");
    let status = Status::of(&event.event_type);
    let day_only = is_day_only(&event.source, &event.occurred_at);
    let phd = (event.program.as_deref() == Some("PHD")).then(|| labels::program("PHD", Some(&event.school.degree)));
    let meta = (!compact).then(|| {
        let program = labels::program(event.program.as_deref().unwrap_or("NONE"), Some(&event.school.degree));
        let place = t
            .s("live-row-place", "{{program}} · {{city}}, {{state}}")
            .replace("{{program}}", program)
            .replace("{{city}}", &event.school.city)
            .replace("{{state}}", &event.school.state);
        let wave = event.wave.then(|| format!(" · {}", t.s("live-wave", "Part of a wave")));
        view! { <p class="medapp-row__meta">{place} " · " {labels::source(&event.source)} {wave}</p> }
    });
    let class = [
        "medapp-row medapp-liverow",
        if compact { " medapp-row--compact" } else { "" },
        if arrived { " arrive" } else { "" },
    ]
    .concat();
    view! {
        <li class=class>
            <span class="medapp-crestbadge">
                <SchoolCrest slug=event.school.slug.clone() name=event.school.name.clone() size=40 />
                {status
                    .map(|status| view! { <StatusIcon status=status size="xs" class="medapp-crestbadge__badge" /> })}
            </span>
            <div class="medapp-row__body">
                <p class="medapp-row__name">
                    <a href=format!("/med/{}", event.school.slug)>{event.school.name.clone()}</a>
                </p>
                <p class="medapp-row__status">
                    <span class=format!(
                        "medapp-status-text medapp-status--{}",
                        status.map_or("", Status::stem),
                    )>{labels::event(&event.event_type)}</span>
                </p>
                {meta}
            </div>
            <div class="medapp-liverow__end">
                <EventTime
                    iso=event.occurred_at
                    day_only=day_only
                    relative=true
                    end=true
                    class="medapp-liverow__when"
                />
                {phd.map(|phd| view! { <span class="medapp-progbadge">{phd}</span> })}
            </div>
        </li>
    }
}

/// `skeleton` until `ready`, then the content, faded in only when the skeleton was seen. A changed filter never brings
/// the skeleton back: the old content is dimmed (`stale`).
#[component]
pub fn SkeletonSwap(
    #[prop(into)] ready: Signal<bool>,
    #[prop(into)] stale: Signal<bool>,
    #[prop(into)] skeleton: ViewFn,
    children: ChildrenFn,
) -> impl IntoView {
    let ready = Memo::new(move |_| ready.get());
    let waited = !ready.get_untracked();
    let loading = use_t("medschools").s("loading", "Loading…");
    move || {
        if ready.get() {
            let class = move || {
                [if waited { "arrive " } else { "" }, "medapp-swap", if stale.get() { " medapp-stale" } else { "" }]
                    .concat()
            };
            view! {
                <div class=class aria-busy=move || stale.get().then_some("true")>
                    {untrack(|| children())}
                </div>
            }
            .into_any()
        } else {
            view! {
                <div class="medapp-swap" role="status" aria-busy="true">
                    {untrack(|| skeleton.run())}
                    <span class="sr-only">{loading}</span>
                </div>
            }
            .into_any()
        }
    }
}

/// One line of placeholder text inside an element that sets the font.
#[component]
pub fn SkeletonLine(width: &'static str, #[prop(default = "")] class: &'static str) -> impl IntoView {
    view! {
        <span aria-hidden="true" class=format!("flex h-[1lh] items-center {class}")>
            <span class="medapp-skeleton h-[0.72em] max-w-full" style=format!("inline-size:{width}")></span>
        </span>
    }
}

const WIDTHS: [&str; 8] = ["14rem", "11rem", "16rem", "12rem", "15rem", "10rem", "13rem", "12.5rem"];

#[component]
pub fn SchoolRowsSkeleton() -> impl IntoView {
    view! {
        <ul aria-hidden="true" class="medapp-panel medapp-rows">
            {WIDTHS
                .into_iter()
                .map(|width| {
                    view! {
                        <li class="medapp-row medapp-schoolrow">
                            <span class="medapp-crestbadge">
                                <span class="medapp-skeleton medapp-crest medapp-crest--40"></span>
                            </span>
                            <div class="medapp-row__body">
                                <p class="medapp-row__name">
                                    <SkeletonLine width=width />
                                </p>
                                <p class="medapp-row__meta">
                                    <SkeletonLine width="9rem" />
                                </p>
                                <p class="medapp-row__meta medapp-row__reported">
                                    <SkeletonLine width="10rem" />
                                </p>
                            </div>
                            <span class="medapp-latest">
                                <span class="medapp-latest__text">
                                    <SkeletonLine width="5rem" class="medapp-latest__label" />
                                    <SkeletonLine width="3.5rem" class="medapp-latest__when" />
                                </span>
                                <span class="medapp-skeleton medapp-skeleton--disc medapp-status-icon--sm medapp-latest__disc"></span>
                            </span>
                            <span class="medapp-skeleton medapp-round"></span>
                        </li>
                    }
                })
                .collect_view()}
        </ul>
    }
}

#[component]
pub fn LiveRowsSkeleton() -> impl IntoView {
    view! {
        <div aria-hidden="true" class="medapp-panel">
            <ul class="medapp-rows">
                {WIDTHS
                    .into_iter()
                    .map(|width| {
                        view! {
                            <li class="medapp-row medapp-liverow">
                                <span class="medapp-crestbadge">
                                    <span class="medapp-skeleton medapp-crest medapp-crest--40"></span>
                                </span>
                                <div class="medapp-row__body">
                                    <p class="medapp-row__name">
                                        <SkeletonLine width=width />
                                    </p>
                                    <p class="medapp-row__status">
                                        <SkeletonLine width="7rem" />
                                    </p>
                                    <p class="medapp-row__meta">
                                        <SkeletonLine width="12rem" />
                                    </p>
                                </div>
                                <SkeletonLine width="3.5rem" class="medapp-liverow__when" />
                            </li>
                        }
                    })
                    .collect_view()}
            </ul>
        </div>
    }
}

#[component]
pub fn RailSkeleton() -> impl IntoView {
    let loading = use_t("medschools").s("rail-feed-loading", "Loading recent activity…");
    view! {
        <ul class="medapp-rows" aria-hidden="true" data-rail-skeleton="">
            {(0..8)
                .map(|_| {
                    view! {
                        <li class="medapp-row medapp-liverow medapp-row--compact">
                            <span class="medapp-skeleton medapp-skeleton--crest"></span>
                            <span class="medapp-row__body medapp-skeleton-lines">
                                <span class="medapp-skeleton h-4 w-40 max-w-full"></span>
                                <span class="medapp-skeleton h-3 w-24 max-w-full"></span>
                            </span>
                            <span class="medapp-skeleton h-3 w-14"></span>
                        </li>
                    }
                })
                .collect_view()}
        </ul>
        <p role="status" class="sr-only">
            {loading}
        </p>
    }
}

#[component]
pub fn TodaySkeleton() -> impl IntoView {
    let loading = use_t("medschools").s("today-loading", "Loading today’s summary…");
    view! {
        <div class="medapp-today__blocks" data-today-skeleton="">
            <p role="status" class="sr-only">
                {loading}
            </p>
            {(0..2)
                .map(|_| {
                    view! {
                        <div aria-hidden="true" class="medapp-today__block">
                            <span class="medapp-skeleton h-4 w-44 max-w-full"></span>
                            <ul class="medapp-rows">
                                {(0..5)
                                    .map(|_| {
                                        view! {
                                            <li class="medapp-today__item medapp-today__row">
                                                <span class="medapp-skeleton medapp-skeleton--disc"></span>
                                                <span class="medapp-skeleton h-3 w-32 max-w-full"></span>
                                                <span class="medapp-skeleton ms-auto h-3 w-6"></span>
                                            </li>
                                        }
                                    })
                                    .collect_view()}
                            </ul>
                        </div>
                    }
                })
                .collect_view()}
        </div>
    }
}
