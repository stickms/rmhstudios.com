//! /admin/users and /admin/user-builds (`users.tsx`, `user-builds.tsx`): everybody, and everything they built.
//! `?open=` opens one member's record under their row (`member.rs`).

use leptos::prelude::*;
use serde::Deserialize;
use serde_json::json;

use super::super::{Answers, Drawn};
use super::desk::{self, Act, Frame, Tone, Who};
use super::member;
use super::parts::{ask, handle, hidden, hollow, kept_tabs, more, send, to};
use crate::address::{Address, href, segment};
use crate::i18n::use_t;
use crate::link::localized;
use crate::viewer::use_user;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Users {
    items: Vec<User>,
    next_cursor: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct User {
    id: String,
    name: Option<String>,
    username: Option<String>,
    handle: Option<String>,
    email: Option<String>,
    image: Option<String>,
    is_admin: bool,
    is_verified: bool,
    is_bot: bool,
    profile: Option<Coins>,
    #[serde(rename = "_count")]
    count: Built,
    active_strikes: u64,
    active_restrictions: u64,
    banned: bool,
    #[serde(default)]
    deleted: bool,
}

#[derive(Deserialize)]
struct Coins {
    coins: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Built {
    user_builds: usize,
    rmharks: usize,
}

struct Query {
    q: String,
    accounts: &'static str,
    open: String,
}

fn query_of(address: &Address) -> Query {
    Query {
        q: address.query("q").unwrap_or_default().chars().take(100).collect(),
        accounts: match address.query("accounts") {
            Some("people") => "people",
            Some("bots") => "bots",
            _ => "all",
        },
        open: address.query("open").unwrap_or_default().chars().take(64).collect(),
    }
}

fn some(text: &str) -> Option<&str> {
    (!text.is_empty()).then_some(text)
}

pub(in super::super) fn users_asks(address: &Address) -> Vec<String> {
    let q = query_of(address);
    let accounts = (q.accounts != "all").then_some(q.accounts);
    let list =
        href("/api/admin/users", &[("q", some(&q.q)), ("accounts", accounts), ("cursor", address.query("cursor"))]);
    let mut asks = vec![list];
    if !q.open.is_empty() {
        asks.extend(member::asks(&q.open, address.query("nq"), address.query("ncursor")));
    }
    desk::asks(asks)
}

pub(in super::super) fn users(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("admin");
    let q = query_of(address);
    let accounts = if q.accounts == "all" { "" } else { q.accounts };
    let tabs = kept_tabs(
        t.s("filter-accounts", "Filter accounts"),
        "/admin/users",
        &[("q", &q.q)],
        "accounts",
        q.accounts,
        vec![
            ("all", t.s("filter-all", "All").to_owned()),
            ("people", t.s("filter-people", "People").to_owned()),
            ("bots", t.s("filter-bots", "Bots").to_owned()),
        ],
    );
    let search = desk::filters(
        "/admin/users",
        if accounts.is_empty() { vec![] } else { vec![("accounts", accounts.to_owned())] },
        desk::field(
            t.s("search-label", "Search users"),
            view! {
                <input
                    type="search"
                    name="q"
                    value=q.q.clone()
                    maxlength="100"
                    placeholder=t.s("search-placeholder", "Search by name, handle, or email...")
                />
            },
        ),
    );
    let past = address.query("cursor").is_some();
    let body = match answers.found::<Users>(1) {
        None => desk::trouble(),
        Some(of) if of.items.is_empty() => {
            hollow(t.s("no-users-found", "No users found matching your search."), "", None)
        }
        Some(of) => {
            let cursor = address.query("cursor").unwrap_or_default().to_owned();
            let rows = of
                .items
                .into_iter()
                .map(|u| {
                    let record = (u.id == q.open).then(|| {
                        member::record(
                            address,
                            answers,
                            member::Member {
                                id: u.id.clone(),
                                name: u
                                    .name
                                    .clone()
                                    .filter(|n| !n.is_empty())
                                    .or_else(|| u.handle.clone())
                                    .or_else(|| u.username.clone())
                                    .unwrap_or_default(),
                                handle: u.handle.clone(),
                                admin: u.is_admin,
                                reveal: !q.q.is_empty() && address.query("panel").is_none(),
                            },
                        )
                    });
                    row(u, &q, &cursor, record)
                })
                .collect_view();
            let next = more(
                "/admin/users",
                &[("q", &q.q), ("accounts", accounts)],
                of.next_cursor,
                past,
                (t.s("desk-more", "Show more"), t.s("desk-newest", "Back to the newest")),
            );
            view! { <ul class="dk-rows">{rows}</ul> {next} }.into_any()
        }
    };
    let frame = Frame::of("/admin/users").title(t.s("page-title", "Manage Users"));
    desk::page(address, answers, frame, view! { <div data-more="">{tabs} {search} {body}</div> })
}

fn row(u: User, q: &Query, cursor: &str, record: Option<AnyView>) -> impl IntoView + use<> {
    let t = use_t("admin");
    const TO: &str = "/api/admin/users";
    let name = u
        .name
        .clone()
        .filter(|n| !n.is_empty())
        .or_else(|| u.handle.clone())
        .or_else(|| u.username.clone())
        .unwrap_or_default();
    let me = use_user().is_some_and(|me| me.id == u.id);
    let who = Who {
        id: Some(u.id.clone()),
        name: Some(name.clone()),
        image: u.image.clone(),
        handle: u.handle.clone(),
        ..Who::default()
    };
    let email = u
        .email
        .clone()
        .filter(|e| !e.is_empty())
        .or_else(|| u.is_bot.then(|| t.s("bot-no-email", "Automated account").to_owned()));
    let coins = u.profile.as_ref().map_or(0, |p| p.coins);
    let open = record.is_some();
    let accounts = if q.accounts == "all" { "" } else { q.accounts };
    let at = |id: Option<&str>, panel: Option<&str>| {
        localized(&href(
            "/admin/users",
            &[
                ("q", some(&q.q)),
                ("accounts", some(accounts)),
                ("cursor", some(cursor)),
                ("open", id),
                ("panel", panel),
            ],
        ))
    };
    let record_to = at((!open).then_some(u.id.as_str()), None);
    let coins_to = at(Some(&u.id), Some("coins"));
    let standing = u.active_strikes > 0 || u.active_restrictions > 0 || u.banned;
    let strikes =
        t.count("user-strikes", "{{count}} strike", "{{count}} strikes", u.active_strikes as usize).into_owned();
    let builds = t.count("user-builds", "{{count}} build", "{{count}} builds", u.count.user_builds).into_owned();
    let posts = t.count("user-posts", "{{count}} post", "{{count}} posts", u.count.rmharks).into_owned();
    let timeouts = (u.active_restrictions > 0).then(|| {
        t.count("user-timeouts", "{{count}} timeout", "{{count}} timeouts", u.active_restrictions as usize).into_owned()
    });
    let verify = Act::new(
        if u.is_verified {
            t.s("title-remove-verification", "Remove Verification")
        } else {
            t.s("title-verify-user", "Verify User")
        },
        "PATCH",
        TO,
    )
    .body(json!({ "userId": u.id, "isVerified": !u.is_verified }))
    .view();
    let admin = if u.is_admin && me {
        let why = t.s("alert-self-admin-remove", "You cannot remove your own admin privileges from the dashboard.");
        view! {
            <button type="button" class="dk-btn" disabled="" title=why>
                {t.s("title-remove-admin", "Remove Admin")}
            </button>
        }
        .into_any()
    } else {
        let act = Act::new(
            if u.is_admin { t.s("title-remove-admin", "Remove Admin") } else { t.s("title-make-admin", "Make Admin") },
            "PATCH",
            TO,
        )
        .body(json!({ "userId": u.id, "isAdmin": !u.is_admin }));
        if u.is_admin {
            act.view()
        } else {
            act.ask(
                t.s(
                    "confirm-grant-admin",
                    "Are you sure you want to grant Admin privileges to this user? They will have full access to the database.",
                ),
                "",
            )
            .danger()
            .view()
        }
    };
    let rename = (!u.is_admin).then(|| {
        ask(
            t.s("title-change-handle", "Change handle"),
            false,
            view! {
                <form class="dk-form" data-send="PATCH" data-to=TO>
                    {hidden("userId", u.id.clone())}
                    <label class="dk-field">
                        <span>{t.s("title-change-handle", "Change handle")}</span>
                        <input
                            name="handle"
                            required=""
                            maxlength="20"
                            pattern="[a-z0-9_]+"
                            data-handle=""
                            autocomplete="off"
                            value=u.handle.clone().unwrap_or_default()
                        />
                    </label>
                    {send(t.s("save-handle", "Save handle"), false)}
                </form>
            },
        )
    });
    let grant = (!u.deleted).then(|| membership(&u.id, &name));
    view! {
        <li>
            <div class="dk-rows__what">
                <p class="dk-line">
                    {desk::who(&who)}
                    {u.is_verified.then(|| desk::badge(t.s("title-verified", "Verified"), Tone::Good))}
                    {u.is_admin.then(|| desk::badge(t.s("title-admin", "Admin"), Tone::Warn))}
                    {u.is_bot.then(|| desk::badge(t.s("badge-bot", "Bot"), Tone::Plain))}
                    {u.banned.then(|| desk::badge(t.s("user-suspended", "Suspended"), Tone::Bad))}
                    {email.map(|e| view! { <span class="dk-note">{e}</span> })}
                </p>
                <p class="dk-line dk-note">
                    <span>{builds}</span>
                    <span>{posts}</span>
                    <span>{desk::num(coins.max(0) as u64)} " " {t.s("desk-coins", "coins")}</span>
                    <span class:ad-bad={u.active_strikes > 0}>{strikes}</span>
                    {timeouts.map(|said| view! { <span class="ad-bad">{said}</span> })}
                </p>
            </div>
            <div class="dk-rows__do">
                <a class="dk-btn" class:dk-btn--danger=standing href=record_to aria-expanded=open.to_string()>
                    {t.s("title-moderation", "Strikes and timeouts")}
                </a>
                <a class="dk-btn" href=coins_to>
                    {use_t("coin-adjustments")
                        .with("adjust-coins", "Adjust coins (currently {{coins}})", &[("coins", &desk::num(coins.max(0) as u64))])
                        .into_owned()}
                </a>
                {verify}
                {grant}
                {rename}
                {admin}
            </div>
            {record}
        </li>
    }
}

/// `GrantMembershipDialog`.
fn membership(id: &str, name: &str) -> AnyView {
    let t = use_t("race-fixes");
    let to = ["/api/admin/users/", &segment(id), "/grant-membership"].concat();
    let months = t
        .with("grant-months-hint", "A whole number from {{min}} to {{max}}.", &[("min", &1), ("max", &24)])
        .into_owned();
    let title = t.with("grant-title", "Membership for {{name}}", &[("name", &name)]).into_owned();
    ask(
        use_t("admin").s("title-grant-revoke-membership", "Grant / revoke membership"),
        false,
        view! {
            <div class="ad-stack">
                <form class="dk-form" data-send="POST" data-to=to.clone()>
                    <p><b dir="auto">{title}</b></p>
                    <p class="dk-note">
                        {t.s("grant-description", "A gift membership starts now and ends after the months you choose.")}
                    </p>
                    <label class="dk-field">
                        <span>{t.s("grant-tier", "Tier")}</span>
                        <select name="tier">
                            <option value="pro">{t.s("grant-tier-pro", "Max")}</option>
                            <option value="starter">{t.s("grant-tier-starter", "Starter")}</option>
                        </select>
                    </label>
                    <label class="dk-field">
                        <span>{t.s("grant-months", "Months")}</span>
                        <input type="number" name="months" min="1" max="24" step="1" value="1" required="" />
                        <small class="dk-note">{months}</small>
                    </label>
                    {send(t.s("grant-submit", "Grant"), false)}
                </form>
                <form data-send="POST" data-to=to>
                    <input type="hidden" name="revoke" value="true" data-as="bool" />
                    <button type="submit" class="dk-btn dk-btn--danger">
                        {t.s("grant-tier-revoke", "Revoke active grants")}
                    </button>
                </form>
            </div>
        },
    )
}

// ── Builds ──

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Builds {
    #[serde(default)]
    items: Vec<Build>,
    next_cursor: Option<String>,
    #[serde(default)]
    has_more: bool,
}

#[derive(Deserialize)]
struct Build {
    id: String,
    slug: String,
    title: String,
    visibility: String,
    #[serde(default)]
    featured: bool,
    #[serde(default)]
    user: Who,
    category: Option<Named>,
}

#[derive(Deserialize)]
struct Named {
    name: String,
}

pub(in super::super) fn builds_asks(address: &Address) -> Vec<String> {
    let search = address.query("search").filter(|s| !s.is_empty());
    desk::asks([href(
        "/api/user-builds",
        &[("search", search), ("cursor", address.query("cursor")), ("limit", Some("20"))],
    )])
}

pub(in super::super) fn builds(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("admin");
    let search = address.query("search").unwrap_or_default().to_owned();
    let field = desk::filters(
        "/admin/user-builds",
        vec![],
        desk::field(
            t.s("search-builds-label", "Search builds"),
            view! {
                <input
                    type="search"
                    name="search"
                    value=search.clone()
                    placeholder=t.s("search-builds-placeholder", "Search by build title or description...")
                />
            },
        ),
    );
    let past = address.query("cursor").is_some();
    let body = match answers.found::<Builds>(1) {
        None => desk::trouble(),
        Some(of) if of.items.is_empty() => hollow(
            t.s("no-builds-found", "No builds found matching your search."),
            "",
            Some(to("/create/builds/submit".to_owned(), t.s("desk-build", "Submit a build"))),
        ),
        Some(of) => {
            let rows = of.items.into_iter().map(build).collect_view();
            let next = more(
                "/admin/user-builds",
                &[("search", &search)],
                of.next_cursor.filter(|_| of.has_more),
                past,
                (t.s("desk-more", "Show more"), t.s("desk-newest", "Back to the newest")),
            );
            view! { <ul class="dk-rows">{rows}</ul> {next} }.into_any()
        }
    };
    let frame = Frame::of("/admin/user-builds").title(t.s("manage-user-builds", "Manage User Builds"));
    desk::page(address, answers, frame, view! { {field} {body} })
}

fn build(b: Build) -> impl IntoView + use<> {
    let t = use_t("admin");
    let at = localized(&["/builds/", &segment(&b.slug)].concat());
    let edit = localized(&href("/create/builds/submit", &[("edit", Some(&b.id))]));
    let owner = b.user.username.clone().filter(|_| b.user.handle.is_none());
    let owner = owner.unwrap_or_else(|| handle(&b.user));
    let owner_to = localized(&["/u/", &segment(&owner)].concat());
    let tone = match b.visibility.as_str() {
        "PUBLIC" => Tone::Good,
        "UNLISTED" => Tone::Warn,
        _ => Tone::Plain,
    };
    let category = b.category.map_or_else(|| t.s("uncategorized", "Uncategorized").to_owned(), |c| c.name);
    let curate = Act::new(
        if b.featured {
            t.s("remove-curated-badge", "Remove Curated badge")
        } else {
            t.s("add-curated-badge", "Add Curated badge")
        },
        "PATCH",
        ["/api/user-builds/", &segment(&b.id)].concat(),
    )
    .body(json!({ "featured": !b.featured }))
    .view();
    view! {
        <li>
            <div class="dk-rows__what">
                <p class="dk-line">
                    <a class="ad-title" href=at.clone() dir="auto">{b.title}</a>
                    {desk::badge(b.visibility.to_lowercase(), tone)}
                    {b.featured.then(|| desk::badge(t.s("curated-badge", "Curated"), Tone::Warn))}
                </p>
                <p class="dk-line dk-note">
                    <a href=owner_to><bdi>"@" {owner}</bdi></a>
                    <span>{category}</span>
                </p>
            </div>
            <div class="dk-rows__do">
                {curate}
                <a class="dk-btn" href=at>{t.s("view-build", "View Build")}</a>
                <a class="dk-btn" href=edit>{t.s("edit-build-as-admin", "Edit Build as Admin")}</a>
            </div>
        </li>
    }
}
