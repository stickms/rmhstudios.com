//! `/med/live`: the latest reported events across schools (`LivePage.tsx`, `app/routes/med/live.tsx`).

use leptos::prelude::*;
use site_ui::address::Address;
use site_ui::i18n::use_t;

use crate::engine::listing::{self, LISTS_PATH, LiveFilters, PREFS_PATH, SELECT_TYPES, Schools, TRACKER_PATH};
use crate::engine::programs::Programs;
#[cfg(feature = "ssr")]
use crate::query::Cache;
use crate::query::use_query;
use crate::ui::controls::{Choice, MedSearch};
use crate::ui::feed::{Feed, use_feed, use_live};
use crate::ui::filters::{
    Group, MedSelect, MineSelect, MineSignedOutNote, OneSchool, PrefsNote, ProgramMultiSelect, StateMultiSelect,
    use_filters, use_typed,
};
use crate::ui::labels;
use crate::ui::rows::{LiveRow, LiveRowsSkeleton, SkeletonSwap};
use crate::ui::{MedEmpty, PageHead};

pub const READY: bool = true;

const SCHOOLS: &str = "/api/medschools/schools";

/// A school's degree by the registry, for the server, which names what it asks before it has the school list.
#[cfg(feature = "ssr")]
fn registry_degree(slug: &str) -> Option<&'static str> {
    #[derive(serde::Deserialize)]
    struct Registry {
        schools: Vec<Entry>,
    }
    #[derive(serde::Deserialize)]
    struct Entry {
        slug: String,
        degree: String,
    }
    static SCHOOLS: std::sync::LazyLock<Vec<Entry>> = std::sync::LazyLock::new(|| {
        serde_json::from_str::<Registry>(include_str!("../../../../../data/medschools/schools.json"))
            .map(|r| r.schools)
            .unwrap_or_default()
    });
    SCHOOLS.iter().find(|s| s.slug == slug).map(|s| s.degree.as_str())
}

#[cfg(not(feature = "ssr"))]
fn registry_degree(_: &str) -> Option<&'static str> {
    None
}

/// The first page as the address alone says it (no preferences, no device).
fn feed_of(address: &Address) -> String {
    let search = listing::parse_search(|name| address.query(name));
    listing::live_path(
        &LiveFilters {
            kind: search.kind,
            school: search.school.as_deref(),
            q: search.q.as_deref(),
            states: search.states.as_deref().unwrap_or_default(),
            programs: search.programs.unwrap_or(Programs::ALL),
            schools: None,
        },
        search.school.as_deref().and_then(registry_degree),
    )
}

pub fn asks(address: &Address) -> Vec<String> {
    vec![SCHOOLS.to_owned(), feed_of(address)]
}

pub fn member_asks(address: &Address) -> Vec<String> {
    let mut asks = vec![PREFS_PATH.to_owned(), LISTS_PATH.to_owned()];
    if address.query("mine").is_some() {
        asks.push(TRACKER_PATH.to_owned());
    }
    asks
}

#[cfg(feature = "ssr")]
pub fn head(_: &Address, _: &Cache) -> Option<site_ui::pages::Head> {
    Some(site_ui::pages::Head {
        title: "Live reported events | RMH Med Schools".into(),
        description: "The latest interview invites, secondaries and decisions reported across US medical schools, \
                      as they arrive, with no names. Reported events, not applicants."
            .into(),
        path: "/med/live".into(),
        ..Default::default()
    })
}

#[component]
pub fn LivePage() -> impl IntoView {
    let filters = use_filters();
    let med = filters.med;
    let t = use_t("medschools");
    let (text, typed) = use_typed(med, filters.search.with_untracked(|s| s.q.clone()));
    let schools = use_query::<Schools>(|| Some(SCHOOLS.to_owned()));
    // The live signal asks for the list again (the degree of a school, the names).
    use_live(Signal::stored(true), false, move || schools.refetch());
    let mine = filters.mine;
    let programs = Memo::new(move |_| filters.view.get().0);
    let states = Signal::derive(move || filters.states.get().0);
    let school = Signal::derive(move || filters.search.with(|s| s.school.clone()));
    // "My schools" with no school in it asks for nothing: the page shows its empty state.
    let none =
        Memo::new(move |_| mine.choice.get().filter(|_| mine.slugs.with(|s| s.as_ref().is_some_and(|s| s.is_empty()))));
    let path = Memo::new(move |_| {
        if none.get().is_some() {
            return None;
        }
        let search = filters.search.get();
        let states = states.get();
        // "My schools" reaches the feed as the public `schools=` list: never a member.
        let slugs = mine.slugs.get().and_then(|s| listing::schools_param(&s));
        let degree = search.school.as_ref().and_then(|slug| {
            schools.data.get().and_then(|d| d.schools.iter().find(|s| s.slug == *slug).map(|s| s.degree.clone()))
        });
        Some(listing::live_path(
            &LiveFilters {
                kind: search.kind,
                school: search.school.as_deref(),
                q: search.q.as_deref(),
                states: &states,
                programs: programs.get(),
                schools: slugs.as_deref(),
            },
            degree.as_deref(),
        ))
    });
    let feed = use_feed(path.into(), Signal::stored(true));

    let options = Signal::derive(move || {
        schools
            .data
            .get()
            .map(|d| d.schools.iter().map(|s| (s.slug.clone(), s.short_name.clone())).collect::<Vec<_>>())
            .unwrap_or_default()
    });
    let known = Signal::derive(move || schools.data.get().map(|d| d.states.clone()).unwrap_or_default());
    let set_school = Callback::new(move |slug: Option<String>| {
        med.set_query(&[("school", slug.as_deref().filter(|s| !s.is_empty()))], false);
    });
    let kind = Signal::derive(move || filters.search.with(|s| s.kind.unwrap_or_default().to_owned()));
    let kinds = Signal::derive(move || {
        let mut options = vec![Choice { value: String::new(), label: t.s("live-type-all", "All events").to_owned() }];
        options.extend(
            SELECT_TYPES.iter().map(|ty| Choice { value: (*ty).to_owned(), label: labels::event(ty).to_owned() }),
        );
        vec![Group { label: String::new(), options }]
    });

    view! {
        <div class="medapp-index medapp-fill">
            <PageHead title=t.s("live-title", "Live reported events") />
            <div class="medapp-filters">
                <div class="medapp-toolbar">
                    <MedSearch
                        class="medapp-toolbar__full"
                        label=t.s("live-search-label", "Search events")
                        placeholder=t.s("live-search-placeholder", "School, city or state")
                        maxlength=listing::Q_MAX as u32
                        value=text
                        on_change=typed
                    />
                    <MedSelect
                        label=t.s("live-type-label", "Event")
                        value=kind
                        groups=kinds
                        on_change=Callback::new(move |v: String| {
                            med.set_query(&[("type", Some(v.as_str()).filter(|v| !v.is_empty()))], false);
                        })
                    />
                    {if mine.signed_in {
                        let one = OneSchool { options, value: school, on_change: set_school };
                        view! {
                            <MineSelect
                                value=mine.choice
                                lists=mine.lists
                                on_change=Callback::new(move |next| filters.set_mine(next))
                                schools=one
                            />
                        }
                            .into_any()
                    } else {
                        let value = Signal::derive(move || school.get().unwrap_or_default());
                        let groups = Signal::derive(move || {
                            let mut all = vec![
                                Choice {
                                    value: String::new(),
                                    label: t.s("live-school-all", "All schools").to_owned(),
                                },
                            ];
                            all.extend(
                                options.get().into_iter().map(|(value, label)| Choice { value, label }),
                            );
                            vec![Group { label: String::new(), options: all }]
                        });
                        view! {
                            <MedSelect
                                label=t.s("live-school-label", "School")
                                value=value
                                groups=groups
                                on_change=Callback::new(move |v: String| set_school.run(Some(v)))
                            />
                        }
                            .into_any()
                    }}
                    <StateMultiSelect
                        states=known
                        value=states
                        on_change=Callback::new(move |next| filters.set_states(next))
                    />
                    <ProgramMultiSelect
                        value=programs
                        on_change=Callback::new(move |next| filters.set_programs(next))
                    />
                </div>
                {(!mine.signed_in).then(|| view! { <MineSignedOutNote search=filters.search /> })}
                <PrefsNote filters=filters />
            </div>
            // One feed across filter changes: the old rows stay, dimmed, until the new filter's first page is here.
            <div class="medapp-fill">
                {move || match none.get() {
                    Some(choice) => view! { <MedEmpty title=super::index::mine_empty(&choice) /> }.into_any(),
                    None => view! { <LiveList feed=feed /> }.into_any(),
                }}
            </div>
        </div>
    }
}

#[component]
fn LiveList(feed: Feed) -> impl IntoView {
    let t = use_t("medschools");
    let failed = Memo::new(move |_| feed.failed.get());
    let empty = Memo::new(move |_| feed.rows.with(Vec::is_empty));
    let more = Memo::new(move |_| feed.cursor.with(Option::is_some));
    let content = move || {
        view! {
            {move || {
                if empty.get() {
                    return view! { <MedEmpty title=t.s("live-empty", "Nothing reported yet.") /> }.into_any();
                }
                view! {
                    <div class="medapp-panel">
                        <ul class="medapp-rows">
                            <For
                                each=move || feed.rows.get()
                                key=|r| (r.id.clone(), r.wave)
                                children=move |r| {
                                    let arrived = feed.arrived(&r.id);
                                    view! { <LiveRow event=r arrived=arrived /> }
                                }
                            />
                        </ul>
                    </div>
                    {move || {
                        more
                            .get()
                            .then(|| {
                                view! {
                                    <div class="medapp-stack mt-4 items-start">
                                        <button
                                            type="button"
                                            data-slot="med-button"
                                            data-variant="secondary"
                                            class="medapp-btn"
                                            aria-busy=move || feed.loading_older.get().then_some("true")
                                            disabled=move || feed.loading_older.get()
                                            on:click=move |_| feed.older.run(())
                                        >
                                            {t.s("live-older", "Show older")}
                                        </button>
                                        {move || {
                                            feed
                                                .older_failed
                                                .get()
                                                .then(|| {
                                                    view! {
                                                        <p class="medapp-note">
                                                            {t.s("live-older-failed", "Could not load older events.")}
                                                        </p>
                                                    }
                                                })
                                        }}
                                    </div>
                                }
                            })
                    }}
                }
                    .into_any()
            }}
        }
    };
    move || {
        if failed.get() {
            view! {
                <MedEmpty
                    title=t.s("live-load-failed", "Could not load the live feed.")
                    on_retry=feed.retry
                />
            }
            .into_any()
        } else {
            view! {
                <SkeletonSwap ready=feed.ready stale=feed.stale skeleton=|| view! { <LiveRowsSkeleton /> }>
                    {content()}
                </SkeletonSwap>
            }
            .into_any()
        }
    }
}
