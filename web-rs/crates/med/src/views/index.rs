//! `/med`: the school index (`IndexPage.tsx`, `app/routes/med/index.tsx`).

use leptos::prelude::*;
use site_ui::address::Address;
use site_ui::i18n::use_t;

use crate::engine::listing::{self, LISTS_PATH, PREFS_PATH, SchoolItem, Schools, TRACKER_PATH};
use crate::engine::programs::Programs;
#[cfg(feature = "ssr")]
use crate::query::Cache;
use crate::query::use_query;
use crate::shell::use_source;
use crate::ui::MedEmpty;
use crate::ui::SchoolCrest;
use crate::ui::controls::MedSearch;
use crate::ui::feed::use_live;
use crate::ui::filters::{
    MineSelect, MineSignedOutNote, PrefsNote, ProgramMultiSelect, StateMultiSelect, use_filters, use_typed,
};
use crate::ui::labels;
use crate::ui::rows::{SchoolRowsSkeleton, SkeletonSwap};
use crate::ui::save::{SaveToList, provide_lists};
use crate::ui::status::{Status, StatusIcon};
use crate::ui::when::{LatestStatus, number};

pub const READY: bool = true;

/// What the address alone asks (no preferences, no device).
fn schools_of(address: &Address) -> String {
    let search = listing::parse_search(|name| address.query(name));
    listing::schools_path(
        search.q.as_deref(),
        search.states.as_deref().unwrap_or_default(),
        search.programs.unwrap_or(Programs::ALL),
        search.admit,
    )
}

pub fn asks(address: &Address) -> Vec<String> {
    vec![schools_of(address)]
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
        title: "Med school admissions by day | RMH Med Schools".into(),
        description: "Invites and decisions reported by day at US MD and DO schools, with class MCAT and GPA, \
                      secondaries and interview questions. Reported events, not applicants."
            .into(),
        path: "/med".into(),
        ..Default::default()
    })
}

#[component]
pub fn IndexPage() -> impl IntoView {
    let filters = use_filters();
    let med = filters.med;
    let t = use_t("medschools");
    let source = use_source();
    let (text, typed) = use_typed(med, filters.search.with_untracked(|s| s.q.clone()));
    let programs = Memo::new(move |_| filters.view.get().0);
    let states = Signal::derive(move || filters.states.get().0);
    let path = Memo::new(move |_| {
        listing::schools_path(
            filters.search.with(|s| s.q.clone()).as_deref(),
            &states.get(),
            programs.get(),
            source.admit(),
        )
    });
    let schools = use_query::<Schools>(move || Some(path.get()));
    // The live signal asks for the list again, for each row's newest status.
    use_live(Signal::stored(true), false, move || schools.refetch());
    provide_lists();

    // The path the rows answer: a refetch of the same one does not dim them.
    let shown = RwSignal::new(schools.data.with_untracked(Option::is_some).then(|| path.get_untracked()));
    Effect::new(move || {
        if schools.data.with(Option::is_some) {
            shown.set(Some(path.get_untracked()));
        }
    });
    let stale = Signal::derive(move || schools.stale.get() && shown.get() != Some(path.get()));
    let failed = Memo::new(move |_| schools.error.with(Option::is_some) && !schools.stale.get());

    // "My schools" is a filter here, over what the public endpoint already answered.
    let mine = filters.mine;
    let rows = Memo::new(move |_| {
        let data = schools.data.get()?;
        let slugs = mine.slugs.get();
        Some(
            data.schools
                .iter()
                .filter(|s| slugs.as_ref().is_none_or(|slugs| slugs.contains(&s.slug)))
                .cloned()
                .collect::<Vec<_>>(),
        )
    });
    let empty = Memo::new(move |_| rows.with(|r| r.as_ref().is_some_and(Vec::is_empty)));
    let ready = Signal::derive(move || rows.with(Option::is_some));
    let known = Signal::derive(move || schools.data.get().map(|d| d.states.clone()).unwrap_or_default());

    let list = move || {
        view! {
            <SkeletonSwap ready=ready stale=stale skeleton=|| view! { <SchoolRowsSkeleton /> }>
                {move || {
                    if empty.get() {
                        let title = move || match mine.choice.get() {
                            Some(choice) if mine.slugs.with(|s| s.as_ref().is_some_and(|s| s.is_empty())) => {
                                mine_empty(&choice)
                            }
                            _ => t.s("index-empty", "No schools match."),
                        };
                        view! { <MedEmpty title=title() /> }.into_any()
                    } else {
                        view! {
                            <ul class="medapp-panel medapp-rows">
                                <For
                                    each=move || rows.get().unwrap_or_default()
                                    key=|s| format!("{}|{:?}|{:?}|{:?}", s.slug, s.latest, s.reported, s.accounted)
                                    children=move |school| view! { <SchoolRow school=school programs=programs /> }
                                />
                            </ul>
                        }
                            .into_any()
                    }
                }}
            </SkeletonSwap>
        }
    };

    view! {
        <div class="medapp-index medapp-fill">
            <div class="medapp-filters">
                <div class="medapp-toolbar">
                    <MedSearch
                        class="medapp-toolbar__grow"
                        label=t.s("index-search-label", "Search schools")
                        placeholder=t.s("index-search-placeholder", "Search schools")
                        maxlength=listing::Q_MAX as u32
                        value=text
                        on_change=typed
                    />
                    <StateMultiSelect
                        states=known
                        value=states
                        on_change=Callback::new(move |next| filters.set_states(next))
                    />
                    <ProgramMultiSelect
                        value=programs
                        on_change=Callback::new(move |next| filters.set_programs(next))
                    />
                    {mine
                        .signed_in
                        .then(|| {
                            view! {
                                <MineSelect
                                    value=mine.choice
                                    lists=mine.lists
                                    on_change=Callback::new(move |next| filters.set_mine(next))
                                />
                            }
                        })}
                </div>
                {(!mine.signed_in).then(|| view! { <MineSignedOutNote search=filters.search /> })}
                <PrefsNote filters=filters />
            </div>
            <div class="medapp-fill">
                {move || {
                    if failed.get() {
                        view! {
                            <MedEmpty
                                title=t.s("index-load-failed", "Could not load the schools.")
                                on_retry=Callback::new(move |()| schools.refetch())
                            />
                        }
                            .into_any()
                    } else {
                        untrack(list).into_any()
                    }
                }}
            </div>
        </div>
    }
}

pub(super) fn mine_empty(choice: &listing::Mine) -> &'static str {
    let t = use_t("medschools");
    match choice {
        listing::Mine::Cycle => t.s("index-mine-empty-cycle", "Your tracker has no schools in this cycle yet."),
        listing::Mine::Lists => t.s("index-mine-empty-lists", "Your lists have no schools yet."),
        listing::Mine::List(_) => t.s("index-mine-empty-list", "This list has no schools yet."),
    }
}

#[component]
fn SchoolRow(school: SchoolItem, programs: Memo<Programs>) -> impl IntoView {
    let t = use_t("medschools");
    let med = crate::app::use_med();
    let status = school.latest.as_ref().and_then(|l| Status::of(&l.event_type));
    let meta = t
        .s("index-school-meta", "{{degree}} · {{city}}, {{state}}")
        .replace("{{degree}}", &school.degree)
        .replace("{{city}}", &school.city)
        .replace("{{state}}", &school.state);
    // Admit's own total is the denominator, so this reads only when the figures are Admit's.
    let reported = school.reported.as_ref().map(|r| match &school.accounted {
        Some(a) if r.source == "ADMIT" => t
            .s("index-accounted", "{{n}} of {{of}} interviews accounted for, {{source}}")
            .replace("{{n}}", &number(a.counted))
            .replace("{{of}}", &number(a.of))
            .replace("{{source}}", labels::source("ADMIT")),
        _ => t
            .count(
                "index-reported",
                "{{n}} reported invite, {{source}}",
                "{{n}} reported invites, {{source}}",
                r.count as usize,
            )
            .replace("{{n}}", &number(r.count))
            .replace("{{source}}", labels::source(&r.source)),
    });
    // A link that named the source hands it on to the school page.
    let slug = school.slug.clone();
    let href = move || {
        let admit = med.param("source").is_some_and(|s| s.eq_ignore_ascii_case("admit"));
        format!("/med/{slug}{}", if admit { "?source=ADMIT" } else { "" })
    };
    let degree = school.degree.clone();
    let program = Signal::derive(move || programs.get().school_program(&degree));
    view! {
        <li class="medapp-row medapp-schoolrow">
            // On a phone the decision is a badge on the crest; from 600px the disc at the row's end.
            <span class="medapp-crestbadge">
                <SchoolCrest slug=school.slug.clone() name=school.name.clone() size=40 />
                {status
                    .map(|status| {
                        view! {
                            <StatusIcon
                                status=status
                                size="xs"
                                class="medapp-crestbadge__badge medapp-schoolrow__badge"
                            />
                        }
                    })}
            </span>
            <div class="medapp-row__body">
                <p class="medapp-row__name">
                    <a href=href>{school.name.clone()}</a>
                </p>
                <p class="medapp-row__meta">{meta}</p>
                {reported.map(|words| view! { <p class="medapp-row__meta medapp-row__reported">{words}</p> })}
            </div>
            {school.latest.map(|latest| view! { <LatestStatus latest=latest /> })}
            <SaveToList slug=school.slug name=school.name program=program />
        </li>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_server_asks_what_the_address_alone_says() {
        let at = |query| Address::matched("/med", "/med", Some(query)).unwrap();
        assert_eq!(schools_of(&at("")), "/api/medschools/schools");
        assert_eq!(
            schools_of(&at("state=ny,ca&programs=md&source=ADMIT&q=penn")),
            "/api/medschools/schools?q=penn&state=CA%2CNY&programs=md&source=admit"
        );
    }
}
