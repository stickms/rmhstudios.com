//! /rmhladder/companies (`app/routes/rmhladder/companies.tsx`), for staff. The whole catalog comes back from the
//! endpoint; `?shown=` is how many rows are drawn, which only the page's own script asks for.

use std::collections::HashMap;

use leptos::prelude::*;
use serde::Deserialize;
use site_ui::address::{Address, segment};
use site_ui::i18n::use_t;
use site_ui::icons::{Icon, icon};
use site_ui::pages::{Answers, Drawn};

use super::kit::{badge, error_line, said, switch};

const PLATFORMS: [&str; 6] = ["greenhouse", "lever", "ashby", "smartrecruiters", "workday", "manual"];
const CHUNK: usize = 25;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Loaded {
    companies: Vec<Company>,
    watchlist_company_ids: Vec<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Company {
    id: String,
    name: String,
    industry: Option<String>,
    priority_level: i64,
    enabled: bool,
    #[serde(default)]
    active_job_count: i64,
    #[serde(default)]
    sources: Vec<Source>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Source {
    platform: String,
    status: String,
    slug: Option<String>,
    url: Option<String>,
    last_success_at: Option<String>,
}

pub fn asks(address: &Address) -> Vec<String> {
    let q = address.query("q").map(|q| ["?q=", &segment(q)].concat()).unwrap_or_default();
    vec![["/api/rmhladder/companies", &q].concat()]
}

pub fn draw(address: &Address, answers: &Answers) -> Option<Drawn> {
    super::signed_in(true)?;
    let data: Loaded = answers.found(0)?;
    let t = use_t("site");
    let shown = address.query("shown").and_then(|n| n.parse().ok()).unwrap_or(CHUNK).max(CHUNK);
    let total = data.companies.len();
    let q = address.query("q").unwrap_or_default().to_owned();
    let search = t.s("ladder.companies.search", "Search companies");
    let (company, priority, sources_word, jobs, enabled_word, watch, details) = (
        t.s("ladder.companies.company", "Company"),
        t.s("ladder.companies.priority", "Priority"),
        t.s("ladder.companies.sources", "Sources"),
        t.s("ladder.companies.activeJobs", "Active jobs"),
        t.s("ladder.companies.enabled", "Enabled"),
        t.s("ladder.companies.watch", "Watch"),
        t.s("ladder.companies.details", "Details"),
    );
    let mut folded = Vec::new();
    let rows = data
        .companies
        .into_iter()
        .take(shown)
        .map(|c| {
            let watched = data.watchlist_company_ids.contains(&c.id);
            let by_platform: HashMap<&str, &str> =
                c.sources.iter().map(|s| (s.platform.as_str(), s.status.as_str())).collect();
            let dots = PLATFORMS
                .map(|p| {
                    let status = by_platform.get(p).copied();
                    let label = format!("{p}: {}", status.unwrap_or("none"));
                    let variant = match status {
                        Some("active") => "success",
                        Some("error" | "blocked") => "danger",
                        _ => "default",
                    };
                    badge(variant, Some(label.clone()), label)
                })
                .into_iter()
                .collect_view();
            let detail = c
                .sources
                .iter()
                .map(|s| {
                    let at = s.slug.clone().or_else(|| s.url.clone()).unwrap_or_else(|| "—".into());
                    let ok = match &s.last_success_at {
                        Some(last) => said(t.s("ladder.companies.okAgo", "ok {{ago}}"), Some(last)).into_any(),
                        None => t.s("ladder.companies.neverSucceeded", "never succeeded").into_any(),
                    };
                    view! {
                        <li class="rl-mono">
                            {s.platform.clone()} " · " {at} " · " {badge("default", None, s.status.clone())} " · " {ok}
                        </li>
                    }
                })
                .collect_view();
            let none = c.sources.is_empty().then(|| {
                view! { <li class="rl-mono">{t.s("ladder.companies.noSources", "No sources configured.")}</li> }
            });
            folded.push(view! {
                <template data-detail=c.id.clone()>
                    <tr class="rl-source-detail">
                        <td colspan="7">
                            <ul>{none} {detail}</ul>
                        </td>
                    </tr>
                </template>
            });
            let name = c.name.clone();
            let level = c.priority_level;
            let toggle = if c.enabled {
                t.with("ladder.companies.disable", "Disable {{name}}", &[("name", &name)])
            } else {
                t.with("ladder.companies.enable", "Enable {{name}}", &[("name", &name)])
            };
            let star = if watched {
                t.with("ladder.companies.unwatch", "Remove {{name}} from watchlist", &[("name", &name)])
            } else {
                t.with("ladder.companies.addWatch", "Add {{name}} to watchlist", &[("name", &name)])
            };
            let step = |to: i64, label: &'static str, glyph: Icon, key: &'static str| {
                view! {
                    <button type="button" data-slot="lx-button" data-variant="default" data-size="icon-sm" class="lx-btn" aria-label=label disabled=!(1..=5).contains(&to) data-act="priority" data-value=c.id.clone() data-to=to.to_string() data-k=[key, &c.id].concat()>
                        {icon(glyph, "")}
                    </button>
                }
            };
            view! {
                <tr>
                    <td data-label=company>
                        <div class="rl-company-cell">
                            <span class="font-medium">{name.clone()}</span>
                            <span class="text-xs text-site-text-muted">{c.industry.clone()}</span>
                        </div>
                    </td>
                    <td data-label=priority>
                        <div class="rl-priority-stepper" role="group" aria-label=t.with("ladder.companies.priorityFor", "Priority for {{name}}", &[("name", &name)])>
                            {step(level - 1, t.s("ladder.companies.higherPriority", "Higher priority"), Icon::Minus, "up:")}
                            <span class="rl-mono min-w-4 text-center">{level}</span>
                            {step(level + 1, t.s("ladder.companies.lowerPriority", "Lower priority"), Icon::Plus, "down:")}
                        </div>
                    </td>
                    <td data-label=sources_word>
                        <div class="rl-source-dots">{dots}</div>
                    </td>
                    <td class="rl-mono" data-label=jobs>{c.active_job_count}</td>
                    <td data-label=enabled_word>
                        {switch(c.enabled, "enabled", ["enabled:", &c.id].concat(), Some(toggle.into_owned()), None)}
                    </td>
                    <td data-label=watch>
                        <button type="button" data-slot="lx-button" data-variant="ghost" data-size="icon-sm" class="lx-btn" aria-pressed=if watched { "true" } else { "false" } aria-label=star data-act="star" data-value=c.id.clone() data-k=["star:", &c.id].concat()>
                            {icon(Icon::Star, if watched { "fill-site-accent text-site-accent" } else { "text-site-text-muted" })}
                        </button>
                    </td>
                    <td data-label=details>
                        <button type="button" data-slot="lx-button" data-variant="default" data-size="sm" class="lx-btn" aria-expanded="false" data-act="expand" data-value=c.id.clone() data-hide=t.s("ladder.companies.hide", "Hide") data-show=sources_word data-k=["expand:", &c.id].concat()>
                            <span class="contents">{sources_word}</span>
                        </button>
                    </td>
                </tr>
            }
        })
        .collect_view();
    let more = (total > shown).then(|| {
        let left = total - shown;
        let label = t.with(
            "ladder.companies.showMore",
            "Show more — {{remaining}} of {{total}} remaining",
            &[("remaining", &left), ("total", &total)],
        );
        view! {
            <button type="button" data-slot="lx-button" data-variant="default" data-size="default" class="lx-btn w-full" data-act="more" data-k="more">
                <span class="contents">{label}</span>
            </button>
        }
    });
    let body = view! {
        <div
            class="space-y-4"
            data-ladder-manage="companies"
            data-shown=shown.to_string()
            data-say-priority=t.s("ladder.companies.priorityFailed", "Failed to update priority")
            data-say-enabled=t.s("ladder.companies.enabledFailed", "Failed to update enabled state")
            data-say-watch=t.s("ladder.companies.watchlistFailed", "Failed to update watchlist")
        >
            {error_line()}
            <div data-slot="page-controls" class="rl-filter-bar">
                <input type="search" data-slot="lx-input" class="lx-field sm:max-w-xs" placeholder=search aria-label=search value=q data-search="" data-k="q" />
                <span class="text-sm text-site-text-muted">{t.count("ladder.companies.count", "{{count}} company", "{{count}} companies", total)}</span>
            </div>
            <table class="rl-jobs-table rl-companies-table rounded-site">
                <thead>
                    <tr>
                        <th scope="col">{company}</th>
                        <th scope="col">{priority}</th>
                        <th scope="col">{sources_word}</th>
                        <th scope="col">{jobs}</th>
                        <th scope="col">{enabled_word}</th>
                        <th scope="col">{watch}</th>
                        <th scope="col">
                            <span class="rl-visually-hidden">{details}</span>
                        </th>
                    </tr>
                </thead>
                <tbody>{rows}</tbody>
            </table>
            {more}
            <div hidden="">{folded}</div>
        </div>
    };
    super::page(address, "Companies", body)
}
