//! A community's mod tools (`ModPanel.tsx`), a tab for its moderators: `?tab=mod&sub=`. The server draws the open tool;
//! what it does is in `browser/community_mod`, which draws the parts marked `data-live` again after a change.

mod insights;
mod log;
mod people;
mod queue;
mod schedule;
mod setup;

use leptos::prelude::*;
use serde::de::DeserializeOwned;

use super::Answers;
use super::community::{Ctx, FIRST};
use crate::address::{Address, segment};
use crate::dates::{Day, Moment};
use crate::i18n::use_t;
use crate::link::localized;
use crate::ui::button::{Size, Variant};
use crate::ui::{EmptyState, PageTabs, Tab};

/// The tools, in `ModPanel.tsx`'s order, with the namespace, key and English of each tab. The last two are a private
/// community's.
const SUBS: [(&str, &str, &str, &str); 15] = [
    ("queue", "f-communities-plus", "mod-queue", "Queue"),
    ("log", "community-modlog", "mod-tab", "Log"),
    ("bans", "community-bans", "mod-tab", "Bans"),
    ("insights", "community-insights", "mod-tab", "Insights"),
    ("automod", "f-communities-plus", "mod-automod", "AutoMod"),
    ("flairs", "f-communities-plus", "mod-flairs", "Flairs"),
    ("rules", "community-rules", "mod-tab", "Rules"),
    ("recurring", "recurring-threads", "tab", "Recurring"),
    ("read-alongs", "read-alongs", "tab", "Read-alongs"),
    ("settings", "f-communities-plus", "mod-settings", "Posting rules"),
    ("onboarding", "f-communities-plus", "mod-onboarding", "Onboarding"),
    ("related", "f-communities-plus", "mod-related", "Related"),
    ("requests", "f-communities-plus", "mod-requests", "Requests"),
    ("invites", "f-communities-plus", "mod-invites", "Invites"),
    ("", "", "", ""),
];

fn sub(address: &Address) -> &'static str {
    let asked = address.query("sub").unwrap_or_default();
    SUBS.into_iter().map(|s| s.0).find(|id| *id == asked && !id.is_empty()).unwrap_or("queue")
}

/// What the open sub-tab is drawn from.  The answers start at `community::FIRST`.
pub(super) fn asks(address: &Address) -> Vec<String> {
    let base = ["/api/communities/", &segment(address.param("slug"))].concat();
    let of = |rest: &str| [base.as_str(), rest].concat();
    let with = |name: &str| address.query(name).map(|value| [name, "=", &segment(value)].concat()).unwrap_or_default();
    match sub(address) {
        "queue" => {
            let view = if address.query("view") == Some("log") { "log" } else { "pending" };
            vec![of(&["/modqueue?view=", view].concat()), of("/macros")]
        }
        "log" => {
            let mut path = of("/modlog?scope=full");
            for name in ["group", "actor", "cursor"] {
                let given = with(name);
                if !given.is_empty() {
                    path.push('&');
                    path.push_str(&given);
                }
            }
            vec![path]
        }
        "bans" => {
            let status = if address.query("segment") == Some("past") { "past" } else { "active" };
            vec![of(&["/bans?status=", status].concat())]
        }
        "insights" => {
            let mut path = of(&["/insights?range=", insights::range(address)].concat());
            let zone = with("tz");
            if !zone.is_empty() {
                path.push('&');
                path.push_str(&zone);
            }
            vec![path]
        }
        "automod" => vec![of("/automod")],
        "recurring" => vec![of("/recurring")],
        "read-alongs" => vec![of("/read-alongs")],
        "settings" => vec![of("/handover")],
        "onboarding" => vec![of("/onboarding")],
        "requests" => vec![of("/join-requests")],
        "invites" => vec![of("/invites")],
        _ => Vec::new(),
    }
}

/// An answer of the open tool, or none when it failed: a tool says so itself, as its React panel does.
fn answer<T: DeserializeOwned>(answers: &Answers, at: usize) -> Option<T> {
    answers.found(FIRST + at)
}

/// What a tool is told about where it is.
struct Here<'a> {
    ctx: &'a Ctx,
    address: &'a Address,
    /// `/c/<slug>?tab=mod&sub=<sub>`.
    url: String,
}

impl Here<'_> {
    /// This tool at another of its views: a link within the page.
    fn view(&self, more: &str) -> String {
        localized(&[&self.url, more, "#mod"].concat())
    }
}

fn url_of(slug: &str, sub: &str) -> String {
    ["/c/", &segment(slug), "?tab=mod&sub=", sub].concat()
}

pub(super) fn panel(ctx: &Ctx, address: &Address, answers: &Answers) -> Option<AnyView> {
    let sub = sub(address);
    let here = Here { ctx, address, url: url_of(&ctx.slug, sub) };
    let private = ctx.is_private;
    let tabs: Vec<Tab> = SUBS
        .into_iter()
        .filter(|(id, ..)| !id.is_empty() && (private || !matches!(*id, "requests" | "invites")))
        .map(|(id, namespace, key, english)| Tab {
            label: use_t(namespace).s(key, english).to_owned(),
            to: [&url_of(&ctx.slug, id), "#mod"].concat(),
            current: id == sub,
        })
        .collect();
    let tool = match sub {
        "queue" => queue::queue(&here, answers),
        "log" => log::log(&here, answers),
        "bans" => people::bans(&here, answers),
        "insights" => insights::insights(&here, answers),
        "automod" => setup::automod(&here, answers),
        "flairs" => setup::flairs(&here),
        "rules" => setup::rules(&here),
        "recurring" => schedule::recurring(&here, answers),
        "read-alongs" => schedule::read_alongs(&here, answers),
        "settings" => setup::settings(&here, answers),
        "onboarding" => setup::onboarding(&here, answers),
        "related" => setup::related(&here),
        "requests" if private => people::requests(&here, answers),
        "invites" if private => people::invites(&here, answers),
        _ => ().into_any(),
    };
    let label = use_t("f-communities-plus").s("mod-tools", "Mod tools");
    Some(
        view! {
            <section id="mod" class="md" data-community-mod="" data-slug=ctx.slug.clone() data-sub=sub aria-label=label>
                <div class="md-tabs">
                    <PageTabs label=label tabs=tabs />
                </div>
                <div class="md-tool">{tool}</div>
            </section>
        }
        .into_any(),
    )
}

/* ── What the tools are made of ──────────────────────────────────────────── */

/// A button the behaviour knows by `data-act`.
fn button(variant: Variant, size: Size, act: &'static str, label: &str) -> AnyView {
    let label = label.to_owned();
    view! {
        <button
            type="button"
            data-slot="button"
            data-variant=variant.name()
            data-size=size.name()
            class=variant.class(size)
            data-act=act
        >
            {label}
        </button>
    }
    .into_any()
}

/// A form's own button.
fn submit(variant: Variant, label: &str, off: bool) -> AnyView {
    let label = label.to_owned();
    view! {
        <button
            type="submit"
            data-slot="button"
            data-variant=variant.name()
            data-size="sm"
            class=variant.class(Size::Sm)
            disabled=off
        >
            {label}
        </button>
    }
    .into_any()
}

fn link_button(to: String, current: bool, label: &str) -> AnyView {
    let label = label.to_owned();
    view! {
        <a class="md-seg" href=to aria-current=current.then_some("true")>
            {label}
        </a>
    }
    .into_any()
}

/// A switch with its name and what it does.
fn switch(name: &'static str, on: bool, title: &str, note: Option<&str>) -> AnyView {
    let id = ["md-", name].concat();
    let title = title.to_owned();
    let note = note.map(str::to_owned);
    view! {
        <div class="md-switch">
            <span>
                <span id=id.clone() class="md-switch__title">{title}</span>
                {note.map(|note| view! { <span class="t-meta">{note}</span> })}
            </span>
            <button
                type="button"
                role="switch"
                aria-checked=on.to_string()
                aria-labelledby=id
                data-slot="switch"
                data-switch=name
                class=crate::ui::history::switch_class(on)
            >
                <span aria-hidden="true" class=crate::ui::history::thumb_class(on)></span>
            </button>
        </div>
    }
    .into_any()
}

/// Nothing in a list.
fn nothing(title: &str, description: Option<&str>) -> AnyView {
    match description {
        Some(text) => view! { <EmptyState title=title.to_owned() description=text.to_owned() /> }.into_any(),
        None => view! { <EmptyState title=title.to_owned() /> }.into_any(),
    }
}

fn failed(words: &str) -> AnyView {
    let words = words.to_owned();
    view! { <p class="md-failed" role="alert">{words}</p> }.into_any()
}

fn said(words: &str) -> AnyView {
    let words = words.to_owned();
    view! { <p class="t-meta">{words}</p> }.into_any()
}

/// The text each side of `mark`: what goes there is drawn as an element.
fn around(text: &str, mark: &str) -> (String, String) {
    match text.split_once(mark) {
        Some((before, after)) => (before.to_owned(), after.to_owned()),
        None => (text.to_owned(), String::new()),
    }
}

/// A moment the browser writes where the reader is: `date` or `datetime`.
fn moment(iso: &str, kind: &'static str) -> AnyView {
    let day = Moment::read(iso).map_or_else(String::new, |at| at.day(Day::Medium));
    view! { <time datetime=iso.to_owned() data-at=kind>{day}</time> }.into_any()
}

/// A sentence with a moment in it.
fn dated(sentence: &str, mark: &str, iso: &str, kind: &'static str) -> AnyView {
    let (before, after) = around(sentence, mark);
    view! { {before} {moment(iso, kind)} {after} }.into_any()
}

/// A number with its thousands apart.
fn grouped(n: i64) -> String {
    let digits = n.unsigned_abs().to_string();
    let mut out = if n < 0 { "-".to_owned() } else { String::new() };
    for (at, digit) in digits.chars().enumerate() {
        if at > 0 && (digits.len() - at).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_and_sentences_are_cut_where_they_should_be() {
        assert_eq!(grouped(1_234_567), "1,234,567");
        assert_eq!(grouped(-1000), "-1,000");
        assert_eq!(around("Ends {{date}}.", "{{date}}"), ("Ends ".to_owned(), ".".to_owned()));
    }

    #[test]
    fn a_tool_that_is_not_one_opens_the_queue() {
        let address = |query| Address::matched("/c/:slug", "/c/a", Some(query)).unwrap();
        assert_eq!(sub(&address("tab=mod&sub=nothing")), "queue");
        assert_eq!(asks(&address("tab=mod&sub=flairs")), Vec::<String>::new());
    }
}
