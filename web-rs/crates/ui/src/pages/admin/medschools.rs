//! /admin/medschools (`AdminMedSchoolsPage.tsx` and its three panels): unmatched source names, requests for a higher
//! question limit, captured profiles. `?tab=`. A profile is opened by the script (`browser/admin_ops.rs`), never by a
//! link: each read is written in the audit log, and a link is read ahead under the pointer.

use leptos::prelude::*;
use serde::Deserialize;
use serde_json::json;

use super::super::{Answers, Drawn};
use super::desk::{self, Act, Frame, Tone};
use crate::address::{Address, href};
use crate::i18n::use_t;
use crate::icons::{Icon, icon};
use crate::link::localized;

fn tab_of(address: &Address) -> &'static str {
    match address.query("tab") {
        Some("limits") => "limits",
        Some("profiles") => "profiles",
        _ => "aliases",
    }
}

fn cursor_of(address: &Address) -> Option<&str> {
    address.query("cursor").filter(|c| c.len() <= 64 && c.bytes().all(|b| b.is_ascii_alphanumeric()))
}

pub(in super::super) fn member_asks(address: &Address) -> Vec<String> {
    let ask = match tab_of(address) {
        "limits" => "/api/admin/medschools/qa-limit-requests".to_owned(),
        "profiles" => href("/api/admin/medschools/person-profiles", &[("cursor", cursor_of(address))]),
        _ => "/api/admin/medschools/alias-misses".to_owned(),
    };
    desk::asks([ask])
}

pub(in super::super) fn draw(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("medschools");
    let tab = tab_of(address);
    let tabs = desk::tabs(
        t.s("admin-title", "Med Schools"),
        "/admin/medschools",
        "tab",
        tab,
        vec![
            ("aliases", t.s("admin-tab-aliases", "Aliases").to_owned(), None),
            ("limits", t.s("admin-tab-limits", "Q&A limits").to_owned(), None),
            ("profiles", t.s("admin-tab-profiles", "Profiles").to_owned(), None),
        ],
    );
    let body = match tab {
        "limits" => limits(answers),
        "profiles" => profiles(address, answers),
        _ => aliases(answers),
    };
    let frame = Frame::of("/admin/medschools").title(t.s("admin-title", "Med Schools"));
    desk::page(address, answers, frame, view! { {tabs} {body} })
}

fn failed(address: &str, said: &'static str) -> AnyView {
    let again = localized(address);
    view! {
        <div class="dk-empty" role="alert">
            <p>{said}</p>
            <a class="dk-btn" href=again>{use_t("medschools").s("retry", "Try again")}</a>
        </div>
    }
    .into_any()
}

#[derive(Deserialize)]
struct Misses {
    misses: Vec<Miss>,
    schools: Vec<School>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Miss {
    id: String,
    source: String,
    source_key: String,
    seen_count: usize,
    last_seen_at: String,
}

#[derive(Deserialize)]
struct School {
    id: String,
    name: String,
    state: String,
}

fn aliases(answers: &Answers) -> AnyView {
    let t = use_t("medschools");
    let about = view! {
        <p class="dk-note">
            {t.s("description", "Names a source reported that match no school yet. Map each to a school, or ignore it.")}
        </p>
    };
    let Some(of) = answers.found::<Misses>(1) else {
        return failed("/admin/medschools", t.s("load-failed", "Could not load the alias misses"));
    };
    if of.misses.is_empty() {
        let body = view! {
            {about}
            {super::parts::hollow(
                t.s("empty", "Nothing to map"),
                t.s("empty-hint", "Every source name has a school or has been ignored."),
                None,
            )}
        };
        return body.into_any();
    }
    let lines: [(&str, &str); 5] = [
        ("CONFLICT_RETRY", t.s("conflict-retry", "Another change landed first. Try again.")),
        ("ALREADY_MAPPED", t.s("already-mapped", "This name is already mapped to a school.")),
        ("KEY_MAPPED_ELSEWHERE", t.s("key-mapped-elsewhere", "This name already belongs to another school.")),
        ("SCHOOL_INACTIVE", t.s("school-inactive", "That school is inactive and cannot be mapped to.")),
        ("SCHOOL_ALREADY_HAS_KEY", t.s("school-has-key", "That school already has a key from this source.")),
    ];
    let codes =
        serde_json::Value::Object(lines.iter().map(|(c, l)| ((*c).to_owned(), (*l).into())).collect()).to_string();
    let failed_line = t.s("action-failed", "Could not save the change");
    let rows = of
        .misses
        .into_iter()
        .map(|m| {
            let named =
                |key: &str, english: &'static str| t.with(key, english, &[("name", &m.source_key)]).into_owned();
            let schools = of
                .schools
                .iter()
                .map(|s| view! { <option value=s.id.clone()>{format!("{} ({})", s.name, s.state)}</option> })
                .collect_view();
            let seen = t.count("seen", "Seen {{count}} time", "Seen {{count}} times", m.seen_count);
            let ignore = Act::post(t.s("ignore", "Ignore"), "/api/admin/medschools/alias-misses/ignore")
                .body(json!({ "missId": m.id }))
                .done(t.s("ignored", "Ignored"))
                .failed(failed_line)
                .codes(&lines)
                .again()
                .view();
            view! {
                <li>
                    <div class="dk-rows__what">
                        <span class="dk-note">{m.source.clone()}</span>
                        <b>{m.source_key.clone()}</b>
                        <span class="dk-note">{seen} " · " {desk::when(&m.last_seen_at)}</span>
                    </div>
                    <form
                        class="dk-line"
                        data-send="POST"
                        data-to="/api/admin/medschools/alias-misses/map"
                        data-said=t.s("mapped", "Mapped")
                        data-failed=failed_line
                        data-codes=codes.clone()
                        data-again=""
                    >
                        <input type="hidden" name="missId" value=m.id.clone() />
                        <select name="schoolId" required aria-label=named("school-for", "School for {{name}}")>
                            <option value="">{t.s("pick-school", "Choose a school")}</option>
                            {schools}
                        </select>
                        <button type="submit" class="dk-btn" aria-label=named("map-key", "Map {{name}}")>
                            {t.s("map", "Map")}
                        </button>
                        {ignore}
                    </form>
                </li>
            }
        })
        .collect_view();
    view! { {about} <ul class="dk-rows">{rows}</ul> }.into_any()
}

#[derive(Deserialize)]
struct Limits {
    pending: Vec<Request>,
    active: Vec<Request>,
    recent: Vec<Request>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Request {
    id: String,
    status: String,
    note: String,
    admin_note: String,
    created_at: String,
    decided_at: Option<String>,
    revoked_at: Option<String>,
    revoke_note: String,
    user: Member,
}

#[derive(Deserialize)]
struct Member {
    id: String,
    handle: Option<String>,
    name: Option<String>,
}

impl Member {
    fn said(&self) -> String {
        self.handle.as_ref().map(|h| format!("@{h}")).or_else(|| self.name.clone()).unwrap_or_else(|| self.id.clone())
    }
}

fn decide(id: &str, action: &'static str, label: &'static str) -> AnyView {
    let t = use_t("medschools");
    let (ask, said) = match action {
        "approve" => (t.s("limits-note-approve", "Note for the member (optional)"), t.s("limits-approved", "Approved")),
        "decline" => {
            (t.s("limits-note-decline", "Reason for declining (optional)"), t.s("limits-declined", "Declined"))
        }
        _ => (t.s("limits-note-revoke", "Reason for revoking (optional)"), t.s("limits-revoked", "Approval revoked")),
    };
    let long = t.with("limits-note-long", "Keep it under {{max}} characters.", &[("max", &500)]);
    Act::post(label, "/api/admin/medschools/qa-limit-requests")
        .body(json!({ "id": id, "action": action }))
        .note("adminNote", ask, 500, long)
        .done(said)
        .failed(t.s("limits-failed", "Could not update the request"))
        .again()
        .one()
        .view()
}

fn your_note(note: &str) -> Option<AnyView> {
    (!note.is_empty()).then(|| {
        let said = use_t("medschools").with("limits-your-note", "Note: {{note}}", &[("note", &note)]).into_owned();
        view! { <p class="dk-quote" dir="auto">{said}</p> }.into_any()
    })
}

fn said_note(note: String) -> Option<AnyView> {
    (!note.is_empty()).then(|| view! { <p dir="auto">{note}</p> }.into_any())
}

fn limits(answers: &Answers) -> AnyView {
    let t = use_t("medschools");
    let Some(of) = answers.found::<Limits>(1) else {
        return failed("/admin/medschools?tab=limits", t.s("limits-load-failed", "Could not load the requests"));
    };
    let pending = if of.pending.is_empty() {
        desk::empty(t.s("limits-none", "No pending limit requests."))
    } else {
        let rows = of
            .pending
            .into_iter()
            .map(|r| {
                view! {
                    <li>
                        <div class="dk-rows__what">
                            <b>{r.user.said()}</b>
                            {said_note(r.note)}
                            <span class="dk-note">{desk::when(&r.created_at)}</span>
                        </div>
                        <div class="dk-rows__do">
                            {decide(&r.id, "decline", t.s("limits-decline", "Decline"))}
                            {decide(&r.id, "approve", t.s("limits-approve", "Approve"))}
                        </div>
                    </li>
                }
            })
            .collect_view();
        view! { <ul class="dk-rows">{rows}</ul> }.into_any()
    };
    let active = if of.active.is_empty() {
        desk::empty(t.s("limits-active-none", "No approvals in force."))
    } else {
        let rows = of
            .active
            .into_iter()
            .map(|r| {
                view! {
                    <li>
                        <div class="dk-rows__what">
                            <b>{r.user.said()}</b>
                            {said_note(r.note)}
                            {your_note(&r.admin_note)}
                            {r.decided_at.as_deref().map(|at| view! { <span class="dk-note">{desk::when(at)}</span> })}
                        </div>
                        <div class="dk-rows__do">{decide(&r.id, "revoke", t.s("limits-revoke", "Revoke"))}</div>
                    </li>
                }
            })
            .collect_view();
        view! { <ul class="dk-rows">{rows}</ul> }.into_any()
    };
    let recent = if of.recent.is_empty() {
        desk::empty(t.s("limits-recent-none", "Nothing decided yet."))
    } else {
        let rows = of
            .recent
            .into_iter()
            .map(|r| {
                let revoked = r.status == "REVOKED";
                let status = if r.status == "DECLINED" {
                    t.s("limits-status-declined", "Declined")
                } else {
                    t.s("limits-status-revoked", "Revoked")
                };
                let note = if revoked { r.revoke_note } else { r.admin_note };
                let at = if revoked { r.revoked_at } else { r.decided_at };
                view! {
                    <li>
                        <div class="dk-rows__what">
                            <p class="dk-line"><b>{r.user.said()}</b> {desk::badge(status, Tone::Plain)}</p>
                            {said_note(r.note)}
                            {your_note(&note)}
                            {at.as_deref().map(|at| view! { <span class="dk-note">{desk::when(at)}</span> })}
                        </div>
                    </li>
                }
            })
            .collect_view();
        view! { <ul class="dk-rows">{rows}</ul> }.into_any()
    };
    view! {
        {desk::section(t.s("limits-pending-heading", "Waiting for review"), pending)}
        {desk::section(t.s("limits-active-heading", "Active approvals"), active)}
        {desk::section(t.s("limits-recent-heading", "Recent decisions"), recent)}
    }
    .into_any()
}

#[derive(Deserialize)]
struct Profiles {
    rows: Vec<Profile>,
    next: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Profile {
    hash_prefix: String,
    program: Option<String>,
    cycle_year: i64,
    interviews: u64,
    decisions: u64,
}

fn profiles(address: &Address, answers: &Answers) -> AnyView {
    let t = use_t("medschools");
    let note = view! {
        <p class="dk-note">
            {t.s(
                "profiles-note",
                "Captured Admit.org profiles, kept under a pseudonym, never a name or an id. Opening one is logged against your account.",
            )}
        </p>
    };
    let list = match answers.found::<Profiles>(1) {
        None => failed("/admin/medschools?tab=profiles", t.s("profiles-load-failed", "Could not load the profiles")),
        Some(of) if of.rows.is_empty() => desk::empty(t.s("profiles-none", "No profiles captured yet.")),
        Some(of) => {
            let open = t.s("profiles-open", "Open");
            let rows = of
                .rows
                .into_iter()
                .map(|r| {
                    let program =
                        r.program.unwrap_or_else(|| t.s("profiles-program-unknown", "Program unknown").to_owned());
                    let meta = t.with(
                        "profiles-row-meta",
                        "{{program}} · {{year}} · {{interviews}} interviews · {{decisions}} decisions",
                        &[
                            ("program", &program),
                            ("year", &r.cycle_year),
                            ("interviews", &r.interviews),
                            ("decisions", &r.decisions),
                        ],
                    );
                    view! {
                        <li>
                            <div class="dk-rows__what">
                                <b class="ax-mono">{r.hash_prefix.clone()}</b>
                                <span class="dk-note">{meta}</span>
                            </div>
                            <div class="dk-rows__do">
                                <button type="button" class="dk-btn" data-profile=r.hash_prefix aria-expanded="false">
                                    {open}
                                </button>
                            </div>
                        </li>
                    }
                })
                .collect_view();
            let more = of.next.map(|next| {
                let to = href("/admin/medschools", &[("tab", Some("profiles")), ("cursor", Some(&next))]);
                view! { <a class="dk-btn" href=localized(&to)>{t.s("profiles-more", "Load more")}</a> }
            });
            let first = cursor_of(address).map(|_| {
                let to = localized("/admin/medschools?tab=profiles");
                view! { <a class="dk-btn" href=to>{icon(Icon::ArrowLeft, "rtl:-scale-x-100")}{t.s("desk-newest", "Back to the first page")}</a> }
            });
            view! { <ul class="dk-rows">{rows}</ul> <div class="dk-line">{first} {more}</div> }.into_any()
        }
    };
    view! {
        {note}
        <div
            data-dk-more="profiles"
            data-gpa=t.s("profiles-gpa", "GPA")
            data-mcat=t.s("profiles-mcat", "MCAT")
            data-fetched=t.s("profiles-fetched", "Fetched")
            data-events=t.s("profiles-events", "Events")
            data-stored=t.s("profiles-stored", "Stored profile")
            data-open=t.s("profiles-open", "Open")
            data-close=t.s("profiles-close", "Close")
            data-loading=t.s("profiles-detail-loading", "Opening the profile")
            data-failed=t.s("profiles-detail-failed", "Could not open this profile.")
        >
            {desk::section(t.s("profiles-heading", "Captured profiles"), list)}
            <div data-profile-open=""></div>
        </div>
    }
    .into_any()
}
