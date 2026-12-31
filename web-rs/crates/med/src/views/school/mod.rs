//! The school page, `/med/$slug` (`ui/SchoolPage.tsx`): the head, the school's tiles, the section links, and the tab
//! the address names. Activity, History and Forecast are here; the other three are modules of their own.

pub mod facts;
pub mod interviews;
pub mod secondaries;

mod activity;
mod chart;
mod charts;
mod controls;
mod data;
mod forecast;
mod geometry;
#[cfg(feature = "ssr")]
mod head;
mod history;

use std::sync::Arc;

use leptos::prelude::*;
use serde::Deserialize;
use site_ui::address::{Address, href};
use site_ui::i18n::use_t;
use site_ui::icons::{Icon, icon};

use crate::app::{Med, use_med};
use crate::engine::listing;
use crate::engine::programs::Programs;
#[cfg(feature = "ssr")]
use crate::query::Cache;
use crate::query::use_query;
use crate::shell::{Source, use_source};
use crate::ui::save::SaveToList;
use crate::ui::{MedEmpty, PageHead, SchoolCrest};
use crate::views::ask::AskPanel;
use controls::CHARTED;
use data::Detail;

pub const READY: bool = true;

const PREFS: &str = "/api/medschools/me/prefs";
const TABS: [&str; 6] = ["activity", "history", "forecast", "interviews", "secondaries", "facts"];

fn tab_ready(tab: &str) -> bool {
    match tab {
        "interviews" => interviews::READY,
        "secondaries" => secondaries::READY,
        "facts" => facts::READY,
        _ => true,
    }
}

/// What the address says (`parseSchoolSearch`). An absent `program` or `show` leaves it to the member's preferences.
#[derive(Clone, PartialEq, Debug)]
struct Search {
    tab: &'static str,
    program: Option<&'static str>,
    show: Vec<String>,
    daily: Vec<String>,
    kind: &'static str,
    source: Option<String>,
    cycle: Option<i64>,
}

/// A comma list of charted categories, any case, in their order.
fn type_list(raw: Option<&str>) -> Vec<String> {
    let wanted: Vec<String> = raw.unwrap_or_default().split(',').map(|w| w.trim().to_ascii_uppercase()).collect();
    CHARTED.iter().filter(|c| wanted.iter().any(|w| w == *c)).map(|c| (*c).to_owned()).collect()
}

fn search_of(address: &Address) -> Search {
    let upper = |name: &str| address.query(name).map(str::to_ascii_uppercase);
    Search {
        tab: address.query("tab").and_then(|t| TABS.iter().find(|x| **x == t)).copied().unwrap_or("activity"),
        program: upper("program").and_then(|p| ["ALL", "REG", "PHD"].into_iter().find(|x| *x == p)),
        show: type_list(address.query("show")),
        daily: type_list(address.query("daily")),
        kind: upper("type").and_then(|k| CHARTED.into_iter().find(|x| *x == k)).unwrap_or("INTERVIEW"),
        source: upper("source").filter(|s| ["CYCLETRACK", "ADMIT", "SDN", "MDAPPLICANTS", "RMH"].contains(&s.as_str())),
        cycle: address
            .query("cycle")
            .filter(|c| c.len() == 4)
            .and_then(|c| c.parse().ok())
            .filter(|c| (2000..=2100).contains(c)),
    }
}

pub fn asks(address: &Address) -> Vec<String> {
    let slug = address.param("slug");
    let search = search_of(address);
    // The school first: its 404 is the page's.
    let mut out = vec![data::detail_path(slug), data::facts_path(slug)];
    let program = search.program.unwrap_or("ALL");
    let source = address.query("source").is_some_and(|s| s.eq_ignore_ascii_case("admit")).then_some("admit");
    match search.tab {
        "activity" => out.push(data::activity_path(slug, program, search.cycle, source)),
        "history" => out
            .extend([data::history_path(slug, program, search.kind), data::arrivals_path(slug, program, search.kind)]),
        "forecast" => {
            let program = if program == "PHD" { "PHD" } else { "REG" };
            out.push(data::forecast_path(slug, program, search.kind, source));
        }
        "interviews" => out.extend(interviews::asks(slug, address)),
        "secondaries" => out.extend(secondaries::asks(slug, address)),
        _ => out.extend(facts::asks(slug, address)),
    }
    let mut seen = std::collections::HashSet::new();
    out.retain(|path| seen.insert(path.clone()));
    out
}

pub fn member_asks(_: &Address) -> Vec<String> {
    vec![PREFS.to_owned()]
}

#[cfg(feature = "ssr")]
pub fn head(address: &Address, cache: &Cache) -> Option<site_ui::pages::Head> {
    if !tab_ready(search_of(address).tab) {
        return None;
    }
    Some(head::of(address.param("slug"), cache))
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct Prefs {
    programs: Vec<String>,
    program_filter: Option<String>,
    degree: Option<String>,
    chart_categories: Vec<String>,
}

impl Prefs {
    fn programs(&self) -> Programs {
        listing::pref_programs(Some(&listing::Prefs {
            programs: self.programs.clone(),
            program_filter: self.program_filter.clone(),
            degree: self.degree.clone(),
        }))
    }

    fn show(&self) -> Vec<String> {
        CHARTED.iter().filter(|c| self.chart_categories.iter().any(|k| k == *c)).map(|c| (*c).to_owned()).collect()
    }
}

/// What the tabs read and change. All of it is `Copy`.
#[derive(Clone, Copy)]
struct State {
    med: Med,
    slug: StoredValue<String>,
    degree: StoredValue<String>,
    source: Source,
    search: Memo<Search>,
    /// The address's program, else the member's preference through the school's own degree.
    program: Memo<&'static str>,
    /// The categories the lines chart draws.
    show: Memo<Vec<String>>,
    prefs: Signal<Option<Arc<Prefs>>>,
}

impl State {
    fn set(self, name: &str, value: Option<&str>) {
        self.med.set_query(&[(name, value)], false);
    }

    /// Written unless it is the default and no preference would override it (`writeSearch`).
    fn set_program(self, next: &'static str) {
        let preferred = self.prefs.get_untracked().is_some_and(|p| !p.programs().is_all());
        self.set("program", (next != "ALL" || preferred).then_some(next));
    }

    fn set_show(self, next: Vec<String>) {
        let preferred = self.prefs.get_untracked().is_some_and(|p| !p.show().is_empty());
        let value = list_param(&next);
        self.set("show", (next.len() < CHARTED.len() || preferred).then_some(value.as_str()));
    }

    fn set_daily(self, next: Vec<String>) {
        let value = list_param(&next);
        self.set("daily", (next.len() < CHARTED.len()).then_some(value.as_str()));
    }

    fn set_kind(self, next: &str) {
        self.set("type", (next != "INTERVIEW").then_some(next));
    }

    fn set_source(self, next: &str) {
        self.set("source", Some(next));
    }

    fn program_control(self) -> AnyView {
        self.degree.with_value(|degree| {
            controls::program_toggles(degree, self.program.get(), Callback::new(move |next| self.set_program(next)))
        })
    }
}

/// `show=interview,acceptance`.
fn list_param(types: &[String]) -> String {
    CHARTED
        .iter()
        .filter(|c| types.iter().any(|t| t == *c))
        .map(|c| c.to_ascii_lowercase())
        .collect::<Vec<_>>()
        .join(",")
}

#[component]
pub fn SchoolPage() -> impl IntoView {
    let med = use_med();
    let t = use_t("medschools");
    let slug = med.address.with_untracked(|a| a.param("slug").to_owned());
    let detail = {
        let path = data::detail_path(&slug);
        use_query::<Detail>(move || Some(path.clone()))
    };
    let signed_in = med.signed_in();
    let prefs = use_query::<Prefs>(move || signed_in.then(|| PREFS.to_owned()));
    let prefs: Signal<Option<Arc<Prefs>>> = prefs.data.into();
    let source = use_source();
    let search = Memo::new(move |_| med.address.with(search_of));
    move || {
        let Some(found) = detail.data.get() else {
            let failed = detail.error.get();
            // On the server a school without an answer is one that is not there.
            if failed.as_ref().is_some_and(|f| f.status == 404) || cfg!(not(feature = "hydrate")) {
                return not_found();
            }
            let title = t.s("school-title-fallback", "Med school");
            let body = if failed.is_some() {
                view! {
                    <MedEmpty
                        title=t.s("school-load-failed", "Could not load this school.")
                        on_retry=Callback::new(move |()| detail.refetch())
                    />
                }
                .into_any()
            } else {
                controls::loading(t.s("school-loading", "Loading this school…"), controls::chart_skeleton())
            };
            return view! {
                <PageHead title=title />
                {body}
            }
            .into_any();
        };
        school(
            (*found).clone(),
            State {
                med,
                slug: StoredValue::new(slug.clone()),
                degree: StoredValue::new(found.school.degree.clone()),
                source,
                search,
                program: {
                    let degree = found.school.degree.clone();
                    Memo::new(move |_| {
                        search
                            .with(|s| s.program)
                            .unwrap_or_else(|| prefs.get().map_or("ALL", |p| p.programs().school_program(&degree)))
                    })
                },
                show: Memo::new(move |_| {
                    let named = search.with(|s| s.show.clone());
                    if !named.is_empty() {
                        return named;
                    }
                    let preferred = prefs.get().map(|p| p.show()).unwrap_or_default();
                    if preferred.is_empty() { CHARTED.map(str::to_owned).to_vec() } else { preferred }
                }),
                prefs,
            },
        )
    }
}

fn school(detail: Detail, state: State) -> AnyView {
    let t = use_t("medschools");
    let school = detail.school.clone();
    let slug = state.slug.get_value();
    let place = t
        .s("school-place", "{{degree}} · {{city}}, {{state}}")
        .replace("{{degree}}", &school.degree)
        .replace("{{city}}", &school.city)
        .replace("{{state}}", &school.state);
    let from_prefs = Memo::new(move |_| {
        let (program, show) = state.search.with(|s| (s.program, s.show.is_empty()));
        (program.is_none() && state.program.get() != "ALL")
            || (show && state.prefs.get().is_some_and(|p| !p.show().is_empty()))
    });
    let tab = Memo::new(move |_| state.search.with(|s| s.tab));
    let ask = state.med.signed_in().then(|| {
        view! {
            <div class="medapp-panel medapp-panel--padded">
                <AskPanel slug=slug.clone() school_name=school.name.clone() section=true />
            </div>
        }
    });
    let title = school.name.clone();
    view! {
        <PageHead
            title=title
            sub=view! { {place} }.into_any()
            crest=view! { <SchoolCrest slug=slug.clone() name=school.name.clone() size=76 /> }.into_any()
            actions=view! { <SaveToList slug=slug.clone() name=school.name.clone() program=state.program /> }.into_any()
        />
        <div class="medapp-school-body">
            <div class="medapp-tab">
                {move || {
                    from_prefs
                        .get()
                        .then(|| {
                            view! {
                                <p class="medapp-note">
                                    {t.s("prefs-from-note", "Filters from your preferences.")} " "
                                    <a href="/med/lists#preferences" class="medapp-link">
                                        {t.s("prefs-from-link", "Change preferences")}
                                    </a>
                                </p>
                            }
                        })
                }}
                <facts::SchoolFacts slug=slug.clone() />
            </div>
            <Pills state=state />
            // At least a screen tall: a shorter section never pulls the page up under the reader.
            <div class="medapp-tabbody">
                <div class="medapp-tab">{move || section(tab.get(), state, detail.clone())}</div>
            </div>
            {ask}
        </div>
    }
    .into_any()
}

/// Untracked, so that only the tab itself remounts it.
fn section(tab: &'static str, state: State, detail: Detail) -> AnyView {
    untrack(move || {
        let slug = state.slug.get_value();
        match tab {
            "history" => history::view(state, detail),
            "forecast" => forecast::view(state, detail),
            "secondaries" => view! { <secondaries::SecondariesTab slug=slug /> }.into_any(),
            "facts" => view! { <facts::FactsTab slug=slug /> }.into_any(),
            _ => {
                let body = if tab == "interviews" {
                    view! { <interviews::InterviewsTab slug=slug /> }.into_any()
                } else {
                    activity::view(state, detail)
                };
                view! {
                    <div class="medapp-controls">{move || state.program_control()}</div>
                    {body}
                }
                .into_any()
            }
        }
    })
}

fn tab_label(tab: &str) -> &'static str {
    let t = use_t("medschools");
    match tab {
        "activity" => t.s("school-tab-activity", "Activity"),
        "history" => t.s("school-tab-history", "History"),
        "forecast" => t.s("school-tab-forecast", "Forecast"),
        "interviews" => t.s("school-tab-interviews", "Interviews"),
        "secondaries" => t.s("school-tab-secondaries", "Secondaries"),
        _ => t.s("school-tab-facts", "Facts"),
    }
}

/// Links to this page with another `tab`, so a nav with `aria-current`, not a tablist.
#[component]
fn Pills(state: State) -> impl IntoView {
    let nav = NodeRef::<leptos::html::Nav>::new();
    // On a phone the links are one line that scrolls: bring the current one into view, moving only that line.
    Effect::new(move || {
        let Some(nav) = nav.get() else { return };
        #[cfg(feature = "hydrate")]
        {
            use wasm_bindgen::JsCast;
            let pill = nav.query_selector("[aria-current=\"page\"]").ok().flatten();
            let Some(pill) = pill.and_then(|p| p.dyn_into::<web_sys::HtmlElement>().ok()) else { return };
            let (width, scrolled) = (nav.client_width(), nav.scroll_left());
            let end = pill.offset_left() + pill.offset_width();
            if nav.scroll_width() > width && (pill.offset_left() < scrolled || end > scrolled + width) {
                nav.set_scroll_left((end - width + 8).max(0));
            }
        }
        #[cfg(not(feature = "hydrate"))]
        let _ = nav;
    });
    let links = TABS
        .iter()
        .map(|id| {
            let to = move || {
                state.med.address.with(|a| {
                    let mut pairs: Vec<(&str, Option<&str>)> = a
                        .pairs()
                        .iter()
                        .filter(|(n, _)| n != "tab")
                        .map(|(n, v)| (n.as_str(), Some(v.as_str())))
                        .collect();
                    pairs.push(("tab", (*id != "activity").then_some(*id)));
                    href(&a.path, &pairs)
                })
            };
            view! {
                <a
                    href=to
                    class="medapp-pill"
                    aria-current=move || (state.search.with(|s| s.tab) == *id).then_some("page")
                    on:click=move |e| {
                        // A tab React draws is another page; a click with a modifier is the browser's.
                        if tab_ready(id) && !(e.ctrl_key() || e.meta_key() || e.shift_key()) {
                            e.prevent_default();
                            state.set("tab", (*id != "activity").then_some(*id));
                        }
                    }
                >
                    {tab_label(id)}
                </a>
            }
        })
        .collect_view();
    view! {
        <nav node_ref=nav class="medapp-pills" aria-label=use_t("medschools").s("school-tabs-label", "School sections")>
            {links}
        </nav>
    }
}

/// The site's 404 inside the med frame (`components/errors/NotFound.tsx`).
fn not_found() -> AnyView {
    use site_ui::ui::button::{DEFAULT, PRIMARY};
    let t = use_t("common");
    // Both radii, as React has them: the sheet's order makes it `rounded-site` that shows.
    let pill = |button: &str| format!("{button} rounded-(--site-radius-pill)");
    view! {
        <div class="error-page flex min-h-dvh w-full flex-col items-center justify-center bg-site-bg px-6 py-16 text-center">
            <div class="flex w-full max-w-2xl flex-col items-center gap-8 py-8 sm:py-12">
                <div class="space-y-3">
                    <p
                        aria-hidden="true"
                        class="text-8xl font-semibold leading-none tracking-[-0.06em] text-site-text sm:text-9xl"
                    >
                        "404"
                    </p>
                    <h1 class="text-2xl font-bold tracking-tight text-site-text sm:text-3xl">
                        {t.s("notFound.title", "Page not found")}
                    </h1>
                    <p class="mx-auto max-w-md text-sm leading-relaxed text-site-text-muted sm:text-base">
                        {t
                            .s(
                                "notFound.body",
                                "The page you’re looking for doesn’t exist, moved, or never did. Let’s get you back on track.",
                            )}
                    </p>
                </div>
                <div class="flex w-full max-w-xs flex-col gap-3 sm:max-w-xl sm:flex-row sm:justify-center">
                    <a href="/" data-slot="button" class=pill(PRIMARY)>
                        {icon(Icon::House, "")}
                        {t.s("notFound.home", "Go home")}
                    </a>
                    <a href="/explore?q=&tab=top" data-slot="button" class=pill(DEFAULT)>
                        {icon(Icon::Compass, "")}
                        {t.s("notFound.explore-search", "Explore & search")}
                    </a>
                </div>
            </div>
        </div>
    }
    .into_any()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asks_what_the_tab_asks() {
        let at = |query| asks(&Address::matched("/med/:slug", "/med/x", Some(query)).unwrap());
        assert_eq!(at("")[2], "/api/medschools/schools/x/activity?program=ALL");
        assert_eq!(
            at("program=phd&source=ADMIT&cycle=2026")[2],
            "/api/medschools/schools/x/activity?program=PHD&cycle=2026&source=admit"
        );
        assert_eq!(
            at("tab=forecast&type=acceptance")[2],
            "/api/medschools/schools/x/forecast?program=REG&type=ACCEPTANCE"
        );
        assert_eq!(at("tab=history&source=SDN")[2], "/api/medschools/schools/x/history?program=ALL&type=INTERVIEW");
    }
}
