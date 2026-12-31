//! /admin/flags (`flags.tsx`, `FlagTargeting.tsx`): the flags, each with its switch and its share of members.
//! `?open=key` shows that flag's lists, a check for one member (`&check=handle`) and its history (`&before=cursor`).

use leptos::prelude::*;
use serde::Deserialize;
use serde_json::json;

use super::super::{Answers, Drawn};
use super::desk::{self, Act, Frame, Tone};
use crate::address::{Address, href, segment};
use crate::i18n::use_t;
use crate::link::localized;

const API: &str = "/api/admin/flags";

#[derive(Deserialize)]
struct Flags {
    flags: Vec<Flag>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Flag {
    key: String,
    enabled: bool,
    rollout_percent: f64,
    #[serde(default)]
    description: String,
}

#[derive(Deserialize)]
struct Targeting {
    allow: Vec<Member>,
    deny: Vec<Member>,
    max: u64,
}

#[derive(Deserialize)]
struct Member {
    id: String,
    name: Option<String>,
    handle: Option<String>,
    image: Option<String>,
}

impl Member {
    fn said(&self) -> String {
        self.name.clone().or_else(|| self.handle.as_ref().map(|h| format!("@{h}"))).unwrap_or_else(|| self.id.clone())
    }
}

#[derive(Deserialize)]
struct Check {
    member: Member,
    reason: Reason,
}

#[derive(Deserialize)]
struct Reason {
    code: String,
    #[serde(default)]
    bucket: f64,
    #[serde(default)]
    percent: f64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct History {
    items: Vec<Event>,
    next_cursor: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Event {
    action: String,
    detail: Option<String>,
    created_at: String,
    admin: Member,
}

fn opened(address: &Address) -> Option<&str> {
    address.query("open").filter(|key| !key.is_empty())
}

fn checked(address: &Address) -> Option<String> {
    let handle = address.query("check")?.trim().trim_start_matches('@').to_lowercase();
    (!handle.is_empty()).then_some(handle)
}

/// Answers: 1 the flags; with a flag open, 2 its lists, 3 its history, 4 the check.
pub(in super::super) fn member_asks(address: &Address) -> Vec<String> {
    let mut asks = vec![API.to_owned()];
    if let Some(key) = opened(address) {
        let of = [API, "/", &segment(key)].concat();
        asks.push([&of, "/targeting"].concat());
        asks.push(href(&[&of, "/history"].concat(), &[("cursor", address.query("before"))]));
        if let Some(handle) = checked(address) {
            asks.push(href(&[&of, "/check"].concat(), &[("handle", Some(&handle))]));
        }
    }
    desk::asks(asks)
}

/// A pattern for the new key's field: the key's shape, and none that is taken (the save would overwrite it).
fn pattern(taken: &[Flag]) -> String {
    const SHAPE: &str = r"[a-z][a-z0-9_.\-]{1,63}";
    let taken: Vec<String> = taken.iter().map(|f| f.key.replace('.', r"\.")).collect();
    if taken.is_empty() { SHAPE.to_owned() } else { format!("(?!(?:{})$){SHAPE}", taken.join("|")) }
}

pub(in super::super) fn draw(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("admin");
    let flags = answers.found::<Flags>(1).map(|f| f.flags);
    let create = create(flags.as_deref().unwrap_or_default());
    let list = match flags {
        None => desk::trouble(),
        Some(flags) if flags.is_empty() => desk::empty(t.s("flags-empty", "No flags yet.")),
        Some(flags) => {
            let rows = flags.into_iter().map(|flag| row(address, answers, flag)).collect_view();
            view! { <ul class="dk-rows">{rows}</ul> }.into_any()
        }
    };
    let frame = Frame::of("/admin/flags").title(t.s("flags-title", "Feature flags"));
    desk::page(address, answers, frame, view! { {create} {list} })
}

fn create(taken: &[Flag]) -> AnyView {
    let t = use_t("admin");
    let key = t.s("flags-key-placeholder", "flag.key");
    let about = t.s("flags-description-placeholder", "What does it gate?");
    view! {
        <form class="dk-form" data-send="PUT" data-to=API>
            <div class="dk-form__row">
                <input
                    name="key"
                    data-flag-key=""
                    required=""
                    pattern=pattern(taken)
                    title=t.s(
                        "flags-key-invalid",
                        "Lowercase letters, digits, dots, dashes or underscores, starting with a letter.",
                    )
                    placeholder=key
                    aria-label=key
                    autocomplete="off"
                    autocapitalize="none"
                    spellcheck="false"
                />
                <input name="description" data-empty="" maxlength="280" placeholder=about aria-label=about />
            </div>
            <input type="hidden" name="enabled" data-as="bool" value="false" />
            <input type="hidden" name="rolloutPercent" data-as="number" value="100" />
            <button type="submit" class="dk-btn">{t.s("flags-create", "Create flag")}</button>
        </form>
    }
    .into_any()
}

fn row(address: &Address, answers: &Answers, flag: Flag) -> AnyView {
    let t = use_t("admin");
    let tg = use_t("flag-targeting");
    let open = opened(address) == Some(flag.key.as_str());
    let toggle = localized(&href("/admin/flags", &[("open", (!open).then_some(flag.key.as_str()))]));
    let delete = Act::new(t.s("flags-delete", "Delete"), "DELETE", API)
        .body(json!({ "key": flag.key }))
        .ask(
            t.s("flags-delete-title", "Delete this flag?"),
            t.s("flags-delete-description", "Anything that checks it will treat it as off."),
        )
        .yes(t.s("flags-delete", "Delete"))
        .danger()
        .view();
    let panel = open.then(|| targeting(address, answers, &flag.key));
    view! {
        <li>
            <div class="dk-rows__what">
                <p><code>{flag.key.clone()}</code></p>
                {(!flag.description.is_empty())
                    .then(|| view! { <p class="dk-note" dir="auto">{flag.description.clone()}</p> })}
            </div>
            <form class="rq-flag" data-send="PUT" data-to=API data-auto="">
                <input type="hidden" name="key" value=flag.key.clone() />
                <input type="hidden" name="description" data-empty="" value=flag.description.clone() />
                <label class="dk-check">
                    <span>{t.s("flags-rollout", "Rollout %")}</span>
                    <input
                        type="number"
                        name="rolloutPercent"
                        min="0"
                        max="100"
                        step="1"
                        required=""
                        value=desk::decimal(flag.rollout_percent)
                    />
                </label>
                <label class="dk-check">
                    <input type="checkbox" role="switch" name="enabled" checked=flag.enabled />
                    <span>{t.s("flags-enabled", "Enabled")}</span>
                </label>
            </form>
            <div class="dk-rows__do">
                <a class="dk-btn" href=toggle aria-expanded=open.to_string()>
                    {tg.s("toggle", "Targeting")}
                    <span aria-hidden="true">{if open { " ▾" } else { " ▸" }}</span>
                </a>
                {delete}
            </div>
            {panel}
        </li>
    }
    .into_any()
}

fn face(member: &Member) -> AnyView {
    desk::who(&desk::Who {
        id: Some(member.id.clone()),
        name: member.name.clone(),
        image: member.image.clone(),
        handle: member.handle.clone(),
        ..Default::default()
    })
}

fn targeting(address: &Address, answers: &Answers, key: &str) -> AnyView {
    let t = use_t("flag-targeting");
    let to = [API, "/", &segment(key), "/targeting"].concat();
    let lists = match answers.found::<Targeting>(2) {
        None => desk::empty(t.s("lists-failed", "Could not load the lists.")),
        Some(of) => {
            let allow = member_list(
                &to,
                "allow",
                t.s("allow-title", "Always on for"),
                t.s("allow-empty", "Nobody is named. The rollout decides."),
                t.s("list-allow", "always on"),
                &of.allow,
                of.max,
            );
            let deny = member_list(
                &to,
                "deny",
                t.s("deny-title", "Always off for"),
                t.s("deny-empty", "Nobody is named."),
                t.s("list-deny", "always off"),
                &of.deny,
                of.max,
            );
            view! { <div class="rq-pair">{allow} {deny}</div> }.into_any()
        }
    };
    view! {
        <div class="rq-panel">
            <p class="dk-note">
                {t.s("apply-note", "A change applies on this server at once and on the others within 15 seconds.")}
            </p>
            <datalist id="rq-people"></datalist>
            {lists}
            {check(address, answers, key)}
            {history(address, answers, key)}
        </div>
    }
    .into_any()
}

fn member_list(
    to: &str,
    list: &'static str,
    title: &'static str,
    none: &'static str,
    list_name: &'static str,
    members: &[Member],
    max: u64,
) -> AnyView {
    let t = use_t("flag-targeting");
    let rows = if members.is_empty() {
        view! { <p class="dk-note">{none}</p> }.into_any()
    } else {
        let rows = members
            .iter()
            .map(|m| {
                let name = m.handle.as_ref().map_or_else(|| m.said(), |h| format!("@{h}"));
                let label = t.with("remove", "Remove {{name}}", &[("name", &name)]).into_owned();
                view! {
                    <li>
                        <div class="dk-rows__what">{face(m)}</div>
                        {Act::new(label, "PUT", to)
                            .body(json!({ "list": list, "remove": [m.id] }))
                            .view()}
                    </li>
                }
            })
            .collect_view();
        view! { <ul class="dk-rows">{rows}</ul> }.into_any()
    };
    let field = t.with("add-field", "Add by handle to the {{list}} list", &[("list", &list_name)]).into_owned();
    let full = (members.len() as u64 >= max).then(|| {
        let said = t.with("add-full", "A list holds at most {{max}} members.", &[("max", &max)]).into_owned();
        view! { <p class="dk-note">{said}</p> }
    });
    view! {
        <section>
            <h3>{title}</h3>
            {rows}
            {full}
            <form class="rq-add" data-send="PUT" data-to=to.to_owned()>
                <input type="hidden" name="list" value=list />
                <input
                    name="add"
                    data-as="csv"
                    data-people=""
                    list="rq-people"
                    required=""
                    maxlength="21"
                    autocomplete="off"
                    autocapitalize="none"
                    spellcheck="false"
                    placeholder=t.s("add-label", "Add by handle")
                    aria-label=field
                />
                <button type="submit" class="dk-btn">{t.s("add", "Add")}</button>
            </form>
        </section>
    }
    .into_any()
}

fn reason(of: &Reason) -> String {
    let t = use_t("flag-targeting");
    let numbers = |key, english| {
        t.with(key, english, &[("bucket", &desk::decimal(of.bucket)), ("percent", &desk::decimal(of.percent))])
            .into_owned()
    };
    match of.code.as_str() {
        "allowed" => t.s("reason-allowed", "On: in the allow list").to_owned(),
        "denied" => t.s("reason-denied", "Off: in the deny list").to_owned(),
        "disabled" => t.s("reason-disabled", "Off: flag disabled").to_owned(),
        "missing" => t.s("reason-missing", "Off: no such flag").to_owned(),
        "full" => t.s("reason-full", "On: rolled out to everyone").to_owned(),
        "anonymous" => t.s("reason-anonymous", "Off: signed-out visitors only see a flag at 100%").to_owned(),
        "bucket" if of.bucket < of.percent => numbers("reason-bucket-on", "On: bucket {{bucket}} < {{percent}}%"),
        "bucket" => numbers("reason-bucket-off", "Off: bucket {{bucket}} is not below {{percent}}%"),
        other => other.to_owned(),
    }
}

fn check(address: &Address, answers: &Answers, key: &str) -> AnyView {
    let t = use_t("flag-targeting");
    let handle = checked(address);
    let result = handle.as_ref().map(|_| match answers.said::<Check>(4) {
        Some(super::super::Said::Found(found)) => view! {
            <p role="status">
                <b>{found.member.said()}</b> " " <span class="dk-note">{reason(&found.reason)}</span>
            </p>
        }
        .into_any(),
        Some(super::super::Said::Missing) => {
            view! { <p role="status" class="dk-note">{t.s("check-not-found", "No member has that handle.")}</p> }
                .into_any()
        }
        None => view! { <p role="alert">{t.s("check-failed", "Could not check the flag.")}</p> }.into_any(),
    });
    let to = localized("/admin/flags");
    view! {
        <section>
            <h3>{t.s("check-title", "Check a member")}</h3>
            <form class="rq-add" method="get" action=to>
                <input type="hidden" name="open" value=key.to_owned() />
                <input
                    name="check"
                    required=""
                    maxlength="21"
                    value=handle.clone().unwrap_or_default()
                    data-people=""
                    list="rq-people"
                    autocomplete="off"
                    autocapitalize="none"
                    spellcheck="false"
                    placeholder=t.s("check-placeholder", "Handle")
                    aria-label=t.s("check-field", "Handle of the member to check")
                />
                <button type="submit" class="dk-btn">{t.s("check", "Check")}</button>
            </form>
            {result}
        </section>
    }
    .into_any()
}

fn history(address: &Address, answers: &Answers, key: &str) -> AnyView {
    let t = use_t("flag-targeting");
    let body = match answers.found::<History>(3) {
        None => desk::empty(t.s("history-failed", "Could not load the history.")),
        Some(of) if of.items.is_empty() => desk::empty(t.s("history-empty", "No changes recorded yet.")),
        Some(of) => {
            let rows = of
                .items
                .iter()
                .map(|item| {
                    let action = match item.action.as_str() {
                        "flag.upsert" => t.s("action-upsert", "Changed the flag").to_owned(),
                        "flag.delete" => t.s("action-delete", "Deleted the flag").to_owned(),
                        "flag.targeting" => t.s("action-targeting", "Changed the lists").to_owned(),
                        other => other.to_owned(),
                    };
                    view! {
                        <li>
                            <div class="dk-rows__what">
                                <p>{desk::badge(action, Tone::Plain)} " " {item.detail.clone()}</p>
                                <p class="dk-note">{item.admin.said()} " · " {desk::when(&item.created_at)}</p>
                            </div>
                        </li>
                    }
                })
                .collect_view();
            let older = of.next_cursor.map(|cursor| {
                let to = localized(&href("/admin/flags", &[("open", Some(key)), ("before", Some(&cursor))]));
                view! { <a class="dk-btn" href=to>{t.s("history-more", "Show older")}</a> }
            });
            view! { <ul class="dk-rows">{rows}</ul> {older} }.into_any()
        }
    };
    let newest = address.query("before").map(|_| {
        let to = localized(&href("/admin/flags", &[("open", Some(key))]));
        view! { <a class="dk-btn dk-btn--quiet" href=to>{use_t("admin").s("desk-newest", "Newest first")}</a> }
    });
    view! { <section><h3>{t.s("history-title", "History")}</h3>{newest}{body}</section> }.into_any()
}
