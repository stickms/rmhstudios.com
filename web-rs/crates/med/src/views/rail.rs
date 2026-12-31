//! The frame's right column from 1280px (`ui/rail/`): the live activity rail, and on the live page the "Today" summary.
//! Its frame is in the server HTML on every width; below 1280px nothing is asked.

use std::collections::BTreeSet;

use leptos::prelude::*;
use site_ui::i18n::use_t;
use site_ui::icons::{Icon, icon};

use crate::app::{Med, use_med};
use crate::engine::listing::{
    self, EVENT_TYPES, LISTS_PATH, Lists, LiveSchool, Mine, Schools, Summary, TRACKER_PATH, Tracker,
};
use crate::engine::programs::Programs;
use crate::query::use_query;
use crate::ui::SchoolCrest;
use crate::ui::controls::MedSearch;
use crate::ui::feed::{use_feed, use_live};
use crate::ui::filters::{MineFilter, MineSelect, save_filters, search_of, use_me, use_mine, use_prefs, use_saved};
use crate::ui::labels;
use crate::ui::rows::{LiveRow, RailSkeleton, TodaySkeleton};
use crate::ui::status::{Status, StatusIcon};
use crate::ui::when::LatestStatus;
use crate::web;

fn use_wide() -> Signal<bool> {
    let wide = RwSignal::new(false);
    Effect::new(move || web::watch_media("(min-width: 1280px)", move |yes| wide.set(yes)));
    wide.into()
}

/// The newest reported events, with a search and filters of the rail's own.
#[component]
pub fn ActivityRail() -> impl IntoView {
    let med = use_med();
    let t = use_t("medschools");
    let shown = use_wide();
    let saved = use_saved();
    let prefs = use_prefs(med, shown);
    let search = search_of(med);
    // This visit's pick, else what this device saved for the rail, else the page's program set and every event.
    let picked_programs = RwSignal::new(None::<Programs>);
    let picked_types = RwSignal::new(None::<Vec<&'static str>>);
    let picked_mine = RwSignal::new(None::<Option<Mine>>);
    let kept = saved.clone();
    let programs = Memo::new(move |_| {
        picked_programs.get().or_else(|| kept.with(|s| s.rail.programs)).unwrap_or_else(|| {
            let device = kept.with(|s| s.page.programs);
            listing::view_programs(search.with(|s| s.programs), device, prefs.get().as_deref()).0
        })
    });
    let kept = saved.clone();
    let types = Memo::new(move |_| {
        picked_types.get().or_else(|| kept.with(|s| s.rail.types.clone())).unwrap_or_else(|| EVENT_TYPES.to_vec())
    });
    let device = Signal::derive(move || saved.with(|s| s.rail.mine.clone()));
    let mine = use_mine(med, picked_mine.into(), device, shown);

    let text = RwSignal::new(String::new());
    let q = RwSignal::new(String::new());
    let asked = StoredValue::new(0_u32);
    let typed = Callback::new(move |value: String| {
        text.set(value.clone());
        asked.update_value(|n| *n += 1);
        let this = asked.get_value();
        web::later(250, move || {
            if asked.try_get_value() == Some(this) {
                q.set(value.trim().to_owned());
            }
        });
    });
    let no_schools = Memo::new(move |_| {
        mine.choice.get().is_some() && mine.slugs.with(|s| s.as_ref().is_some_and(|s| s.is_empty()))
    });
    let path = Signal::derive(move || {
        (shown.get() && !no_schools.get()).then(|| {
            let schools = mine.slugs.get().and_then(|s| listing::schools_param(&s));
            types.with(|types| listing::rail_path(&q.get(), types, programs.get(), schools.as_deref()))
        })
    });
    let open_label = t.s("rail-open-icon", "Open live activity");
    let empty =
        move || view! { <p class="medapp-sub medapp-rail-empty">{t.s("rail-empty", "Nothing matches yet.")}</p> };
    let body = Memo::new(move |_| (shown.get(), no_schools.get()));

    view! {
        <section aria-labelledby="medschools-rail-heading" class="medapp-panel medapp-panel--rail">
            <div class="medapp-rail-top">
                <div class="medapp-rail-head">
                    <h2 id="medschools-rail-heading" class="medapp-headicon">
                        {icon(Icon::Activity, "size-4")}
                        {t.s("rail-title", "Live activity")}
                    </h2>
                    <a href="/med/live" class="medapp-round" aria-label=open_label title=open_label>
                        {icon(Icon::SquareArrowOutUpRight, "size-4.5")}
                    </a>
                </div>
                <div class="medapp-rail-search">
                    <MedSearch
                        class="medapp-rail-search__field"
                        label=t.s("rail-search-label", "Search activity")
                        placeholder=t.s("rail-search-hint", "School, city or state")
                        maxlength=listing::Q_MAX as u32
                        value=text
                        on_change=typed
                    />
                    <RailFilters
                        types=types
                        on_types=Callback::new(move |next: Vec<&'static str>| {
                            picked_types.set(Some(next.clone()));
                            save_filters(|s| s.rail.types = Some(next));
                        })
                        programs=programs
                        on_programs=Callback::new(move |next| {
                            picked_programs.set(Some(next));
                            save_filters(|s| s.rail.programs = Some(next));
                        })
                        mine=mine
                        on_mine=Callback::new(move |next: Option<Mine>| {
                            picked_mine.set(Some(next.clone()));
                            save_filters(|s| s.rail.mine = next);
                        })
                    />
                </div>
            </div>
            {move || match body.get() {
                (true, true) => empty().into_any(),
                (true, false) => untrack(|| view! { <RailFeed path=path shown=shown /> }).into_any(),
                (false, _) => view! { <RailSkeleton /> }.into_any(),
            }}
        </section>
    }
}

/// The rail's list: older pages load as its end scrolls into view.
#[component]
fn RailFeed(path: Signal<Option<String>>, shown: Signal<bool>) -> impl IntoView {
    let t = use_t("medschools");
    let feed = use_feed(path, shown);
    let sentinel = NodeRef::<leptos::html::Div>::new();
    #[cfg(feature = "hydrate")]
    {
        use wasm_bindgen::JsCast;
        use wasm_bindgen::closure::Closure;
        let held = StoredValue::new_local(None::<(web_sys::IntersectionObserver, Closure<dyn FnMut(js_sys::Array)>)>);
        let stop = move || {
            held.try_update_value(|held| {
                if let Some((observer, _)) = held.as_ref() {
                    observer.disconnect();
                }
                *held = None;
            });
        };
        Effect::new(move || {
            let on = feed.cursor.with(Option::is_some) && !feed.loading_older.get() && !feed.older_failed.get();
            // More rows move the end: watch it anew.
            feed.rows.with(Vec::len);
            let node = sentinel.get();
            stop();
            let (true, Some(node)) = (on, node) else { return };
            let seen = Closure::<dyn FnMut(js_sys::Array)>::new(move |entries: js_sys::Array| {
                let at_end =
                    entries.iter().any(|e| e.unchecked_into::<web_sys::IntersectionObserverEntry>().is_intersecting());
                if at_end {
                    feed.older.run(());
                }
            });
            let options = web_sys::IntersectionObserverInit::new();
            options.set_root_margin("200px 0px");
            let Ok(observer) = web_sys::IntersectionObserver::new_with_options(seen.as_ref().unchecked_ref(), &options)
            else {
                return;
            };
            observer.observe(&node);
            held.set_value(Some((observer, seen)));
        });
        on_cleanup(stop);
    }
    let failed = Memo::new(move |_| feed.failed.get() && !feed.ready.get());
    // Nothing of this filter yet: the skeleton. Later refetches keep the rows.
    let ready = Memo::new(move |_| feed.ready.get());
    let empty = Memo::new(move |_| feed.rows.with(Vec::is_empty));
    let more = Memo::new(move |_| feed.cursor.with(Option::is_some));
    let waited = !ready.get_untracked();
    move || {
        if failed.get() {
            return view! { <p class="medapp-sub">{t.s("live-load-failed", "Could not load the live feed.")}</p> }
                .into_any();
        }
        if !ready.get() {
            return view! { <RailSkeleton /> }.into_any();
        }
        if empty.get() {
            return view! { <p class="medapp-sub medapp-rail-empty">{t.s("rail-empty", "Nothing matches yet.")}</p> }
                .into_any();
        }
        view! {
            <div
                class=move || {
                    [
                        "medapp-swap",
                        if feed.stale.get() { " medapp-stale" } else { "" },
                        if waited { " arrive" } else { "" },
                    ]
                        .concat()
                }
                aria-busy=move || feed.stale.get().then_some("true")
            >
                <ul class="medapp-rows">
                    <For
                        each=move || feed.rows.get()
                        key=|r| (r.id.clone(), r.wave)
                        children=move |r| {
                            let arrived = feed.arrived(&r.id);
                            view! { <LiveRow event=r compact=true arrived=arrived /> }
                        }
                    />
                </ul>
                {move || more.get().then(|| view! { <div node_ref=sentinel aria-hidden="true" class="h-px"></div> })}
                {move || {
                    feed
                        .loading_older
                        .get()
                        .then(|| view! { <p class="medapp-sub">{t.s("rail-loading", "Loading")}</p> })
                }}
                {move || {
                    feed
                        .older_failed
                        .get()
                        .then(|| {
                            view! {
                                <button
                                    type="button"
                                    class="medapp-link text-start text-xs"
                                    on:click=move |_| feed.older.run(())
                                >
                                    {t.s("rail-older-retry", "Could not load more. Try again")}
                                </button>
                            }
                        })
                }}
            </div>
        }
        .into_any()
    }
}

/// The event types, programs and "My schools" behind one button beside the search.
#[component]
fn RailFilters(
    types: Memo<Vec<&'static str>>,
    on_types: Callback<Vec<&'static str>>,
    programs: Memo<Programs>,
    on_programs: Callback<Programs>,
    mine: MineFilter,
    on_mine: Callback<Option<Mine>>,
) -> impl IntoView {
    let t = use_t("medschools");
    let open = RwSignal::new(false);
    let wrap = NodeRef::<leptos::html::Div>::new();
    let button = NodeRef::<leptos::html::Button>::new();
    let panel = NodeRef::<leptos::html::Div>::new();
    let close = move || {
        open.set(false);
        if let Some(button) = button.get_untracked() {
            let _ = button.focus();
        }
    };
    let focus_first = move || {
        #[cfg(feature = "hydrate")]
        {
            use wasm_bindgen::JsCast;
            if let Some(panel) = panel.get_untracked()
                && let Ok(Some(first)) = panel.query_selector("input, button, [tabindex]")
                && let Some(first) = first.dyn_ref::<web_sys::HtmlElement>()
            {
                let _ = first.focus();
            }
        }
    };
    #[cfg(feature = "hydrate")]
    {
        use wasm_bindgen::JsCast;
        let document = leptos::prelude::document();
        let down = site_ui::browser::dom::on(&document, "pointerdown", move |e| {
            let at = e.target().and_then(|t| t.dyn_into::<web_sys::Node>().ok());
            if wrap.try_get_untracked().flatten().is_some_and(|w| !w.contains(at.as_ref())) {
                let _ = open.try_set(false);
            }
        });
        let key = site_ui::browser::dom::on(&document, "keydown", move |e| {
            let escape = e.dyn_ref::<web_sys::KeyboardEvent>().is_some_and(|k| k.key() == "Escape");
            if escape && open.try_get_untracked() == Some(true) {
                close();
            }
        });
        let held = StoredValue::new_local(Some((down, key)));
        on_cleanup(move || held.dispose());
    }
    let on = Memo::new(move |_| {
        usize::from(types.with(Vec::len) < EVENT_TYPES.len())
            + usize::from(!programs.get().is_all())
            + usize::from(mine.signed_in && mine.choice.get().is_some())
    });
    let label = t.s("rail-filters-label", "Filters");
    let name = move || match on.get() {
        0 => label.to_owned(),
        n => t.s("rail-filters-on", "Filters, {{n}} on").replace("{{n}}", &n.to_string()),
    };
    let type_row = move |kind: &'static str| {
        let checked = move || types.with(|t| t.contains(&kind));
        view! {
            <label class="medapp-checkrow medapp-railfilter__row">
                <input
                    type="checkbox"
                    class="medapp-check"
                    checked=untrack(checked)
                    prop:checked=checked
                    aria-disabled=move || (checked() && types.with(Vec::len) <= 1).then_some("true")
                    on:change:target=move |e| {
                        let value = types.get_untracked();
                        let had = value.contains(&kind);
                        if had && value.len() <= 1 {
                            e.target().set_checked(true);
                            return;
                        }
                        let next = EVENT_TYPES
                            .into_iter()
                            .filter(|x| if *x == kind { !had } else { value.contains(x) })
                            .collect();
                        on_types.run(next);
                    }
                />
                {Status::of(kind).map(|status| view! { <StatusIcon status=status size="sm" /> })}
                <span>{labels::event(kind)}</span>
            </label>
        }
    };
    let program_row = move |key: usize| {
        let checked = move || programs.get().has(key);
        view! {
            <label class="medapp-checkrow medapp-railfilter__row">
                <input
                    type="checkbox"
                    class="medapp-check"
                    checked=untrack(checked)
                    prop:checked=checked
                    aria-disabled=move || (checked() && programs.get() == Programs::of([key])).then_some("true")
                    on:change:target=move |e| {
                        let next = programs.get_untracked().toggle(key);
                        if next == programs.get_untracked() {
                            e.target().set_checked(true);
                            return;
                        }
                        on_programs.run(next);
                    }
                />
                <span>{labels::program_key(key)}</span>
            </label>
        }
    };
    view! {
        <div node_ref=wrap class="medapp-railfilter">
            <button
                node_ref=button
                type="button"
                class=move || {
                    if on.get() > 0 {
                        "medapp-round medapp-round--current medapp-railfilter__on"
                    } else {
                        "medapp-round"
                    }
                }
                aria-label=name
                title=name
                aria-expanded=move || open.get().to_string()
                aria-controls="medschools-railfilter-panel"
                aria-haspopup="dialog"
                on:click=move |_| {
                    open.update(|o| *o = !*o);
                    // Once the panel is shown.
                    if open.get_untracked() {
                        web::later(0, focus_first);
                    }
                }
            >
                {icon(Icon::SlidersHorizontal, "size-4")}
                {move || (on.get() > 0).then(|| view! { <span aria-hidden="true">{on.get()}</span> })}
            </button>
            <div
                node_ref=panel
                id="medschools-railfilter-panel"
                role="dialog"
                aria-label=label
                class="medapp-railfilter__panel"
                hidden=move || !open.get()
            >
                <fieldset class="medapp-railfilter__group">
                    <legend class="medapp-railfilter__legend">{t.s("rail-filters-events", "Events")}</legend>
                    {EVENT_TYPES.into_iter().map(type_row).collect_view()}
                </fieldset>
                <fieldset class="medapp-railfilter__group medapp-railfilter__group--grid">
                    <legend class="medapp-railfilter__legend">{t.s("program-set-label", "Programs")}</legend>
                    {(0..4).map(program_row).collect_view()}
                </fieldset>
                {mine
                    .signed_in
                    .then(|| {
                        view! {
                            <div class="medapp-railfilter__group">
                                <span class="medapp-railfilter__legend" aria-hidden="true">
                                    {t.s("index-mine-label", "My schools")}
                                </span>
                                <MineSelect compact=true value=mine.choice lists=mine.lists on_change=on_mine />
                            </div>
                        }
                    })}
                <div class="medapp-railfilter__foot">
                    {move || {
                        (on.get() > 0)
                            .then(|| {
                                view! {
                                    <button
                                        type="button"
                                        data-slot="med-button"
                                        data-variant="tertiary"
                                        class="medapp-btn medapp-btn--tertiary"
                                        on:click=move |_| {
                                            on_types.run(EVENT_TYPES.to_vec());
                                            on_programs.run(Programs::ALL);
                                            if mine.signed_in {
                                                on_mine.run(None);
                                            }
                                            // This button goes once nothing is on: focus stays in the panel.
                                            focus_first();
                                        }
                                    >
                                        {t.s("rail-filters-reset", "Show everything")}
                                    </button>
                                }
                            })
                    }}
                    <button
                        type="button"
                        data-slot="med-button"
                        data-variant="secondary"
                        class="medapp-btn"
                        on:click=move |_| close()
                    >
                        {t.s("multi-select-done", "Done")}
                    </button>
                </div>
            </div>
        </div>
    }
}

/// The live page's column: its own summary in place of the rail, which would repeat the page's feed.
#[component]
pub fn TodayRail() -> impl IntoView {
    let wide = use_wide();
    let on = Memo::new(move |_| wide.get());
    view! {
        <section class="medapp-panel medapp-panel--rail medapp-today" data-today-rail="">
            {move || {
                if on.get() {
                    untrack(|| view! { <TodaySummary on=wide /> }).into_any()
                } else {
                    view! { <TodaySkeleton /> }.into_any()
                }
            }}
        </section>
    }
}

#[component]
fn TodaySummary(on: Signal<bool>) -> impl IntoView {
    let med = use_med();
    let t = use_t("medschools");
    let search = search_of(med);
    let saved = use_saved();
    let prefs = use_prefs(med, on);
    // The page's own filters, resolved the same way, so the column and the feed count the same events.
    let kept = saved.clone();
    let programs = Memo::new(move |_| {
        let device = kept.with(|s| s.page.programs);
        listing::view_programs(search.with(|s| s.programs), device, prefs.get().as_deref()).0
    });
    let kept = saved.clone();
    let states = Memo::new(move |_| {
        search.with(|s| s.states.clone()).or_else(|| kept.with(|s| s.page.states.clone())).unwrap_or_default()
    });
    let url = Signal::derive(move || search.with(|s| s.mine.clone()).map(Some));
    let device = Signal::derive(move || saved.with(|s| s.page.mine.clone()));
    let mine = use_mine(med, url, device, on);
    let none = Memo::new(move |_| mine.slugs.with(|s| s.as_ref().is_some_and(|s| s.is_empty())));
    let path = Memo::new(move |_| {
        (on.get() && !none.get()).then(|| {
            let schools = mine.slugs.get().and_then(|s| listing::schools_param(&s));
            listing::summary_path(programs.get(), &states.get(), schools.as_deref())
        })
    });
    let query = use_query::<Summary>(move || path.get());
    use_live(on, true, move || query.refetch());
    let shown = RwSignal::new(None::<String>);
    Effect::new(move || {
        if query.data.with(Option::is_some) {
            shown.set(path.get_untracked());
        }
    });
    let ready = Memo::new(move |_| none.get() || query.data.with(Option::is_some));
    let failed = Memo::new(move |_| !ready.get() && query.error.with(Option::is_some));
    let stale = Memo::new(move |_| !none.get() && query.stale.get() && shown.get() != path.get());
    let data = move || {
        if none.get() { std::sync::Arc::default() } else { query.data.get().unwrap_or_default() }
    };
    let waited = !ready.get_untracked();

    let blocks = move || {
        let counts = move || {
            let counts = data().counts.clone();
            if counts.is_empty() {
                return view! {
                    <p class="medapp-today__none">
                        {t.s("live-today-counts-none", "Nothing reported in the last 24 hours.")}
                    </p>
                }
                .into_any();
            }
            view! {
                <ul class="medapp-rows">
                    {counts.into_iter().map(|c| count_row(med, &c.event_type, c.count)).collect_view()}
                </ul>
            }
            .into_any()
        };
        let waves = move || {
            let waves = data();
            (!waves.waves.is_empty()).then(|| {
                let rows = waves
                    .waves
                    .iter()
                    .map(|w| {
                        let meta = t
                            .s("live-today-wave-row", "Interview wave · {{n}} today")
                            .replace("{{n}}", &w.count.to_string());
                        school_row(&w.school, Some(meta), ().into_any())
                    })
                    .collect_view();
                today_block(
                    "medschools-today-waves",
                    Icon::Waves,
                    t.s("live-today-waves-title", "Waves now"),
                    view! { <ul class="medapp-rows">{rows}</ul> }.into_any(),
                )
            })
        };
        let active = move || {
            let active = data();
            (!active.active.is_empty()).then(|| {
                let rows = active
                    .active
                    .iter()
                    .map(|a| {
                        let end = view! {
                            <span class="medapp-today__count">
                                {a.count} <span class="sr-only">
                                    " " {t.s("live-today-active-count", "reported events")}
                                </span>
                            </span>
                        };
                        school_row(&a.school, None, end.into_any())
                    })
                    .collect_view();
                today_block(
                    "medschools-today-active",
                    Icon::TrendingUp,
                    t.s("live-today-active-title", "Most active, last 24 hours"),
                    view! { <ul class="medapp-rows">{rows}</ul> }.into_any(),
                )
            })
        };
        view! {
            <div
                class=move || {
                    [
                        "medapp-today__blocks medapp-swap",
                        if stale.get() { " medapp-stale" } else { "" },
                        if waited { " arrive" } else { "" },
                    ]
                        .concat()
                }
                aria-busy=move || stale.get().then_some("true")
            >
                {today_block(
                    "medschools-today-counts",
                    Icon::Clock3,
                    t.s("live-today-counts-title", "Reported in the last 24 hours"),
                    view! { {counts} }.into_any(),
                )}
                {waves}
                {active}
                {med.signed_in().then(|| view! { <YourSchools on=on programs=programs /> })}
            </div>
        }
    };
    move || {
        if failed.get() {
            view! {
                <p class="medapp-today__none">{t.s("live-today-failed", "Could not load today's summary.")}</p>
            }
            .into_any()
        } else if ready.get() {
            untrack(blocks).into_any()
        } else {
            view! { <TodaySkeleton /> }.into_any()
        }
    }
}

fn today_block(id: &'static str, what: Icon, title: &'static str, body: AnyView) -> impl IntoView {
    view! {
        <section class="medapp-today__block" aria-labelledby=id>
            <h2 id=id class="medapp-today__h medapp-headicon">
                {icon(what, "size-4")}
                {title}
            </h2>
            {body}
        </section>
    }
}

/// A row filters the live page to its type, and shows as pressed while it does.
fn count_row(med: Med, kind: &str, count: u64) -> impl IntoView + use<> {
    let kind = EVENT_TYPES.into_iter().find(|k| *k == kind);
    kind.map(|kind| {
        let status = Status::of(kind);
        let pressed = move || med.param("type").is_some_and(|t| t.eq_ignore_ascii_case(kind));
        view! {
            <li class="medapp-today__item">
                <button
                    type="button"
                    class="medapp-today__row medapp-today__btn"
                    aria-pressed=move || pressed().to_string()
                    on:click=move |_| {
                        let next = (!pressed()).then_some(kind);
                        med.set_query(&[("type", next)], false);
                    }
                >
                    {status.map(|status| view! { <StatusIcon status=status size="sm" /> })}
                    <span class=format!(
                        "medapp-status-text medapp-status--{} medapp-today__label",
                        status.map_or("", Status::stem),
                    )>{labels::event(kind)}</span>
                    <span class="medapp-today__count">{count}</span>
                </button>
            </li>
        }
    })
}

fn school_row(school: &LiveSchool, meta: Option<String>, end: AnyView) -> impl IntoView + use<> {
    row(&school.slug, &school.name, meta, end)
}

fn row(slug: &str, name: &str, meta: Option<String>, end: AnyView) -> impl IntoView + use<> {
    view! {
        <li class="medapp-today__item medapp-today__row">
            <SchoolCrest slug=slug.to_owned() name=name.to_owned() size=24 />
            <span class="medapp-today__body">
                <a href=format!("/med/{slug}") class="medapp-today__name">
                    {name.to_owned()}
                </a>
                {meta.map(|meta| view! { <span class="medapp-today__meta">{meta}</span> })}
            </span>
            {end}
        </li>
    }
}

/// Signed in only: the newest public status at the member's schools. WHICH schools is private, WHAT happened is the
/// public list's; the two meet here.
#[component]
fn YourSchools(on: Signal<bool>, programs: Memo<Programs>) -> impl IntoView {
    let t = use_t("medschools");
    let lists = use_me::<Lists>(move || on.get().then(|| LISTS_PATH.to_owned()));
    let tracker = use_me::<Tracker>(move || on.get().then(|| TRACKER_PATH.to_owned()));
    let schools =
        use_query::<Schools>(move || on.get().then(|| listing::schools_path(None, &[], programs.get(), false)));
    use_live(on, false, move || schools.refetch());
    let ready = Memo::new(move |_| {
        (lists.data.with(Option::is_some) || lists.error.with(Option::is_some))
            && (tracker.data.with(Option::is_some) || tracker.error.with(Option::is_some))
            && (schools.data.with(Option::is_some) || schools.error.with(Option::is_some))
    });
    let slugs = Memo::new(move |_| {
        let lists = lists.data.get();
        let tracker = tracker.data.get();
        let mut slugs: BTreeSet<String> =
            listing::mine_slugs(Some(&Mine::Lists), None, lists.as_deref()).unwrap_or_default();
        slugs.extend(listing::mine_slugs(Some(&Mine::Cycle), tracker.as_deref(), None).unwrap_or_default());
        slugs
    });
    let body = move || {
        if !ready.get() {
            return view! {
                <ul class="medapp-rows" aria-hidden="true">
                    {(0..3)
                        .map(|_| {
                            view! {
                                <li class="medapp-today__item medapp-today__row">
                                    <span class="medapp-skeleton medapp-skeleton--disc"></span>
                                    <span class="medapp-skeleton h-3 w-32 max-w-full"></span>
                                </li>
                            }
                        })
                        .collect_view()}
                </ul>
            }
            .into_any();
        }
        let rows = schools
            .data
            .get()
            .map(|d| slugs.with(|slugs| listing::your_schools(slugs, &d.schools)))
            .unwrap_or_default();
        if rows.is_empty() {
            let words = if slugs.with(BTreeSet::is_empty) {
                t.s("live-today-yours-empty", "Add schools to a list or your tracker to follow them here.")
            } else {
                t.s("live-today-yours-none", "Nothing reported at your schools yet.")
            };
            return view! { <p class="medapp-today__none">{words}</p> }.into_any();
        }
        view! {
            <ul class="medapp-rows">
                {rows
                    .into_iter()
                    .map(|s| {
                        let end = s.latest.clone().map(|latest| view! { <LatestStatus latest=latest /> });
                        row(&s.slug, &s.name, None, end.into_any())
                    })
                    .collect_view()}
            </ul>
        }
        .into_any()
    };
    today_block("medschools-today-yours", Icon::Bookmark, t.s("live-today-yours-title", "Your schools"), {
        view! { {body} }.into_any()
    })
}
