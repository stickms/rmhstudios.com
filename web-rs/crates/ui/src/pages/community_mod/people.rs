//! Who is kept out (`ModBans.tsx`), who asks to come in (`ModRequests.tsx`) and the links that let them
//! (`ModInvites.tsx`).

use leptos::prelude::*;
use serde::Deserialize;

use super::{Here, answer, around, failed, link_button, nothing};
use crate::avatar::proxied;
use crate::dates::Moment;
use crate::i18n::use_t;
use crate::icons::{Icon, icon};
use crate::pages::Answers;
use crate::ui::RelativeTime;
use crate::ui::button::{Size, Variant};

#[derive(Deserialize, Default, Clone)]
#[serde(default)]
struct Who {
    id: String,
    name: Option<String>,
    handle: Option<String>,
    image: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Sanction {
    id: String,
    kind: String,
    ends_at: Option<String>,
    created_at: String,
    lifted_at: Option<String>,
    reason: Option<String>,
    rule_title: Option<String>,
    member: Option<Who>,
    moderator: Option<Who>,
}

#[derive(Deserialize)]
struct Sanctions {
    sanctions: Vec<Sanction>,
}

fn name_of(who: Option<&Who>) -> String {
    let t = use_t("community-bans");
    match who {
        Some(who) => who
            .name
            .clone()
            .or_else(|| who.handle.as_ref().map(|handle| ["@", handle].concat()))
            .unwrap_or_else(|| t.s("someone", "this member").to_owned()),
        None => t.s("deleted-member", "A deleted member").to_owned(),
    }
}

pub(super) fn bans(here: &Here, answers: &Answers) -> AnyView {
    let t = use_t("community-bans");
    let past = here.address.query("segment") == Some("past");
    let list = match answer::<Sanctions>(answers, 0) {
        None => failed(t.s("load-failed", "Could not load this list.")),
        Some(found) if found.sanctions.is_empty() => {
            let title = if past {
                t.s("empty-past", "Nothing lifted or expired yet")
            } else {
                t.s("empty-active", "No one is banned or timed out")
            };
            nothing(title, Some(t.s("empty-hint", "Use the menu on a member to time them out or ban them.")))
        }
        Some(found) => {
            let rows = found.sanctions.into_iter().map(|row| sanction(row, past)).collect_view();
            view! { <ul class="md-rows">{rows}</ul> }.into_any()
        }
    };
    view! {
        <div class="md-head">
            <nav class="md-segs" aria-label=t.s("segments-label", "Bans and timeouts")>
                {link_button(here.view(""), !past, t.s("segment-active", "Active"))}
                {link_button(here.view("&segment=past"), past, t.s("segment-past", "Lifted or expired"))}
            </nav>
        </div>
        <div data-live="bans">{list}</div>
    }
    .into_any()
}

fn sanction(row: Sanction, past: bool) -> AnyView {
    let t = use_t("community-bans");
    let notes = use_t("community-notes");
    let name = name_of(row.member.as_ref());
    let line = if row.kind == "ban" {
        t.with("row-ban", "{{name}} · banned", &[("name", &name)])
    } else {
        t.with("row-timeout", "{{name}} · timed out", &[("name", &name)])
    };
    let until = match (&row.lifted_at, &row.ends_at) {
        (Some(lifted), _) if past => super::dated(t.s("row-lifted", "Lifted {{date}}"), "{{date}}", lifted, "datetime"),
        (_, Some(ends)) => super::dated(t.s("row-ends", "Ends {{date}}"), "{{date}}", ends, "datetime"),
        _ => view! { {t.s("row-open", "Until a moderator lifts it")} }.into_any(),
    };
    let by = t.s("row-by", "by {{name}}, {{date}}").replace("{{name}}", &name_of(row.moderator.as_ref()));
    let by = super::dated(&by, "{{date}}", &row.created_at, "date");
    let rule = row.rule_title.filter(|r| !r.is_empty()).map(|title| {
        view! { <p class="t-meta">{t.with("row-rule", "Rule: {{title}}", &[("title", &title)]).into_owned()}</p> }
    });
    let member = row.member.clone();
    let notes_button = member.as_ref().map(|_| {
        view! {
            <button
                type="button"
                data-slot="button"
                data-variant="ghost"
                class=Variant::Ghost.class(Size::Sm)
                data-act="notes"
                aria-label=notes.with("notes-link-aria", "Notes about {{name}}", &[("name", &name)]).into_owned()
            >
                {notes.s("notes-link", "Notes")}
            </button>
        }
    });
    let lift = (!past).then(|| {
        view! {
            <button
                type="button"
                data-slot="button"
                data-variant="ghost"
                class=Variant::Ghost.class(Size::Sm)
                data-act="lift"
                data-ask=t.with("lift-confirm", "Lift the sanction on {{name}}?", &[("name", &name)]).into_owned()
                data-ask-body=t.s("lift-confirm-hint", "It ends now and they are told.")
                data-ask-yes=t.s("lift", "Lift")
                aria-label=t.with("lift-aria", "Lift the sanction on {{name}}", &[("name", &name)]).into_owned()
            >
                {t.s("lift", "Lift")}
            </button>
        }
    });
    let member_id = member.map(|m| m.id);
    view! {
        <li class="md-row md-row--acts" data-id=row.id data-member=member_id data-name=name.clone()>
            <div>
                <p><bdi>{line.into_owned()}</bdi></p>
                <p class="t-meta">{until} " · " {by}</p>
                {rule}
                {row.reason.filter(|r| !r.is_empty()).map(|r| view! { <p class="t-meta" dir="auto">{r}</p> })}
            </div>
            <div class="md-acts">{notes_button} {lift}</div>
        </li>
    }
    .into_any()
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Request {
    id: String,
    message: Option<String>,
    created_at: String,
    #[serde(default)]
    user: Who,
}

#[derive(Deserialize, Default)]
struct Requests {
    requests: Vec<Request>,
}

pub(super) fn requests(_here: &Here, answers: &Answers) -> AnyView {
    let t = use_t("f-communities-plus");
    let requests = answer::<Requests>(answers, 0).unwrap_or_default().requests;
    let list = if requests.is_empty() {
        nothing(t.s("requests-empty", "No pending requests"), None)
    } else {
        let count = requests.len();
        let rows = requests.into_iter().map(request).collect_view();
        view! { <p class="md-count" data-count="">{count}</p><ul class="md-rows">{rows}</ul> }.into_any()
    };
    view! { <div data-live="requests" data-fail=t.s("requests-error", "Couldn't update the request")>{list}</div> }
        .into_any()
}

fn request(row: Request) -> AnyView {
    let t = use_t("f-communities-plus");
    let user = row.user;
    let name = user
        .name
        .filter(|n| !n.is_empty())
        .or_else(|| user.handle.filter(|h| !h.is_empty()))
        .unwrap_or_else(|| t.s("someone", "Someone").to_owned());
    let picture = match user.image.filter(|i| !i.is_empty()) {
        Some(image) => {
            view! { <img class="md-face" src=proxied(&image, 96) alt="" width="40" height="40" /> }.into_any()
        }
        None => {
            let initial: String = name.chars().next().into_iter().flat_map(char::to_uppercase).collect();
            view! { <span class="md-face" aria-hidden="true">{initial}</span> }.into_any()
        }
    };
    let at = Moment::read(&row.created_at);
    view! {
        <li class="md-row" data-id=row.id>
            <div class="md-person">
                {picture}
                <div>
                    <p><strong><bdi>{name.clone()}</bdi></strong></p>
                    <p class="t-meta">{at.map(|at| view! { <RelativeTime at=at /> })}</p>
                </div>
                <div class="md-acts">
                    <button
                        type="button"
                        data-slot="button"
                        data-variant="default"
                        class=Variant::Default.class(Size::Sm)
                        data-act="deny"
                        aria-label=t.with("requests-deny-named", "Deny {{name}}", &[("name", &name)]).into_owned()
                    >
                        {t.s("requests-deny", "Deny")}
                    </button>
                    <button
                        type="button"
                        data-slot="button"
                        data-variant="default"
                        class=Variant::Default.class(Size::Sm)
                        data-act="admit"
                        aria-label=t.with("requests-approve-named", "Approve {{name}}", &[("name", &name)]).into_owned()
                    >
                        {t.s("requests-approve", "Approve")}
                    </button>
                </div>
            </div>
            {row.message.filter(|m| !m.is_empty()).map(|m| view! { <p class="md-text t-meta" dir="auto">{m}</p> })}
        </li>
    }
    .into_any()
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Invite {
    id: String,
    code: String,
    max_uses: Option<usize>,
    uses: usize,
    expires_at: Option<String>,
    created_at: String,
    #[serde(default)]
    created_by: Who,
    state: String,
}

#[derive(Deserialize, Default)]
struct Invites {
    invites: Vec<Invite>,
}

pub(super) fn invites(here: &Here, answers: &Answers) -> AnyView {
    let t = use_t("f-communities-plus");
    let invites = answer::<Invites>(answers, 0).unwrap_or_default().invites;
    let list = if invites.is_empty() {
        nothing(
            t.s("invite-empty", "No invite links yet"),
            Some(t.s("invite-empty-hint", "Create a link to let people join without asking.")),
        )
    } else {
        let rows = invites.into_iter().map(|row| invite(&here.ctx.slug, row)).collect_view();
        view! { <ul class="md-rows">{rows}</ul> }.into_any()
    };
    let expiry = [1_usize, 7, 30, 90]
        .into_iter()
        .map(|days| {
            let words = t.count("invite-expires-days", "{{count}} day", "{{count}} days", days);
            view! { <option value=days.to_string() selected=days == 7>{words.into_owned()}</option> }
        })
        .collect_view();
    let create = t.s("invite-create", "Create link");
    view! {
        <form class="md-form md-form--line" data-form="invite" data-fail=t.s("invite-create-error", "Couldn't create the link")>
            <label class="md-label">
                {t.s("invite-max-uses", "Max uses (optional)")}
                <input
                    data-slot="input"
                    class="md-field"
                    name="uses"
                    inputmode="numeric"
                    maxlength="4"
                    placeholder=t.s("invite-unlimited", "Unlimited")
                />
            </label>
            <label class="md-label">
                {t.s("invite-expires", "Expires")}
                <select data-slot="select" class="md-field" name="expiry">
                    {expiry}
                    <option value="">{t.s("invite-expires-never", "Never")}</option>
                </select>
            </label>
            {super::submit(Variant::Default, create, false)}
        </form>
        <div data-live="invites">{list}</div>
    }
    .into_any()
}

fn invite(slug: &str, row: Invite) -> AnyView {
    let t = use_t("f-communities-plus");
    let path = ["/c/", &crate::address::segment(slug), "/invite/", &row.code].concat();
    let uses = match row.max_uses {
        None => t.count("invite-uses-unlimited", "{{count}} use", "{{count}} uses", row.uses).into_owned(),
        Some(max) => t
            .count("invite-uses-limited", "{{uses}} of {{max}} use", "{{uses}} of {{max}} uses", max)
            .replace("{{uses}}", &row.uses.to_string())
            .replace("{{max}}", &max.to_string()),
    };
    let expires = match &row.expires_at {
        Some(at) => super::dated(t.s("invite-expires-on", "Expires {{date}}"), "{{date}}", at, "date"),
        None => view! { {t.s("invite-never-expires", "Never expires")} }.into_any(),
    };
    let by = row
        .created_by
        .name
        .filter(|n| !n.is_empty())
        .or(row.created_by.handle)
        .unwrap_or_else(|| t.s("someone", "Someone").to_owned());
    let created = t.s("invite-created-by", "Created by {{name}} {{when}}").replace("{{name}}", &by);
    let (before, after) = around(&created, "{{when}}");
    let at = Moment::read(&row.created_at);
    let state = match row.state.as_str() {
        "expired" => Some(t.s("invite-state-expired", "Expired")),
        "exhausted" => Some(t.s("invite-state-exhausted", "Used up")),
        _ => None,
    };
    let short: String = row.code.chars().take(6).collect();
    let copy = use_t("c-ui").s("copied", "Copied");
    view! {
        <li class="md-row" data-id=row.id>
            <div class="md-inline">
                <code class="md-code" data-link=path.clone() dir="ltr">{path.clone()}</code>
                <button
                    type="button"
                    data-slot="button"
                    data-variant="ghost"
                    class=Variant::Ghost.class(Size::IconSm)
                    data-act="copy"
                    data-done=copy
                    aria-label=t.s("invite-copy", "Copy invite link")
                    disabled={row.state != "active"}
                >
                    {icon(Icon::Copy, "h-4 w-4")}
                </button>
                <button
                    type="button"
                    data-slot="button"
                    data-variant="default"
                    class=Variant::Default.class(Size::Sm)
                    data-act="revoke"
                    data-ask=t.s("invite-revoke-title", "Revoke this invite link?")
                    data-ask-body=t.s("invite-revoke-body", "Anyone holding it will no longer be able to join with it.")
                    data-ask-yes=t.s("invite-revoke", "Revoke")
                    data-fail=t.s("invite-revoke-error", "Couldn't revoke the link")
                    aria-label=t
                        .with("invite-revoke-named", "Revoke invite link starting {{code}}", &[("code", &short)])
                        .into_owned()
                >
                    {t.s("invite-revoke", "Revoke")}
                </button>
            </div>
            <p class="md-facts t-meta">
                <span>{uses}</span>
                <span>{expires}</span>
                <span>{before} {at.map(|at| view! { <RelativeTime at=at /> })} {after}</span>
                {state.map(|s| view! { <strong>{s}</strong> })}
            </p>
        </li>
    }
    .into_any()
}
