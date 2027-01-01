//! /admin/industrial-messiah (`industrial-messiah.tsx`, `components/admin/game-reports/`): the game's crash reports,
//! grouped, with the newest report of each. The version is a filter in the address (`?version=`).
//!
//! References (SR1; ideas only, SR2): the desk's own client errors (`insights.rs`).

use leptos::prelude::*;
use serde::Deserialize;
use serde_json::json;

use super::super::{Answers, Drawn};
use super::desk::{self, Act, Frame, Tone};
use crate::address::Address;
use crate::i18n::use_t;

const HERE: &str = "/admin/industrial-messiah";

#[derive(Deserialize)]
struct Reports {
    versions: Vec<String>,
    groups: Vec<Group>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Group {
    id: String,
    kind: String,
    message: String,
    top_frame: String,
    count: u64,
    version_counts: Vec<(String, u64)>,
    first_seen_at: String,
    last_seen_at: String,
    first_version: String,
    last_version: String,
    resolved: bool,
    regressed: bool,
    sample: Sample,
}

#[derive(Deserialize)]
struct Sample {
    version: String,
    commit: String,
    os: String,
    processor: String,
    graphics: String,
    driver: String,
    preset: String,
    seconds: u64,
    errors: Vec<Error>,
}

#[derive(Deserialize)]
struct Error {
    text: String,
    at: Vec<String>,
}

/// The `?version=` asked for, if it is one.
fn version_of(address: &Address) -> Option<&str> {
    let version = address.query("version")?;
    let parts: Vec<&str> = version.split('.').collect();
    let number = |p: &&str| (1..=3).contains(&p.len()) && p.bytes().all(|b| b.is_ascii_digit());
    (parts.len() == 3 && parts.iter().all(number)).then_some(version)
}

fn asked(path: &str, address: &Address) -> String {
    match version_of(address) {
        Some(version) => [path, "?version=", version].concat(),
        None => path.to_owned(),
    }
}

pub(in super::super) fn member_asks(address: &Address) -> Vec<String> {
    desk::asks([asked("/api/admin/game-reports", address)])
}

/// The version filter, over the versions there are.
fn filter(address: &Address, versions: &[String]) -> AnyView {
    let t = use_t("f-ops");
    let all = (String::new(), t.s("gr-all-versions", "All versions").to_owned());
    let options = std::iter::once(all).chain(versions.iter().map(|v| (v.clone(), v.clone()))).collect();
    let current = version_of(address).unwrap_or_default();
    desk::filters(
        HERE,
        Vec::new(),
        desk::field(t.s("gr-version", "Version"), desk::select("version", current, options)),
    )
}

fn crashes(address: &Address, answers: &Answers) -> AnyView {
    let t = use_t("f-ops");
    let Some(of) = answers.found::<Reports>(1) else { return desk::trouble() };
    let filter = filter(address, &of.versions);
    if of.groups.is_empty() {
        let none = desk::empty(t.s("gr-no-crashes", "No reports from the game yet."));
        return view! { {filter} {none} }.into_any();
    }
    let rows = of.groups.into_iter().map(group).collect_view();
    view! { {filter} <ul class="dk-rows">{rows}</ul> }.into_any()
}

fn group(g: Group) -> impl IntoView {
    let t = use_t("f-ops");
    let seen = t.with(
        "gr-seen",
        "First seen {{first}} in {{firstVersion}}, last seen {{last}} in {{lastVersion}}",
        &[
            ("first", &g.first_seen_at.get(..10).unwrap_or_default()),
            ("firstVersion", &g.first_version),
            ("last", &g.last_seen_at.get(..16).unwrap_or_default().replace('T', " ")),
            ("lastVersion", &g.last_version),
        ],
    );
    let by_version = g.version_counts.iter().map(|(v, n)| format!("{v} × {n}")).collect::<Vec<_>>().join(" · ");
    let kind = if g.kind == "broke" { t.s("gr-broke", "Broke off") } else { t.s("gr-error", "Error") };
    let message =
        if g.message.is_empty() { t.s("gr-no-message", "No error was logged.").to_owned() } else { g.message };
    let toggle = if g.resolved { t.s("errors-reopen", "Reopen") } else { t.s("errors-resolve", "Mark resolved") };
    view! {
        <li>
            <div class="dk-rows__what">
                <p class="dk-line">
                    {g.regressed.then(|| desk::badge(t.s("errors-regressed", "Regressed"), Tone::Bad))}
                    {g.resolved.then(|| desk::badge(t.s("errors-resolved", "Resolved"), Tone::Good))}
                    {desk::badge(kind, Tone::Plain)}
                    <b>{t.count("gr-count", "{{count}} report", "{{count}} reports", g.count as usize).into_owned()}</b>
                </p>
                <p dir="auto"><code>{message}</code></p>
                <p class="dk-note" dir="ltr"><code>{g.top_frame}</code></p>
                <p class="dk-note">{seen.into_owned()}</p>
                <p class="dk-note" dir="ltr">{by_version}</p>
                {sample(g.sample)}
            </div>
            <div class="dk-rows__do">
                {Act::new(toggle, "PATCH", "/api/admin/game-reports").body(json!({ "id": g.id, "resolved": !g.resolved })).view()}
            </div>
        </li>
    }
}

fn sample(s: Sample) -> impl IntoView {
    let t = use_t("f-ops");
    let facts = [s.version, s.commit, s.os, s.processor, s.graphics, s.driver, s.preset]
        .into_iter()
        .filter(|fact| !fact.is_empty())
        .collect::<Vec<_>>()
        .join(" · ");
    let ran = t.with("gr-ran", "Ran for {{seconds}} s", &[("seconds", &s.seconds)]).into_owned();
    let errors = s
        .errors
        .into_iter()
        .map(|e| {
            let frames = e.at.into_iter().map(|frame| view! { <li><code>{frame}</code></li> }).collect_view();
            view! { <p><code>{e.text}</code></p> <ol class="dk-note">{frames}</ol> }
        })
        .collect_view();
    view! {
        <details>
            <summary>{t.s("gr-sample", "Newest report")}</summary>
            <div dir="ltr">
                <p class="dk-note">{facts}</p>
                <p class="dk-note">{ran}</p>
                {errors}
            </div>
        </details>
    }
}

pub(in super::super) fn draw(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("f-ops");
    let frame = Frame::of(HERE).title(t.s("gr-title", "Industrial Messiah"));
    desk::page(address, answers, frame, crashes(address, answers))
}
