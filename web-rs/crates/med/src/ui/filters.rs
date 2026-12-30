//! The filters of the index, the live page and the rail (`useSavedFilters`, `useMineFilter`, `useEffectiveView`,
//! `useSchoolListFilters`, `MineSelect`, `PrefsNote`, `ProgramMultiSelect`). The address wins, then what this device
//! saved, then the member's preference.
//!
//! The server draws a member's preferred view only when the preferences leave the public request as the address alone
//! asks it. When they narrow it, the page's request is one the server did not make, so it draws the skeleton and the
//! browser asks: rows that are not the member's are never shown first.

use std::collections::BTreeSet;
use std::sync::Arc;

use leptos::prelude::*;
use serde::de::DeserializeOwned;
use site_ui::i18n::use_t;
use site_ui::icons::{Icon, icon};

use super::controls::{Choice, MedMultiSelect};
use super::labels;
use crate::app::{Med, use_med};
use crate::engine::listing::{
    self, From, LISTS_PATH, Lists, MAX_STATES, Mine, PREFS_PATH, Prefs, SAVED_KEY, Saved, Search, TRACKER_PATH, Tracker,
};
use crate::engine::programs::{PROGRAM_KEYS, Programs};
use crate::engine::state_names;
use crate::query::{Query, use_query};
use crate::web;

thread_local! {
    /// What this device remembers; empty on the server and until the page is on.
    static SAVED: ArcRwSignal<Saved> = ArcRwSignal::new(Saved::default());
    static LOADED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// Moved when something of the member's was changed, so every private answer is asked again.
    static ME: ArcRwSignal<u32> = ArcRwSignal::new(0);
}

pub fn use_saved() -> ArcRwSignal<Saved> {
    Effect::new(|| {
        if !LOADED.replace(true) {
            SAVED.with(|s| s.set(Saved::parse(web::stored(SAVED_KEY).as_deref())));
            #[cfg(feature = "hydrate")]
            {
                // Another tab's change follows here too.
                let listener = site_ui::browser::dom::on(&leptos::prelude::window(), "storage", |_| {
                    SAVED.with(|s| s.set(Saved::parse(web::stored(SAVED_KEY).as_deref())));
                });
                std::mem::forget(listener);
            }
        }
    });
    SAVED.with(Clone::clone)
}

/// Remembers one change. A scope that is back to its defaults is forgotten.
pub fn save_filters(change: impl FnOnce(&mut Saved)) {
    SAVED.with(|signal| {
        let mut next = signal.get_untracked();
        change(&mut next);
        let text = next.serialize();
        web::store(SAVED_KEY, text.as_deref());
        signal.set(Saved::parse(text.as_deref()));
    });
}

pub fn me_changed() {
    ME.with(|me| me.update(|n| *n += 1));
}

/// A private answer, asked again after any change of the member's ([`me_changed`]).
pub fn use_me<T>(path: impl Fn() -> Option<String> + Send + Sync + 'static) -> Query<T>
where
    T: DeserializeOwned + Send + Sync + 'static,
{
    let query = use_query::<T>(path);
    let me = ME.with(Clone::clone);
    Effect::new(move |before: Option<u32>| {
        let now = me.get();
        if before.is_some_and(|before| before != now) {
            query.refetch();
        }
        now
    });
    query
}

/// The member's preferences, asked while `on`.
pub fn use_prefs(med: Med, on: Signal<bool>) -> Signal<Option<Arc<Prefs>>> {
    let signed = med.signed_in();
    let query = use_me::<Prefs>(move || (signed && on.get()).then(|| PREFS_PATH.to_owned()));
    Signal::derive(move || if signed { query.data.get() } else { None })
}

/// "My schools" of one surface. WHICH schools is private and decided here; the public API only ever gets slugs.
#[derive(Clone, Copy)]
pub struct MineFilter {
    pub signed_in: bool,
    pub choice: Memo<Option<Mine>>,
    /// None is no filter; an empty set filters everything out.
    pub slugs: Memo<Option<BTreeSet<String>>>,
    pub lists: Signal<Option<Arc<Lists>>>,
    pub from_device: Memo<bool>,
}

/// `url` is the address's (or the rail's) choice: `Some(None)` an explicit "All schools", None silent.
pub fn use_mine(
    med: Med,
    url: Signal<Option<Option<Mine>>>,
    saved: Signal<Option<Mine>>,
    on: Signal<bool>,
) -> MineFilter {
    let signed_in = med.signed_in();
    let picked = Memo::new(move |_| listing::pick(url.get(), saved.get().map(Some), None, None));
    let choice = Memo::new(move |_| if signed_in { picked.get().0 } else { None });
    let lists = use_me::<Lists>(move || (signed_in && on.get()).then(|| LISTS_PATH.to_owned()));
    let tracker = use_me::<Tracker>(move || {
        (signed_in && on.get() && choice.get() == Some(Mine::Cycle)).then(|| TRACKER_PATH.to_owned())
    });
    let slugs = Memo::new(move |_| {
        if !(signed_in && on.get()) {
            return None;
        }
        listing::mine_slugs(choice.get().as_ref(), tracker.data.get().as_deref(), lists.data.get().as_deref())
    });
    let shown = Signal::derive(move || if signed_in && on.get() { lists.data.get() } else { None });
    let from_device = Memo::new(move |_| signed_in && picked.get().1 == From::Device && slugs.get().is_some());
    MineFilter { signed_in, choice, slugs, lists: shown, from_device }
}

/// The filters the index and the live page share.
#[derive(Clone, Copy)]
pub struct Filters {
    pub med: Med,
    pub search: Memo<Search>,
    pub view: Memo<(Programs, From)>,
    pub states: Memo<(Vec<String>, From)>,
    pub mine: MineFilter,
    pub prefs: Signal<Option<Arc<Prefs>>>,
}

pub fn search_of(med: Med) -> Memo<Search> {
    Memo::new(move |_| med.address.with(|a| listing::parse_search(|name| a.query(name))))
}

pub fn use_filters() -> Filters {
    let med = use_med();
    let search = search_of(med);
    let saved = use_saved();
    let prefs = use_prefs(med, Signal::stored(true));
    let kept = saved.clone();
    let view = Memo::new(move |_| {
        let device = kept.with(|s| s.page.programs);
        listing::view_programs(search.with(|s| s.programs), device, prefs.get().as_deref())
    });
    let kept = saved.clone();
    let states = Memo::new(move |_| {
        listing::pick(search.with(|s| s.states.clone()), kept.with(|s| s.page.states.clone()), None, Vec::new())
    });
    let url = Signal::derive(move || search.with(|s| s.mine.clone()).map(Some));
    let device = Signal::derive(move || saved.with(|s| s.page.mine.clone()));
    let mine = use_mine(med, url, device, Signal::stored(true));
    Filters { med, search, view, states, mine, prefs }
}

impl Filters {
    pub fn set_programs(self, programs: Programs) {
        save_filters(|s| s.page.programs = Some(programs));
        let written = listing::written_programs(programs, self.prefs.get_untracked().as_deref());
        self.med.set_query(&[("programs", written.as_deref()), ("degree", None), ("program", None)], false);
    }

    pub fn set_states(self, states: Vec<String>) {
        save_filters(|s| s.page.states = Some(states.clone()));
        let joined = (!states.is_empty()).then(|| states.join(","));
        self.med.set_query(&[("state", joined.as_deref())], false);
    }

    pub fn set_mine(self, choice: Option<Mine>) {
        save_filters(|s| s.page.mine = choice.clone());
        let (mine, list) = Mine::query(choice.as_ref());
        self.med.set_query(&[("mine", mine), ("list", list.as_deref())], false);
    }

    pub fn from_device(self) -> bool {
        self.view.get().1 == From::Device || self.states.get().1 == From::Device || self.mine.from_device.get()
    }
}

/// What the address writes `?q=` from: 250 ms after the last keystroke.
pub fn use_typed(med: Med, initial: Option<String>) -> (RwSignal<String>, Callback<String>) {
    let text = RwSignal::new(initial.unwrap_or_default());
    let asked = StoredValue::new(0_u32);
    let typed = Callback::new(move |value: String| {
        text.set(value.clone());
        asked.update_value(|n| *n += 1);
        let this = asked.get_value();
        web::later(250, move || {
            if asked.try_get_value() == Some(this) {
                let value = value.trim();
                med.set_query(&[("q", (!value.is_empty()).then_some(value))], false);
            }
        });
    });
    (text, typed)
}

#[derive(Clone, PartialEq)]
pub struct Group {
    /// The `<optgroup>`'s label; empty for options outside one.
    pub label: String,
    pub options: Vec<Choice>,
}

/// A select drawn as a field (`MedSelect.tsx`), with the platform's list.
#[component]
pub fn MedSelect(
    #[prop(into)] label: String,
    #[prop(into)] value: Signal<String>,
    #[prop(into)] on_change: Callback<String>,
    #[prop(into)] groups: Signal<Vec<Group>>,
    #[prop(default = false)] compact: bool,
) -> impl IntoView {
    let option = move |o: Choice| {
        let on = {
            let v = o.value.clone();
            move || value.get() == v
        };
        view! {
            <option value=o.value selected=untrack(&on) prop:selected=on>
                {o.label}
            </option>
        }
    };
    view! {
        <span class="relative block" data-slot="select-control">
            <select
                class=if compact {
                    "medapp-select medapp-select--compact appearance-none w-full"
                } else {
                    "medapp-select appearance-none w-full"
                }
                aria-label=label
                on:change:target=move |e| on_change.run(e.target().value())
            >
                {move || {
                    groups
                        .get()
                        .into_iter()
                        .map(|group| {
                            let options = group.options.into_iter().map(option).collect_view();
                            if group.label.is_empty() {
                                options.into_any()
                            } else {
                                view! { <optgroup label=group.label>{options}</optgroup> }.into_any()
                            }
                        })
                        .collect_view()
                }}
            </select>
            {icon(Icon::ChevronDown, "pointer-events-none absolute end-3 top-1/2 size-4 -translate-y-1/2")}
        </span>
    }
}

fn choice(value: impl Into<String>, label: impl Into<String>) -> Choice {
    Choice { value: value.into(), label: label.into() }
}

/// The live page's one "Schools" control also offers each school; choosing one clears "My schools".
#[derive(Clone, Copy)]
pub struct OneSchool {
    /// Slug and short name.
    pub options: Signal<Vec<(String, String)>>,
    pub value: Signal<Option<String>>,
    pub on_change: Callback<Option<String>>,
}

/// All schools, My cycle, All my lists, or one list. Signed in only. A list that is gone reads as "All schools".
#[component]
pub fn MineSelect(
    value: Memo<Option<Mine>>,
    lists: Signal<Option<Arc<Lists>>>,
    #[prop(into)] on_change: Callback<Option<Mine>>,
    #[prop(default = false)] compact: bool,
    #[prop(optional)] schools: Option<OneSchool>,
) -> impl IntoView {
    let t = use_t("medschools");
    let shown = Signal::derive(move || {
        if let Some(school) = schools.and_then(|s| s.value.get()) {
            return format!("school:{school}");
        }
        let value = value.get();
        if let (Some(Mine::List(id)), Some(lists)) = (&value, lists.get())
            && !lists.lists.iter().any(|l| l.id == *id)
        {
            return String::new();
        }
        Mine::encode(value.as_ref())
    });
    let groups = Signal::derive(move || {
        let mut own = vec![
            choice("", t.s("index-mine-none", "All schools")),
            choice("cycle", t.s("index-mine-cycle", "My cycle")),
            choice("lists", t.s("index-mine-lists", "All my lists")),
        ];
        if let Some(lists) = lists.get() {
            own.extend(lists.lists.iter().map(|l| choice(format!("list:{}", l.id), l.name.clone())));
        }
        let mut groups = vec![Group { label: String::new(), options: own }];
        let every = schools.map(|s| s.options.get()).unwrap_or_default();
        if !every.is_empty() {
            groups.push(Group {
                label: t.s("live-schools-group", "One school").to_owned(),
                options: every.into_iter().map(|(slug, name)| choice(format!("school:{slug}"), name)).collect(),
            });
        }
        groups
    });
    let label =
        if schools.is_some() { t.s("live-schools-label", "Schools") } else { t.s("index-mine-label", "My schools") };
    let changed = Callback::new(move |v: String| {
        if let Some(schools) = schools {
            if let Some(slug) = v.strip_prefix("school:") {
                on_change.run(None);
                schools.on_change.run(Some(slug.to_owned()));
                return;
            }
            schools.on_change.run(None);
        }
        on_change.run(Mine::decode(&v));
    });
    view! { <MedSelect label=label value=shown on_change=changed groups=groups compact=compact /> }
}

/// Signed out, a `?mine=` or `?list=` link shows every school; this says why.
#[component]
pub fn MineSignedOutNote(search: Memo<Search>) -> impl IntoView {
    let t = use_t("medschools");
    move || {
        let words = search.with(|s| {
            if s.mine_url {
                Some(t.s(
                    "index-mine-signed-out",
                    "This link filters to your tracker's schools. Sign in to see them; all schools are shown.",
                ))
            } else if s.list_url {
                Some(t.s(
                    "index-list-signed-out",
                    "This link filters to a saved list. Sign in to see your lists; all schools are shown.",
                ))
            } else {
                None
            }
        });
        words.map(|words| view! { <p class="medapp-note">{words}</p> })
    }
}

/// Says when the view is not the address's alone, with a way to change it.
#[component]
pub fn PrefsNote(filters: Filters) -> impl IntoView {
    let t = use_t("medschools");
    let device = Memo::new(move |_| filters.from_device());
    let prefs = Memo::new(move |_| filters.view.get().1 == From::Prefs);
    view! {
        {move || {
            device
                .get()
                .then(|| {
                    view! {
                        <p class="medapp-note" data-saved-filters-note="">
                            {t.s("index-saved-filters-note", "Showing your saved filters.")} " "
                            <button
                                type="button"
                                class="medapp-link medapp-inlinebtn"
                                on:click=move |_| save_filters(|s| s.page = Default::default())
                            >
                                {t.s("index-saved-filters-clear", "Clear saved filters")}
                            </button>
                        </p>
                    }
                })
        }}
        {move || {
            prefs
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
    }
}

/// MD, MD-PhD, DO and DO-PhD; at least one stays on, and all four on is no filter.
#[component]
pub fn ProgramMultiSelect(
    #[prop(into)] value: Signal<Programs>,
    #[prop(into)] on_change: Callback<Programs>,
    #[prop(default = false)] compact: bool,
) -> impl IntoView {
    let t = use_t("medschools");
    let options = Signal::derive(move || {
        PROGRAM_KEYS.iter().enumerate().map(|(k, key)| choice(*key, labels::program_key(k))).collect::<Vec<_>>()
    });
    let chosen = Signal::derive(move || value.get().keys().map(|k| PROGRAM_KEYS[k].to_owned()).collect::<Vec<_>>());
    let summary = Signal::derive(move || {
        let set = value.get();
        let names: Vec<&str> = set.keys().map(labels::program_key).collect();
        if set.is_all() {
            t.s("program-set-all", "All programs").to_owned()
        } else if names.len() <= 2 {
            names.join(", ")
        } else {
            t.s("program-set-count", "{{n}} programs").replace("{{n}}", &names.len().to_string())
        }
    });
    let changed = Callback::new(move |next: Vec<String>| {
        on_change.run(Programs::of(next.iter().filter_map(|w| PROGRAM_KEYS.iter().position(|k| k == w))));
    });
    view! {
        <MedMultiSelect
            label=t.s("program-set-label", "Programs")
            options=options
            value=chosen
            on_change=changed
            summary=summary
            compact=compact
            done_label=t.s("multi-select-done", "Done")
        />
    }
}

/// The states that have schools, by name; none checked is every state.
#[component]
pub fn StateMultiSelect(
    #[prop(into)] states: Signal<Vec<String>>,
    #[prop(into)] value: Signal<Vec<String>>,
    #[prop(into)] on_change: Callback<Vec<String>>,
) -> impl IntoView {
    let t = use_t("medschools");
    let options = Signal::derive(move || {
        let mut codes: BTreeSet<String> = states.get().into_iter().collect();
        codes.extend(value.get());
        let mut options: Vec<Choice> = codes
            .into_iter()
            .map(|code| {
                let label = format!("{} ({code})", state_names::name_of(&code));
                choice(code, label)
            })
            .collect();
        options.sort_by(|a, b| a.label.cmp(&b.label));
        options
    });
    let summary = Signal::derive(move || {
        let value = value.get();
        match value.len() {
            0 => t.s("index-state-all", "All states").to_owned(),
            1 | 2 => value.join(", "),
            n => t.s("state-count", "{{n}} states").replace("{{n}}", &n.to_string()),
        }
    });
    let changed = Callback::new(move |mut next: Vec<String>| {
        next.sort();
        on_change.run(next);
    });
    view! {
        <MedMultiSelect
            label=t.s("index-state-label", "State")
            options=options
            value=value
            on_change=changed
            summary=summary
            keep_one=false
            max=MAX_STATES
            search_label=t.s("state-filter-search", "Find a state")
            done_label=t.s("multi-select-done", "Done")
        />
    }
}
