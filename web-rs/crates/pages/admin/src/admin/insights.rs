//! /admin/insights (`insights.tsx`, `components/admin/insights/`): retention, page speed, notices, dead routes, client
//! errors and experiments, one to a tab (`?tab=`). The games a notice can be for come from the build (`data: "shell"`).

use std::collections::HashMap;

use leptos::prelude::*;
use serde::Deserialize;
use serde_json::json;

use super::super::{Answers, Drawn};
use super::desk::{self, Act, Frame, Tone};
use super::speed;
use crate::address::Address;
use crate::i18n::use_t;

const HERE: &str = "/admin/insights";
/// The languages a notice can be for (`LOCALES` in `lib/i18n/config.ts`).
const LOCALES: [&str; 9] = ["en", "zh", "ar", "hi", "es", "fr", "pt", "ru", "ja"];
/// A route with this many loads or fewer is a candidate for consolidation.
const DEAD_AT: u64 = 5;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Cohorts {
    cohorts: Vec<Cohort>,
    computed_at: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Cohort {
    cohort_week: String,
    size: u64,
    weeks: HashMap<String, f64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Views {
    tracking_since: Option<String>,
    routes: Vec<Route>,
}

#[derive(Deserialize)]
struct Route {
    route: String,
    views: u64,
    known: bool,
}

#[derive(Deserialize)]
struct Errors {
    groups: Vec<Group>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Group {
    id: String,
    message: String,
    #[serde(default)]
    top_frame: String,
    #[serde(default)]
    source: String,
    #[serde(default)]
    sample_url: String,
    count: u64,
    first_seen_at: String,
    last_seen_at: String,
    #[serde(default)]
    first_release: String,
    #[serde(default)]
    last_release: String,
    resolved: bool,
    regressed: bool,
}

#[derive(Deserialize)]
struct Experiments {
    experiments: Vec<Experiment>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Experiment {
    id: String,
    key: String,
    name: String,
    status: String,
    test_pct: f64,
    control: Arm,
    test: Arm,
    result: Option<Outcome>,
}

#[derive(Deserialize)]
struct Arm {
    exposed: u64,
    converted: u64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Outcome {
    lift: f64,
    p_value: f64,
}

#[derive(Deserialize)]
struct Notices {
    notices: Vec<Notice>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Notice {
    id: String,
    title: String,
    body: String,
    segment: String,
    segment_value: Option<String>,
    archived: bool,
    dismissed: u64,
}

#[derive(Deserialize, Default)]
struct Catalogue {
    #[serde(default)]
    games: Vec<Game>,
}

#[derive(Deserialize)]
struct Game {
    id: String,
    title: String,
}

fn tab_of(address: &Address) -> &'static str {
    match address.query("tab") {
        Some("notices") => "notices",
        Some("speed") => "speed",
        Some("routes") => "routes",
        Some("errors") => "errors",
        Some("experiments") => "experiments",
        _ => "cohorts",
    }
}

pub fn member_asks(address: &Address) -> Vec<String> {
    let tab = tab_of(address);
    desk::asks([if tab == "speed" { speed::asks(address) } else { ["/api/admin/insights/", tab].concat() }])
}

fn cohorts(answers: &Answers) -> AnyView {
    let t = use_t("f-ops");
    let Some(of) = answers.found::<Cohorts>(1) else { return desk::trouble() };
    let computed = of.computed_at.as_deref().map(|at| {
        let said = t.with("cohorts-computed", "Last computed {{date}}.", &[("date", &"")]).into_owned();
        view! { <span class="dk-note">{said} " " {desk::when(at)}</span> }
    });
    let head = view! {
        <p class="dk-note">{t.s("cohorts-intro", "Share of each weekly signup cohort that signed in or acted in each week after joining. Recomputed daily.")}</p>
        <div class="dk-line">
            {Act::post(t.s("cohorts-recompute", "Recompute now"), "/api/admin/insights/cohorts").view()}
            {computed}
        </div>
    };
    if of.cohorts.is_empty() {
        let none = desk::empty(
            t.s("cohorts-empty", "No cohort data yet. Press \"Recompute now\" to build it from sessions and activity."),
        );
        return view! { {head} {none} }.into_any();
    }
    let weeks = (0..13)
        .map(|w| view! { <th data-num="">{t.with("cohorts-col-week", "W{{n}}", &[("n", &w)]).into_owned()}</th> })
        .collect_view();
    let rows = of
        .cohorts
        .iter()
        .map(|c| {
            let cells = (0..13)
                .map(|w: u32| match c.weeks.get(&w.to_string()) {
                    None => view! { <td></td> }.into_any(),
                    Some(v) => {
                        // Never a full fill: the figure stays readable on it.
                        let fill =
                            format!("background:color-mix(in oklab,var(--site-accent) {:.0}%,transparent)", v * 45.0);
                        view! { <td data-num="" style=fill>{format!("{:.0}%", v * 100.0)}</td> }.into_any()
                    }
                })
                .collect_view();
            view! { <tr><th scope="row">{c.cohort_week.clone()}</th>{desk::num_cell(c.size as f64)}{cells}</tr> }
        })
        .collect_view();
    view! {
        {head}
        <div class="dk-scroll" role="region" aria-label=t.s("cohorts-table-label", "Weekly retention by cohort") tabindex="0">
            <table class="dk-table">
                <thead>
                    <tr>
                        <th>{t.s("cohorts-col-cohort", "Cohort")}</th>
                        <th data-num="">{t.s("cohorts-col-size", "Size")}</th>
                        {weeks}
                    </tr>
                </thead>
                <tbody>{rows}</tbody>
            </table>
        </div>
    }
    .into_any()
}

fn routes(answers: &Answers) -> AnyView {
    let t = use_t("f-ops");
    let intro = t.s("dead-intro", "Hard page loads per top-level route over the last 90 days, from real-user monitoring. In-app navigations are not counted, so treat this as a floor.");
    let Some(of) = answers.found::<Views>(1) else {
        return view! { <p class="dk-note">{intro}</p> {desk::empty(t.s("dead-failed", "Could not load route views."))} }.into_any();
    };
    let since = match &of.tracking_since {
        Some(date) => t.with("dead-since", "Counting since {{date}}.", &[("date", date)]).into_owned(),
        None => t.s("dead-nodata", "No views recorded yet.").to_owned(),
    };
    let (dead, mut live): (Vec<&Route>, Vec<&Route>) = of.routes.iter().partition(|r| r.known && r.views <= DEAD_AT);
    live.reverse();
    let list = |title: &str, rows: &[&Route]| {
        if rows.is_empty() {
            return desk::empty(t.s("dead-none", "Nothing here."));
        }
        let rows = rows
            .iter()
            .map(|r| view! { <tr>{desk::cell(view! { <code>{r.route.clone()}</code> })}{desk::num_cell(r.views as f64)}</tr> }.into_any())
            .collect();
        desk::table(title, vec![desk::col(t.s("desk-route", "Route")), desk::num_col(t.s("desk-views", "Views"))], rows)
    };
    let flagged =
        t.with("dead-flagged", "Candidates for consolidation ({{count}})", &[("count", &dead.len())]).into_owned();
    let rest = t.s("dead-rest", "Everything else");
    view! {
        <p class="dk-note">{intro} " " {since}</p>
        {desk::section(flagged.clone(), list(&flagged, &dead))}
        {desk::section(rest, list(rest, &live))}
    }
    .into_any()
}

fn errors(answers: &Answers) -> AnyView {
    let t = use_t("f-ops");
    let Some(of) = answers.found::<Errors>(1) else { return desk::trouble() };
    if of.groups.is_empty() {
        return desk::empty(t.s("errors-empty", "No client errors recorded yet."));
    }
    let rows = of
        .groups
        .iter()
        .map(|g| {
            let seen = t.with(
                "errors-seen",
                "First seen {{first}} in {{firstRelease}} - last seen {{last}} in {{lastRelease}}",
                &[
                    ("first", &g.first_seen_at.get(..10).unwrap_or_default()),
                    ("firstRelease", &g.first_release),
                    ("last", &g.last_seen_at.get(..16).unwrap_or_default().replace('T', " ")),
                    ("lastRelease", &g.last_release),
                ],
            );
            let toggle = if g.resolved { t.s("errors-reopen", "Reopen") } else { t.s("errors-resolve", "Mark resolved") };
            view! {
                <li>
                    <div class="dk-rows__what">
                        <p class="dk-line">
                            {g.regressed.then(|| desk::badge(t.s("errors-regressed", "Regressed"), Tone::Bad))}
                            {g.resolved.then(|| desk::badge(t.s("errors-resolved", "Resolved"), Tone::Good))}
                            <b>{t.count("errors-count", "{{count}} event", "{{count}} events", g.count as usize).into_owned()}</b>
                            <span class="dk-note">{g.source.clone()}</span>
                        </p>
                        <p dir="auto"><code>{g.message.clone()}</code></p>
                        <p class="dk-note"><code>{g.top_frame.clone()}</code></p>
                        <p class="dk-note">{g.sample_url.clone()}</p>
                        <p class="dk-note">{seen.into_owned()}</p>
                    </div>
                    <div class="dk-rows__do">
                        {Act::new(toggle, "PATCH", "/api/admin/insights/errors").body(json!({ "id": g.id, "resolved": !g.resolved })).view()}
                    </div>
                </li>
            }
        })
        .collect_view();
    view! { <ul class="dk-rows">{rows}</ul> }.into_any()
}

fn experiments(answers: &Answers) -> AnyView {
    let t = use_t("f-ops");
    let form = view! {
        <p class="dk-note">{t.s("exp-intro", "Signed-in members are split by a sticky hash of their id. Code reads useExperiment(key) and calls convertExperiment(key) on the goal; exposures and conversions are counted once per member.")}</p>
        <form class="dk-form" data-send="POST" data-to="/api/admin/insights/experiments">
            <div class="dk-form__row">
                {desk::field(t.s("exp-key", "Key"), view! { <input name="key" required="" placeholder="new-onboarding" autocomplete="off" /> })}
                {desk::field(t.s("exp-name", "Name"), view! { <input name="name" required="" maxlength="120" /> })}
                {desk::field(t.s("exp-pct", "Test %"), view! { <input type="number" name="testPct" min="1" max="100" value="50" required="" /> })}
            </div>
            <button type="submit" class="dk-btn dk-btn--primary">{t.s("exp-create", "Create")}</button>
        </form>
    };
    let Some(of) = answers.found::<Experiments>(1) else { return view! { {form} {desk::trouble()} }.into_any() };
    let rows = of
        .experiments
        .iter()
        .map(|x| {
            let running = x.status == "RUNNING";
            let verdict = match &x.result {
                None => t.s("exp-nodata", "No data yet").to_owned(),
                Some(_) if x.control.exposed < 100 || x.test.exposed < 100 => t.s("exp-small", "Too few members to call (need 100 per arm)").to_owned(),
                Some(r) if r.p_value < 0.05 => t.with("exp-significant", "Significant (p = {{p}})", &[("p", &format!("{:.3}", r.p_value))]).into_owned(),
                Some(r) => t.with("exp-notsig", "Not significant (p = {{p}})", &[("p", &format!("{:.3}", r.p_value))]).into_owned(),
            };
            let lift = x.result.as_ref().map(|r| t.with("exp-lift", "Lift {{lift}} points. ", &[("lift", &format!("{:.1}", r.lift * 100.0))]).into_owned());
            let arm = |label: String, a: &Arm| {
                let rate = if a.exposed == 0 { 0.0 } else { a.converted as f64 / a.exposed as f64 };
                let said = t.with(
                    "exp-arm",
                    "{{converted}} of {{exposed}} converted ({{rate}})",
                    &[("converted", &a.converted), ("exposed", &a.exposed), ("rate", &format!("{:.1}%", rate * 100.0))],
                );
                view! { <p><span class="dk-note">{label}</span> " " <b>{said.into_owned()}</b></p> }
            };
            let (label, status) = if running { (t.s("exp-stop", "Stop"), "STOPPED") } else { (t.s("exp-start", "Start"), "RUNNING") };
            view! {
                <li>
                    <div class="dk-rows__what">
                        <p class="dk-line">
                            <b>{x.name.clone()}</b>
                            <code>{x.key.clone()}</code>
                            {desk::badge(x.status.clone(), if running { Tone::Good } else { Tone::Plain })}
                        </p>
                        {arm(t.s("exp-control", "Control").to_owned(), &x.control)}
                        {arm(t.with("exp-test", "Test ({{pct}}%)", &[("pct", &desk::decimal(x.test_pct))]).into_owned(), &x.test)}
                        <p class="dk-note">{lift} {verdict}</p>
                    </div>
                    <div class="dk-rows__do">
                        {Act::new(label, "PATCH", "/api/admin/insights/experiments").body(json!({ "id": x.id, "status": status })).view()}
                    </div>
                </li>
            }
        })
        .collect_view();
    view! { {form} <ul class="dk-rows">{rows}</ul> }.into_any()
}

fn notices(answers: &Answers) -> AnyView {
    let t = use_t("f-ops");
    let games = answers.found::<Catalogue>(2).unwrap_or_default().games;
    let mut game_options = vec![(String::new(), t.s("notices-pick", "Choose...").to_owned())];
    game_options.extend(games.into_iter().map(|g| (g.id, g.title)));
    let mut locale_options = vec![(String::new(), t.s("notices-pick", "Choose...").to_owned())];
    locale_options.extend(LOCALES.iter().map(|l| ((*l).to_owned(), (*l).to_owned())));
    let segments = vec![
        ("all".to_owned(), t.s("notices-seg-all", "Everyone").to_owned()),
        ("new".to_owned(), t.s("notices-seg-new", "New members (under 7 days)").to_owned()),
        ("game".to_owned(), t.s("notices-seg-game-opt", "Players of a game").to_owned()),
        ("locale".to_owned(), t.s("notices-seg-locale-opt", "A language").to_owned()),
    ];
    // Each of the two second lists is named `segmentValue`; an unchosen one is left out of what is sent.
    let form = view! {
        <form class="dk-form" data-send="POST" data-to="/api/admin/insights/notices" data-said=t.s("notices-published", "Notice published.")>
            {desk::field(t.s("notices-title", "Title"), view! { <input name="title" required="" maxlength="120" /> })}
            {desk::field(t.s("notices-body", "Message"), view! { <textarea name="body" required="" maxlength="500" rows="3"></textarea> })}
            {desk::field(t.s("notices-link", "Link (optional)"), view! { <input name="linkUrl" maxlength="300" placeholder="/games" /> })}
            <div class="dk-form__row dk-segments">
                {desk::field(t.s("notices-segment", "Audience"), desk::select("segment", "all", segments))}
                <div data-segment="game">{desk::field(t.s("notices-game", "Game"), desk::select("segmentValue", "", game_options))}</div>
                <div data-segment="locale">{desk::field(t.s("notices-locale", "Language"), desk::select("segmentValue", "", locale_options))}</div>
            </div>
            <button type="submit" class="dk-btn dk-btn--primary">{t.s("notices-publish", "Publish notice")}</button>
        </form>
    };
    let Some(of) = answers.found::<Notices>(1) else { return view! { {form} {desk::trouble()} }.into_any() };
    let rows = of
        .notices
        .iter()
        .map(|n| {
            let value = n.segment_value.clone().unwrap_or_default();
            let segment = match n.segment.as_str() {
                "all" => t.s("notices-seg-all", "Everyone").to_owned(),
                "new" => t.s("notices-seg-new", "New members (under 7 days)").to_owned(),
                "game" => t.with("notices-seg-game", "Players of {{value}}", &[("value", &value)]).into_owned(),
                _ => t.with("notices-seg-locale", "Locale {{value}}", &[("value", &value)]).into_owned(),
            };
            let dismissed = t.with("notices-dismissed", "{{count}} dismissed", &[("count", &n.dismissed)]).into_owned();
            view! {
                <li>
                    <div class="dk-rows__what">
                        <p dir="auto"><b>{n.title.clone()}</b></p>
                        <p dir="auto">{n.body.clone()}</p>
                        <p class="dk-line dk-note">
                            <span>{segment}</span>
                            <span>{dismissed}</span>
                            {n.archived.then(|| desk::badge(t.s("notices-archived", "archived"), Tone::Plain))}
                        </p>
                    </div>
                    <div class="dk-rows__do">
                        {(!n.archived).then(|| Act::new(t.s("notices-archive", "Archive"), "DELETE", "/api/admin/insights/notices").body(json!({ "id": n.id })).view())}
                    </div>
                </li>
            }
        })
        .collect_view();
    view! { {form} <ul class="dk-rows">{rows}</ul> }.into_any()
}

pub fn draw(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("f-ops");
    let tab = tab_of(address);
    let tabs = desk::tabs(
        t.s("page-tabs", "Insight tools"),
        HERE,
        "tab",
        tab,
        vec![
            ("cohorts", t.s("tab-cohorts", "Retention").to_owned(), None),
            ("speed", t.s("tab-speed", "Page speed").to_owned(), None),
            ("notices", t.s("tab-notices", "Notices").to_owned(), None),
            ("routes", t.s("tab-routes", "Dead routes").to_owned(), None),
            ("errors", t.s("tab-errors", "Errors").to_owned(), None),
            ("experiments", t.s("tab-experiments", "Experiments").to_owned(), None),
        ],
    );
    let body = match tab {
        "notices" => notices(answers),
        "speed" => speed::draw(HERE, address, answers),
        "routes" => routes(answers),
        "errors" => errors(answers),
        "experiments" => experiments(answers),
        _ => cohorts(answers),
    };
    let frame = Frame::of(HERE).title(t.s("page-title", "Insights"));
    desk::page(address, answers, frame, view! { {tabs} {body} })
}
