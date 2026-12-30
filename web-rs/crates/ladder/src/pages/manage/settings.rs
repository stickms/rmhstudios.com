//! /rmhladder/settings (`app/routes/rmhladder/settings.tsx`).

use leptos::prelude::*;
use serde::Deserialize;
use serde_json::Value;
use site_ui::address::Address;
use site_ui::i18n::use_t;
use site_ui::icons::{Icon, icon};
use site_ui::pages::{Answers, Drawn};

use super::kit::{chevron, error_line, switch};

const DIGESTS: [&str; 3] = ["immediate", "daily", "weekly"];
const PROGRAM_TYPES: [&str; 10] = [
    "internship",
    "summer_analyst",
    "summer_associate",
    "analyst_program",
    "rotational_program",
    "new_grad",
    "leadership_development",
    "entry_level",
    "mba",
    "other",
];

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Loaded {
    prefs: Prefs,
    keywords: Vec<Keyword>,
    companies: Vec<Company>,
    watchlist_company_ids: Vec<String>,
    saved_searches: Vec<Search>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct Prefs {
    relevance_threshold: Option<i64>,
    preferred_cities: Vec<String>,
    preferred_program_types: Vec<String>,
    timezone: Option<String>,
    quiet_hours_start: Option<i64>,
    quiet_hours_end: Option<i64>,
    resume_match_threshold: Option<i64>,
    digest_frequency: Option<String>,
    channel_in_app: Option<bool>,
    channel_email: Option<bool>,
    channel_discord: Option<bool>,
    calendar_in_feed: Option<bool>,
}

#[derive(Deserialize)]
struct Keyword {
    keyword: String,
    #[serde(rename = "type")]
    kind: String,
    weight: Option<i64>,
}

#[derive(Deserialize)]
struct Company {
    id: String,
    name: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Search {
    id: String,
    name: String,
    filters: Value,
    alerts_on: bool,
}

const SECTION: &str = "flex flex-col gap-4 py-5 sm:py-5";
const FIELD: &str = "flex flex-col gap-2 border-0 p-0 m-0";
const LABEL: &str = "text-sm font-medium text-site-text";
const HINT: &str = "text-sm text-site-text-muted";
const CHIP_BUTTON: &str = "touch-target inline-flex size-8 items-center justify-center rounded-site-sm text-site-text-muted transition-colors hover:text-site-text";

/// A toggle button of a set (`Button` with `aria-pressed`).
fn toggle(act: &'static str, value: String, on: bool, label: String) -> impl IntoView {
    view! {
        <button
            type="button"
            data-slot="lx-button"
            data-variant="default"
            data-size="sm"
            class="lx-btn min-h-11"
            aria-pressed=if on { "true" } else { "false" }
            data-act=act
            data-value=value.clone()
            data-k=[act, ":", &value].concat()
        >
            <span class="contents">{label}</span>
        </button>
    }
}

fn hours(
    id: &'static str,
    name: &'static str,
    label: &'static str,
    off: &'static str,
    at: Option<i64>,
) -> impl IntoView {
    view! {
        <label class=FIELD for=id>
            <span class=LABEL>{label}</span>
            <span class="lx-select" data-size="default">
                <select id=id data-slot="lx-select" class="lx-field lx-select__control" data-pref=name data-k=id>
                    <option value="" selected=at.is_none()>{off}</option>
                    {(0..24)
                        .map(|hour| view! {
                            <option value=hour.to_string() selected=at == Some(hour)>{format!("{hour:02}:00")}</option>
                        })
                        .collect_view()}
                </select>
                {chevron()}
            </span>
        </label>
    }
}

pub fn draw(address: &Address, answers: &Answers) -> Option<Drawn> {
    super::signed_in(false)?;
    let data: Loaded = answers.found(0)?;
    let t = use_t("site");
    let calendar = use_t("ladder-calendar");
    let Loaded { prefs, keywords, companies, watchlist_company_ids: watched, saved_searches } = data;
    let threshold = prefs.relevance_threshold.unwrap_or(60);
    let cities = prefs.preferred_cities.join(", ");
    let zone = prefs.timezone.clone().unwrap_or_else(|| "America/New_York".into());
    let programs = PROGRAM_TYPES.map(|program| {
        let on = prefs.preferred_program_types.iter().any(|p| p == program);
        toggle("program", program.to_owned(), on, program.replace('_', " "))
    });
    let digests =
        DIGESTS.map(|d| toggle("digest", d.to_owned(), prefs.digest_frequency.as_deref() == Some(d), d.to_owned()));
    let channels = [
        ("channelInApp", t.s("ladder.settings.channelInApp", "In-app"), prefs.channel_in_app),
        ("channelEmail", t.s("ladder.settings.channelEmail", "Email"), prefs.channel_email),
        ("channelDiscord", "Discord", prefs.channel_discord),
    ]
    .map(|(key, label, on)| toggle("channel", key.to_owned(), on == Some(true), label.to_owned()));
    let none = keywords.is_empty();
    let keywords = keywords
        .into_iter()
        .map(|k| {
            let block = k.kind == "block";
            let class = if block {
                "inline-flex items-center gap-2 rounded-site-sm border py-1 pr-1 pl-3 text-sm border-site-danger/30 bg-site-danger/10"
            } else {
                "inline-flex items-center gap-2 rounded-site-sm border py-1 pr-1 pl-3 text-sm border-site-accent/30 bg-site-bg-subtle"
            };
            let weight = (k.kind == "boost").then(|| view! { <span class="rl-mono">{format!("+{}", k.weight.unwrap_or(0))}</span> });
            let label = t.with("ladder.settings.removeKeyword", "Remove keyword {{keyword}}", &[("keyword", &k.keyword)]);
            view! {
                <span class=class>
                    {k.keyword.clone()}
                    {weight}
                    <button
                        type="button"
                        class=CHIP_BUTTON
                        aria-label=label
                        data-act="drop-keyword"
                        data-value=k.keyword.clone()
                        data-type=k.kind.clone()
                        data-k=["drop:", &k.kind, ":", &k.keyword].concat()
                    >
                        {icon(Icon::X, "size-4")}
                    </button>
                </span>
            }
        })
        .collect_view();
    let choices = companies
        .iter()
        .filter(|c| !watched.contains(&c.id))
        .map(|c| view! { <option value=c.id.clone()>{c.name.clone()}</option> })
        .collect_view();
    let watching = watched
        .iter()
        .map(|id| {
            let name = companies
                .iter()
                .find(|c| c.id == *id)
                .map_or_else(|| t.s("ladder.settings.company", "Company").to_owned(), |c| c.name.clone());
            let label = t.with("ladder.settings.stopWatching", "Stop watching {{name}}", &[("name", &name)]);
            view! {
                <span class="inline-flex items-center gap-2 rounded-site-sm border border-site-accent/30 bg-site-bg-subtle py-1 pr-1 pl-3 text-sm">
                    {name}
                    <button
                        type="button"
                        class=CHIP_BUTTON
                        aria-label=label
                        data-act="unwatch"
                        data-value=id.clone()
                        data-k=["unwatch:", id].concat()
                    >
                        {icon(Icon::X, "size-4")}
                    </button>
                </span>
            }
        })
        .collect_view();
    let searches = if saved_searches.is_empty() {
        view! { <p class=HINT>{t.s("ladder.settings.noSearches", "Save filters from the Jobs page to manage their alerts here.")}</p> }
            .into_any()
    } else {
        let rows = saved_searches
            .into_iter()
            .map(|s| {
                let on = s.alerts_on;
                let body = serde_json::json!({ "id": s.id, "name": s.name, "filters": s.filters, "alertsOn": !on });
                view! {
                    <li class="surface-field flex min-h-14 flex-wrap items-center gap-2 rounded-site-sm px-3 py-2">
                        <span class="mr-auto font-medium">{s.name.clone()}</span>
                        <button
                            type="button"
                            data-slot="lx-button"
                            data-variant="default"
                            data-size="sm"
                            class="lx-btn min-h-11"
                            aria-pressed=if on { "true" } else { "false" }
                            data-act="search-alerts"
                            data-value=body.to_string()
                            data-k=["alerts:", &s.id].concat()
                        >
                            <span class="contents">
                                {if on { t.s("ladder.settings.alertsOn", "Alerts on") } else { t.s("ladder.settings.alertsOff", "Alerts off") }}
                            </span>
                        </button>
                        <button
                            type="button"
                            data-slot="lx-button"
                            data-variant="default"
                            data-size="sm"
                            class="lx-btn min-h-11"
                            data-act="search-delete"
                            data-value=s.id.clone()
                            data-k=["delete:", &s.id].concat()
                        >
                            <span class="contents">{t.s("ladder.settings.delete", "Delete")}</span>
                        </button>
                    </li>
                }
            })
            .collect_view();
        view! { <ul class="space-y-2">{rows}</ul> }.into_any()
    };
    let off = t.s("ladder.settings.off", "Off");
    let body = view! {
        <div
            class="space-y-4"
            data-ladder-manage="settings"
            data-say-save=t.s("ladder.settings.saveFailed", "Save failed")
            data-say-search=t.s("ladder.settings.updateSearchFailed", "Could not update saved search")
            data-say-delete=t.s("ladder.settings.deleteSearchFailed", "Could not delete saved search")
        >
            {error_line()}
            <div class="grid gap-4 md:grid-cols-2">
                <section class=SECTION aria-labelledby="rl-set-relevance">
                    <h2 id="rl-set-relevance" class="site-section-label">{t.s("ladder.settings.relevance", "Relevance")}</h2>
                    <label class=FIELD for="rl-threshold">
                        <span class=LABEL>
                            {t.s("ladder.settings.threshold", "Alert threshold")}
                            " · "
                            <span class="rl-mono" data-shown="">{threshold}</span>
                        </span>
                        <input
                            id="rl-threshold"
                            type="range"
                            class="accent-site-accent"
                            min="0"
                            max="100"
                            value=threshold.to_string()
                            data-pref="relevanceThreshold"
                            data-k="rl-threshold"
                        />
                    </label>
                    <label class=FIELD for="rl-cities">
                        <span class=LABEL>{t.s("ladder.settings.cities", "Preferred cities (comma-separated)")}</span>
                        <input id="rl-cities" type="text" data-slot="lx-input" class="lx-field" value=cities data-blur="preferredCities" data-k="rl-cities" />
                    </label>
                    <fieldset class=FIELD>
                        <legend class=[LABEL, " mb-2"].concat()>{t.s("ladder.settings.programTypes", "Program types")}</legend>
                        <div class="flex flex-wrap gap-2">{programs.into_iter().collect_view()}</div>
                    </fieldset>
                    <label class=FIELD for="rl-timezone">
                        <span class=LABEL>{t.s("ladder.settings.timezone", "Timezone")}</span>
                        <input id="rl-timezone" type="text" data-slot="lx-input" class="lx-field" value=zone placeholder="America/New_York" data-blur="timezone" data-k="rl-timezone" />
                    </label>
                    <div class="grid grid-cols-2 gap-3">
                        {hours("rl-quiet-start", "quietHoursStart", t.s("ladder.settings.quietStart", "Quiet hours start"), off, prefs.quiet_hours_start)}
                        {hours("rl-quiet-end", "quietHoursEnd", t.s("ladder.settings.quietEnd", "Quiet hours end"), off, prefs.quiet_hours_end)}
                    </div>
                    <label class=FIELD for="rl-resume-threshold">
                        <span class=LABEL>{t.s("ladder.settings.resumeMatch", "Minimum resume match (optional)")}</span>
                        <input
                            id="rl-resume-threshold"
                            type="number"
                            min="0"
                            max="100"
                            data-slot="lx-input"
                            class="lx-field"
                            value=prefs.resume_match_threshold.map(|n| n.to_string()).unwrap_or_default()
                            placeholder=t.s("ladder.settings.anyMatch", "Any match")
                            data-blur="resumeMatchThreshold"
                            data-k="rl-resume-threshold"
                        />
                    </label>
                </section>
                <section class=[SECTION, " self-start"].concat() aria-labelledby="rl-set-alerts">
                    <h2 id="rl-set-alerts" class="site-section-label">{t.s("ladder.settings.alerts", "Alerts")}</h2>
                    <fieldset class=FIELD>
                        <legend class=[LABEL, " mb-2"].concat()>{t.s("ladder.settings.digest", "Digest")}</legend>
                        <div class="flex flex-wrap gap-2">{digests.into_iter().collect_view()}</div>
                    </fieldset>
                    <fieldset class=FIELD>
                        <legend class=[LABEL, " mb-2"].concat()>{t.s("ladder.settings.channels", "Channels")}</legend>
                        <div class="flex flex-wrap gap-2">{channels.into_iter().collect_view()}</div>
                    </fieldset>
                    <p class=HINT>{t.s("ladder.settings.discordNote", "Discord alerts use the Discord account linked to your RMH Studios sign-in; arbitrary user IDs are never messaged.")}</p>
                    <p class=HINT>{t.s("ladder.settings.boostNote", "Use boost keywords below to prioritize companies, skills, and role families.")}</p>
                    <div class="flex flex-col gap-2 border-t border-site-border pt-4">
                        <div class="flex items-center justify-between gap-3">
                            <span id="rl-calendar-label" class="text-sm font-medium text-site-text">{calendar.s("setting.label", "Show on my calendar")}</span>
                            {switch(prefs.calendar_in_feed == Some(true), "calendar", "calendar".into(), None, Some("rl-calendar-label"))}
                        </div>
                        <p id="rl-calendar-hint" class="text-sm text-site-text-muted">
                            {calendar.s("setting.hint", "Adds your interviews, follow-up dates and application deadlines to your week on the calendar and to your private calendar feed. Notes, contacts and pay are never included.")}
                            " "
                            <a href="/calendar" class="underline">{calendar.s("setting.link", "Open the calendar")}</a>
                        </p>
                    </div>
                </section>
                <section class=[SECTION, " md:col-span-2"].concat() aria-labelledby="rl-set-keywords">
                    <h2 id="rl-set-keywords" class="site-section-label">{t.s("ladder.settings.keywords", "Keywords")}</h2>
                    <div class="flex flex-wrap items-center gap-2">
                        <input
                            type="text"
                            data-slot="lx-input"
                            class="lx-field w-full sm:w-64"
                            aria-label=t.s("ladder.settings.newKeyword", "New keyword")
                            placeholder=t.s("ladder.settings.keywordPlaceholder", "e.g. equity research")
                            data-keep="keyword"
                            data-k="keyword"
                        />
                        <span class="lx-select" data-size="default">
                            <select data-slot="lx-select" class="lx-field lx-select__control" aria-label=t.s("ladder.settings.keywordType", "Keyword type") data-keep="type" data-k="type">
                                <option value="boost">{t.s("ladder.settings.boost", "boost")}</option>
                                <option value="block">{t.s("ladder.settings.block", "block")}</option>
                            </select>
                            {chevron()}
                        </span>
                        <input
                            type="number"
                            data-slot="lx-input"
                            class="lx-field w-24"
                            aria-label=t.s("ladder.settings.keywordWeight", "Keyword weight")
                            min="0"
                            max="50"
                            value="10"
                            data-keep="weight"
                            data-k="weight"
                        />
                        <button type="button" data-slot="lx-button" data-variant="default" data-size="default" class="lx-btn" data-act="add-keyword" data-k="add-keyword">
                            <span class="contents">{t.s("ladder.settings.add", "Add")}</span>
                        </button>
                    </div>
                    <div class="flex flex-wrap items-center gap-2">
                        {keywords}
                        {none.then(|| view! { <p class=HINT>{t.s("ladder.settings.noKeywords", "No keywords yet. Boosts raise a match's score; blocks hide it.")}</p> })}
                    </div>
                </section>
                <section class=[SECTION, " md:col-span-2"].concat() aria-labelledby="rl-set-watchlist">
                    <h2 id="rl-set-watchlist" class="site-section-label">{t.s("ladder.settings.watchlist", "Company watchlist")}</h2>
                    <p class=HINT>{t.s("ladder.settings.watchlistNote", "Watchlisted companies receive a ranking boost in your job feed.")}</p>
                    <div class="flex flex-wrap items-center gap-2">
                        <span class="lx-select" data-size="default">
                            <select data-slot="lx-select" class="lx-field lx-select__control" aria-label=t.s("ladder.settings.chooseCompany", "Choose a company to watch") data-choice="" data-keep="choice" data-k="choice">
                                <option value="">{t.s("ladder.settings.chooseCompanyOption", "Choose a company…")}</option>
                                {choices}
                            </select>
                            {chevron()}
                        </span>
                        <button type="button" data-slot="lx-button" data-variant="default" data-size="default" class="lx-btn" disabled="" data-act="watch" data-k="watch">
                            <span class="contents">{t.s("ladder.settings.watch", "Watch")}</span>
                        </button>
                    </div>
                    <div class="flex flex-wrap items-center gap-2">{watching}</div>
                </section>
                <section class=[SECTION, " md:col-span-2"].concat() aria-labelledby="rl-set-searches">
                    <h2 id="rl-set-searches" class="site-section-label">{t.s("ladder.settings.savedSearches", "Saved searches")}</h2>
                    {searches}
                </section>
            </div>
        </div>
    };
    super::page(address, "Settings", body)
}
