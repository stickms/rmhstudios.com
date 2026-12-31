//! The index, live page and rail's rules (`engine/{search,prefs,saved-filters,mine,public-read}.ts`,
//! `ui/event-time.ts`, `ui/rail/your-schools.ts`): what their addresses say, whose value wins, what the API is asked,
//! and the answers' shapes.

use std::collections::{BTreeSet, HashSet};

use serde::Deserialize;
use serde_json::{Value, json};
use site_ui::address::{href, segment};

use super::programs::{PROGRAM_KEYS, Programs};
use super::state_names::HOME_STATES;

pub const Q_MAX: usize = 80;
pub const MAX_STATES: usize = 10;
const MAX_SCHOOLS_FILTER: usize = 300;

/// The public event types, in the order of the rail's boxes and the saved filters.
pub const EVENT_TYPES: [&str; 7] =
    ["INTERVIEW", "SECONDARY", "ACCEPTANCE", "WAITLIST", "REJECTION", "HOLD", "WITHDRAWN"];
/// The order of the live page's select.
pub const SELECT_TYPES: [&str; 7] =
    ["INTERVIEW", "SECONDARY", "WAITLIST", "REJECTION", "ACCEPTANCE", "WITHDRAWN", "HOLD"];

pub const PREFS_PATH: &str = "/api/medschools/me/prefs";
pub const LISTS_PATH: &str = "/api/medschools/me/lists";
pub const TRACKER_PATH: &str = "/api/medschools/me/tracker";

fn is_slug(v: &str) -> bool {
    (1..=80).contains(&v.len()) && v.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

fn is_list_id(v: &str) -> bool {
    (1..=40).contains(&v.len()) && v.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
}

/// "My schools": the newest tracker cycle, every list, or one list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Mine {
    Cycle,
    Lists,
    List(String),
}

impl Mine {
    pub fn encode(choice: Option<&Mine>) -> String {
        match choice {
            None => String::new(),
            Some(Mine::Cycle) => "cycle".into(),
            Some(Mine::Lists) => "lists".into(),
            Some(Mine::List(id)) => format!("list:{id}"),
        }
    }

    pub fn decode(v: &str) -> Option<Mine> {
        match v {
            "cycle" => Some(Mine::Cycle),
            "lists" => Some(Mine::Lists),
            _ => v.strip_prefix("list:").filter(|id| is_list_id(id)).map(|id| Mine::List(id.into())),
        }
    }

    /// The `mine` and `list` parameters a choice writes: both are always named, so the other is cleared.
    pub fn query(choice: Option<&Mine>) -> (Option<&'static str>, Option<String>) {
        match choice {
            None => (None, None),
            Some(Mine::Cycle) => (Some("cycle"), None),
            Some(Mine::Lists) => (None, Some("all".into())),
            Some(Mine::List(id)) => (None, Some(id.clone())),
        }
    }
}

/// `state=CA,NY`: two-letter codes, upper-cased, deduped, sorted, at most [`MAX_STATES`].
pub fn parse_states(v: &str) -> Vec<String> {
    let codes: BTreeSet<String> = v
        .split(',')
        .map(|s| s.trim().to_ascii_uppercase())
        .filter(|s| s.len() == 2 && s.bytes().all(|b| b.is_ascii_uppercase()))
        .collect();
    codes.into_iter().take(MAX_STATES).collect()
}

/// What the address of the index or the live page says. An absent value is silent.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Search {
    pub q: Option<String>,
    pub states: Option<Vec<String>>,
    pub programs: Option<Programs>,
    pub mine: Option<Mine>,
    /// `mine=cycle` or a `list=` is written, for the signed-out note.
    pub mine_url: bool,
    pub list_url: bool,
    /// The live page's event type.
    pub kind: Option<&'static str>,
    pub school: Option<String>,
    /// The index's `source=admit`.
    pub admit: bool,
}

/// `get` is [`site_ui::address::Address::query`]: trimmed, None when empty.
pub fn parse_search<'a>(get: impl Fn(&str) -> Option<&'a str>) -> Search {
    let q = get("q").map(|q| q.chars().take(Q_MAX).collect());
    let states = get("state").map(parse_states).filter(|s| !s.is_empty());
    let degree = get("degree").filter(|d| matches!(*d, "MD" | "DO" | "ALL"));
    let program =
        get("program").map(str::to_ascii_uppercase).and_then(|p| ["ALL", "REG", "PHD"].into_iter().find(|a| *a == p));
    let programs = get("programs").and_then(Programs::parse).or_else(|| {
        (degree.is_some() || program.is_some()).then(|| Programs::from_legacy(degree.filter(|d| *d != "ALL"), program))
    });
    let mine_url = get("mine").is_some_and(|m| m.eq_ignore_ascii_case("cycle"));
    let list = get("list").filter(|l| is_list_id(l));
    let mine = if mine_url {
        Some(Mine::Cycle)
    } else {
        list.map(|l| if l == "all" { Mine::Lists } else { Mine::List(l.into()) })
    };
    let kind = get("type").map(str::to_ascii_uppercase).and_then(|t| EVENT_TYPES.into_iter().find(|a| *a == t));
    let school = get("school").filter(|s| is_slug(s)).map(str::to_owned);
    let admit = get("source").is_some_and(|s| s.eq_ignore_ascii_case("admit"));
    Search { q, states, programs, mine, mine_url, list_url: list.is_some(), kind, school, admit }
}

/// Where a filter's value came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum From {
    Url,
    Device,
    Prefs,
    Default,
}

/// The one precedence rule: the address, else this device, else the member's preference, else the default.
pub fn pick<T>(url: Option<T>, device: Option<T>, prefs: Option<T>, fallback: T) -> (T, From) {
    match (url, device, prefs) {
        (Some(v), ..) => (v, From::Url),
        (None, Some(v), _) => (v, From::Device),
        (None, None, Some(v)) => (v, From::Prefs),
        _ => (fallback, From::Default),
    }
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Prefs {
    pub programs: Vec<String>,
    pub program_filter: Option<String>,
    pub degree: Option<String>,
}

fn programs_of(words: &[String]) -> Programs {
    Programs::of(words.iter().filter_map(|w| PROGRAM_KEYS.iter().position(|k| k == w)))
}

/// The preferred program set; all four is no preference.
pub fn pref_programs(prefs: Option<&Prefs>) -> Programs {
    let Some(prefs) = prefs else { return Programs::ALL };
    let stored = programs_of(&prefs.programs);
    if stored != Programs::NONE {
        return stored;
    }
    let degree = prefs.degree.as_deref().filter(|d| matches!(*d, "MD" | "DO"));
    let program = prefs.program_filter.as_deref().filter(|p| matches!(*p, "REG" | "PHD"));
    Programs::from_legacy(degree, program)
}

/// The set a page shows and where it came from.
pub fn view_programs(url: Option<Programs>, device: Option<Programs>, prefs: Option<&Prefs>) -> (Programs, From) {
    let preferred = Some(pref_programs(prefs)).filter(|p| !p.is_all());
    pick(url, device, preferred, Programs::ALL)
}

/// The `programs=` a page writes for a chosen set: left out only when neither it nor the preference narrows.
pub fn written_programs(next: Programs, prefs: Option<&Prefs>) -> Option<String> {
    (!next.is_all() || !pref_programs(prefs).is_all()).then(|| next.value())
}

/// One scope of what this device remembers. `types` are of the rail only, `states` of the pages only.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Scope {
    pub programs: Option<Programs>,
    pub states: Option<Vec<String>>,
    pub types: Option<Vec<&'static str>>,
    pub mine: Option<Mine>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Saved {
    pub page: Scope,
    pub rail: Scope,
}

pub const SAVED_KEY: &str = "rmh-medschool-filters";

impl Scope {
    fn read(raw: Option<&Value>) -> Scope {
        let Some(raw) = raw else { return Scope::default() };
        let words = |name: &str| {
            raw.get(name)
                .and_then(Value::as_array)
                .map(|a| a.iter().filter_map(Value::as_str).map(str::to_owned).collect::<Vec<_>>())
        };
        let programs = words("programs").map(|w| programs_of(&w)).filter(|p| *p != Programs::NONE && !p.is_all());
        let states = words("states")
            .map(|w| {
                let known: BTreeSet<String> =
                    w.into_iter().filter(|s| HOME_STATES.iter().any(|(c, _)| c == s)).collect();
                known.into_iter().take(MAX_STATES).collect::<Vec<_>>()
            })
            .filter(|s| !s.is_empty());
        let types = words("types")
            .map(|w| EVENT_TYPES.into_iter().filter(|t| w.iter().any(|x| x == t)).collect::<Vec<_>>())
            .filter(|t| !t.is_empty() && t.len() < EVENT_TYPES.len());
        let mine = raw.get("mine").and_then(Value::as_str).and_then(Mine::decode);
        Scope { programs, states, types, mine }
    }

    fn write(&self) -> Option<Value> {
        let mut out = serde_json::Map::new();
        if let Some(p) = self.programs.filter(|p| !p.is_all() && *p != Programs::NONE) {
            out.insert("programs".into(), json!(p.keys().map(|k| PROGRAM_KEYS[k]).collect::<Vec<_>>()));
        }
        if let Some(states) = self.states.as_ref().filter(|s| !s.is_empty()) {
            out.insert("states".into(), json!(states));
        }
        if let Some(types) = self.types.as_ref().filter(|t| !t.is_empty() && t.len() < EVENT_TYPES.len()) {
            out.insert("types".into(), json!(types));
        }
        if let Some(mine) = &self.mine {
            out.insert("mine".into(), Mine::encode(Some(mine)).into());
        }
        (!out.is_empty()).then_some(Value::Object(out))
    }
}

impl Saved {
    /// Whatever is stored (nothing, junk, another version's shape) reads as a valid value.
    pub fn parse(raw: Option<&str>) -> Saved {
        let value: Value = raw.and_then(|raw| serde_json::from_str(raw).ok()).unwrap_or_default();
        Saved { page: Scope::read(value.get("page")), rail: Scope::read(value.get("rail")) }
    }

    /// None when nothing is saved: the key goes.
    pub fn serialize(&self) -> Option<String> {
        let mut out = serde_json::Map::new();
        if let Some(page) = self.page.write() {
            out.insert("page".into(), page);
        }
        if let Some(rail) = self.rail.write() {
            out.insert("rail".into(), rail);
        }
        (!out.is_empty()).then(|| Value::Object(out).to_string())
    }
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct SchoolRef {
    pub slug: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Tracker {
    pub cycle: Option<Cycle>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Cycle {
    pub applications: Vec<Application>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Application {
    pub school: SchoolRef,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Lists {
    pub lists: Vec<List>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct List {
    pub id: String,
    pub name: String,
    pub items: Vec<Item>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Item {
    pub id: String,
    pub school: ItemSchool,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct ItemSchool {
    pub slug: String,
}

/// The items of `list` that hold the school (a school can sit in a list once per program).
pub fn holding(list: &List, slug: &str) -> Vec<String> {
    list.items.iter().filter(|i| i.school.slug == slug).map(|i| i.id.clone()).collect()
}

pub fn item_path(list: &str, item: &str) -> String {
    format!("{LISTS_PATH}/{}/items/{}", segment(list), segment(item))
}

/// The slugs a choice names. None is no filter (none chosen, not answered yet, or a list that is gone); an empty set
/// filters everything out.
pub fn mine_slugs(choice: Option<&Mine>, tracker: Option<&Tracker>, lists: Option<&Lists>) -> Option<BTreeSet<String>> {
    match choice? {
        Mine::Cycle => {
            let cycle = tracker?.cycle.as_ref();
            Some(cycle.iter().flat_map(|c| c.applications.iter().map(|a| a.school.slug.clone())).collect())
        }
        choice => {
            let lists = &lists?.lists;
            let chosen: Vec<&List> =
                lists.iter().filter(|l| !matches!(choice, Mine::List(id) if *id != l.id)).collect();
            if matches!(choice, Mine::List(_)) && chosen.is_empty() {
                return None;
            }
            Some(chosen.iter().flat_map(|l| l.items.iter().map(|i| i.school.slug.clone())).collect())
        }
    }
}

/// The public `schools=` value: valid slugs, sorted, at most 300. None for an empty set, which asks for nothing.
pub fn schools_param(slugs: &BTreeSet<String>) -> Option<String> {
    let out: Vec<&str> = slugs.iter().map(String::as_str).filter(|s| is_slug(s)).take(MAX_SCHOOLS_FILTER).collect();
    (!out.is_empty()).then(|| out.join(","))
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Latest {
    pub event_type: String,
    pub occurred_at: String,
    pub day_only: bool,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Reported {
    pub source: String,
    pub count: u64,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Accounted {
    pub counted: u64,
    pub of: u64,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SchoolItem {
    pub slug: String,
    pub name: String,
    pub short_name: String,
    pub degree: String,
    pub city: String,
    pub state: String,
    pub reported: Option<Reported>,
    pub latest: Option<Latest>,
    pub accounted: Option<Accounted>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Schools {
    pub schools: Vec<SchoolItem>,
    pub states: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LiveSchool {
    pub slug: String,
    pub short_name: String,
    pub name: String,
    pub degree: String,
    pub city: String,
    pub state: String,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LiveEvent {
    pub id: String,
    pub event_type: String,
    pub program: Option<String>,
    pub school: LiveSchool,
    pub occurred_at: String,
    pub source: String,
    pub wave: bool,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Live {
    pub events: Vec<LiveEvent>,
    pub next_cursor: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Count {
    pub event_type: String,
    pub count: u64,
}

#[derive(Clone, Debug, Deserialize)]
pub struct SchoolCount {
    pub school: LiveSchool,
    pub count: u64,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct Summary {
    pub counts: Vec<Count>,
    pub waves: Vec<SchoolCount>,
    pub active: Vec<SchoolCount>,
}

/// ADMIT and SDN report some events with a day only, stored at exactly 00:00 UTC.
pub fn is_day_only(source: &str, occurred_at: &str) -> bool {
    matches!(source, "ADMIT" | "SDN") && occurred_at.get(10..) == Some("T00:00:00.000Z")
}

/// A refetched newest page merged into the rows on screen by id. `gap`: nothing of it was known, so the rows held are
/// no longer contiguous with it and only the new page stays.
pub fn merge_head(prev: &[LiveEvent], head: Vec<LiveEvent>) -> (Vec<LiveEvent>, bool) {
    if prev.is_empty() {
        return (head, false);
    }
    let known: HashSet<&str> = prev.iter().map(|r| r.id.as_str()).collect();
    let fresh: Vec<LiveEvent> = head.iter().filter(|r| !known.contains(r.id.as_str())).cloned().collect();
    if !head.is_empty() && fresh.len() == head.len() {
        return (head, true);
    }
    let mut rows = fresh;
    rows.extend_from_slice(prev);
    (rows, false)
}

/// The schools-list request (`indexQuery`).
pub fn schools_path(q: Option<&str>, states: &[String], programs: Programs, admit: bool) -> String {
    let state = (!states.is_empty()).then(|| states.join(","));
    href(
        "/api/medschools/schools",
        &[
            ("q", q),
            ("state", state.as_deref()),
            ("programs", programs.query_value().as_deref()),
            ("source", admit.then_some("admit")),
        ],
    )
}

/// The live feed's filters before the chosen school's degree narrows the programs (`liveSearchOf`).
#[derive(Clone, Debug, Default)]
pub struct LiveFilters<'a> {
    pub kind: Option<&'a str>,
    pub school: Option<&'a str>,
    pub q: Option<&'a str>,
    pub states: &'a [String],
    pub programs: Programs,
    pub schools: Option<&'a str>,
}

/// The first page of the live feed (`resolveLiveFilters`). With one school chosen the set keeps that degree only.
pub fn live_path(f: &LiveFilters, school_degree: Option<&str>) -> String {
    let mut set = f.programs;
    if let Some(degree) = school_degree {
        set = Programs::of(set.keys().filter(|k| super::programs::pair(*k).0 == degree));
    }
    let state = (!f.states.is_empty()).then(|| f.states.join(","));
    href(
        "/api/medschools/live",
        &[
            ("type", f.kind),
            ("school", f.school),
            ("q", f.q),
            ("state", state.as_deref()),
            ("schools", f.schools),
            ("programs", set.query_value().as_deref()),
        ],
    )
}

/// The rail's first page: 15 rows, its own filters.
pub fn rail_path(q: &str, types: &[&str], programs: Programs, schools: Option<&str>) -> String {
    let types = (types.len() < EVENT_TYPES.len()).then(|| types.join(",").to_ascii_lowercase());
    href(
        "/api/medschools/live",
        &[
            ("limit", Some("15")),
            ("q", Some(q).filter(|q| !q.is_empty())),
            ("types", types.as_deref()),
            ("programs", programs.query_value().as_deref()),
            ("schools", schools),
        ],
    )
}

pub fn summary_path(programs: Programs, states: &[String], schools: Option<&str>) -> String {
    let state = (!states.is_empty()).then(|| states.join(","));
    href(
        "/api/medschools/live/summary",
        &[("programs", programs.query_value().as_deref()), ("state", state.as_deref()), ("schools", schools)],
    )
}

/// "Your schools": the member's tracker and list schools that have a public status, newest first, eight at most.
pub fn your_schools(slugs: &BTreeSet<String>, schools: &[SchoolItem]) -> Vec<SchoolItem> {
    let mut rows: Vec<SchoolItem> =
        schools.iter().filter(|s| slugs.contains(&s.slug) && s.latest.is_some()).cloned().collect();
    let at = |s: &SchoolItem| s.latest.as_ref().map(|l| l.occurred_at.clone()).unwrap_or_default();
    rows.sort_by(|a, b| at(b).cmp(&at(a)).then_with(|| a.name.cmp(&b.name)));
    rows.truncate(8);
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    fn search(query: &[(&'static str, &'static str)]) -> Search {
        parse_search(|name| query.iter().find(|(n, _)| *n == name).map(|(_, v)| *v))
    }

    #[test]
    fn reads_the_address() {
        let s = search(&[("state", "ny, ca,ny,zzz"), ("degree", "DO"), ("program", "phd"), ("list", "all")]);
        assert_eq!(s.states, Some(vec!["CA".into(), "NY".into()]));
        assert_eq!(s.programs.map(Programs::value), Some("do-phd".into()));
        assert_eq!(s.mine, Some(Mine::Lists));
        assert_eq!(search(&[("mine", "CYCLE"), ("list", "abc")]).mine, Some(Mine::Cycle));
        assert_eq!(search(&[("type", "hold")]).kind, Some("HOLD"));
    }

    #[test]
    fn the_address_beats_the_device_beats_the_preference() {
        let prefs = Prefs { programs: vec!["md".into()], ..Prefs::default() };
        assert_eq!(view_programs(None, None, Some(&prefs)), (Programs::of([0]), From::Prefs));
        assert_eq!(view_programs(None, Some(Programs::of([2])), Some(&prefs)).1, From::Device);
        assert_eq!(view_programs(Some(Programs::ALL), Some(Programs::of([2])), None), (Programs::ALL, From::Url));
        assert_eq!(written_programs(Programs::ALL, Some(&prefs)), Some("md,md-phd,do,do-phd".into()));
        assert_eq!(written_programs(Programs::ALL, None), None);
    }

    #[test]
    fn saved_filters_drop_the_defaults_and_junk() {
        let saved = Saved::parse(Some(r#"{"page":{"states":["CA","QQ"],"mine":"list:a1"},"rail":{"types":[]}}"#));
        assert_eq!(saved.page.states, Some(vec!["CA".into()]));
        assert_eq!(saved.page.mine, Some(Mine::List("a1".into())));
        assert_eq!(saved.rail, Scope::default());
        assert_eq!(Saved::parse(Some("junk")).serialize(), None);
    }

    #[test]
    fn a_school_narrows_the_feed_to_its_degree() {
        let f = LiveFilters { school: Some("x"), ..LiveFilters::default() };
        assert_eq!(live_path(&f, Some("DO")), "/api/medschools/live?school=x&programs=do%2Cdo-phd");
        assert_eq!(live_path(&LiveFilters::default(), None), "/api/medschools/live");
    }
}
