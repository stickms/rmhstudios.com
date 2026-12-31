//! /developer (`app/routes/_site/developer/index.tsx`): a switchboard. A member's keys are its lines, their recipes are
//! cords, and the public badges are cards to copy. What the board does is in `browser/developer.rs`, which reads the
//! `data-` attributes written here; after a change it asks for the list again (`/api/rs/developer-keys`,
//! `developer-recipes`). A signed-out reader sees the board with nothing plugged in.

use leptos::prelude::*;
use serde::Deserialize;

use super::{Answers, Drawn, drawn};
use crate::address::Address;
use crate::calc::developer::MAX_ALLOWED;
use crate::calc::html::esc;
use crate::dates::{Day, Moment};
use crate::i18n::{T, use_t};
use crate::icons::{Icon, icon};
use crate::link::{Link, localized};
use crate::ui::{Size, Variant};
use crate::viewer::use_user;

const MOST_RECIPES: usize = 10;

#[derive(Deserialize)]
struct Scope {
    id: String,
    explicit: bool,
}

#[derive(Deserialize)]
struct Group {
    group: String,
    scopes: Vec<Scope>,
}

#[derive(Deserialize)]
struct Example {
    path: String,
    answer: String,
}

/// What the build says (`scripts/web-rs/data.ts`).
#[derive(Deserialize)]
struct Facts {
    example: Example,
    docs: String,
    groups: Vec<Group>,
    defaults: Vec<String>,
    all: Vec<String>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Refusals {
    count: usize,
    last_prefix: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Key {
    id: String,
    name: String,
    prefix: String,
    last_four: Option<String>,
    scopes: Vec<String>,
    test_mode: bool,
    expires_at: Option<String>,
    last_used_at: Option<String>,
    allowed_cidrs: Vec<String>,
    rate_limit_per_minute: Option<u32>,
    refusals: Refusals,
    suspended_at: Option<String>,
    suspend_reason: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Keys {
    keys: Vec<Key>,
    has_api_access: bool,
    max_rate_limit_per_minute: u32,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Recipe {
    id: String,
    name: String,
    trigger_label: String,
    action_label: String,
    enabled: bool,
    fire_count: usize,
    last_error: Option<String>,
}

#[derive(Deserialize)]
struct Named {
    id: String,
    #[serde(alias = "title")]
    name: String,
}

#[derive(Deserialize)]
struct Options {
    games: Vec<Named>,
    items: Vec<Named>,
}

#[derive(Deserialize)]
struct Recipes {
    recipes: Vec<Recipe>,
    options: Options,
}

fn now() -> Moment {
    Moment::from_ms(
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64),
    )
}

fn day(at: &str) -> String {
    Moment::read(at).map_or_else(String::new, |at| at.day(Day::Medium))
}

pub fn keys_asks(_: &Address) -> Vec<String> {
    vec!["/api/developer/keys".to_owned()]
}

pub fn recipes_asks(_: &Address) -> Vec<String> {
    vec!["/api/recipes".to_owned()]
}

pub fn member_asks(address: &Address) -> Vec<String> {
    [keys_asks(address), recipes_asks(address)].concat()
}

/// A button with an icon alone, named for a screen reader and on hover.
fn icon_button(act: &'static str, glyph: Icon, name: String, expanded: Option<bool>) -> impl IntoView {
    view! {
        <button
            type="button"
            data-slot="button"
            data-variant="ghost"
            data-size="icon-sm"
            class=Variant::Ghost.class(Size::IconSm)
            data-do=act
            data-key=act
            aria-label=name.clone()
            title=name
            aria-expanded=expanded.map(|on| on.to_string())
        >
            {icon(glyph, "")}
        </button>
    }
}

fn head_links(t: T, docs: String) -> impl IntoView {
    let ghost = Variant::Ghost.class(Size::Sm);
    let link = move |href: &'static str, glyph: Icon, word: &'static str| {
        view! {
            <a data-slot="button" data-variant="ghost" data-size="sm" class=ghost href=href>
                {icon(glyph, "")}
                " "
                {word}
            </a>
        }
    };
    view! {
        <nav class="sw-nav" aria-label=t.s("developer-title", "Developer API")>
            {link("/developer/webhooks", Icon::Webhook, t.s("developer-webhooks", "Webhooks"))}
            {link("/developer/explorer", Icon::FlaskConical, t.s("developer-explorer", "API explorer"))}
            {link("/tools", Icon::Wrench, t.s("developer-toolbox", "Toolbox"))}
            {link("/api/v1/openapi.json", Icon::Terminal, t.s("developer-openapi", "OpenAPI spec"))}
            <a
                data-slot="button"
                data-variant="ghost"
                data-size="sm"
                class=ghost
                href=docs
                target="_blank"
                rel="noreferrer"
            >
                {icon(Icon::BookOpen, "")}
                " "
                {t.s("developer-docs", "Docs")}
                {icon(Icon::ExternalLink, "")}
                <span class="sr-only">{t.s("developer-opens-new-tab", "(opens in a new tab)")}</span>
            </a>
        </nav>
    }
}

fn practices() -> impl IntoView {
    let ai = use_t("f-dev-ai");
    view! {
        <Link to="/developer/ai-practices" class="sw-ai row-hover group">
            {icon(Icon::Sparkles, "mt-0.5 size-5 shrink-0")}
            <span>
                <span class="sw-ai__title">{ai.s("link-title", "Coding with AI")}</span>
                <span class="sw-note">
                    {ai
                        .s(
                            "link-description",
                            "How we use AI coding tools on this codebase: the working loop, repo rules, the commit gate, CI/CD and reviewing AI-written code.",
                        )}
                </span>
            </span>
        </Link>
    }
}

fn scope_boxes(t: T, facts: &Facts) -> impl IntoView {
    let groups = facts
        .groups
        .iter()
        .map(|g| {
            let boxes = g
                .scopes
                .iter()
                .map(|s| {
                    view! {
                        <label class="sw-check">
                            <input
                                type="checkbox"
                                data-slot="checkbox"
                                name="scope"
                                value=s.id.clone()
                                checked=facts.defaults.contains(&s.id)
                            />
                            <code dir="ltr">{s.id.clone()}</code>
                        </label>
                    }
                })
                .collect_view();
            let explicit = g.scopes.iter().any(|s| s.explicit).then(|| {
                view! {
                    <p class="sw-note">
                        {t.s("keys-scope-explicit", "Not included in “All”: choose it on its own")}
                    </p>
                }
            });
            view! {
                <div class="sw-group">
                    <p class="sw-group__name">{g.group.clone()}</p>
                    {boxes}
                    {explicit}
                </div>
            }
        })
        .collect_view();
    let ghost = Variant::Ghost.class(Size::Sm);
    let set = move |act: &'static str, word: &'static str| {
        view! {
            <button type="button" data-slot="button" data-variant="ghost" data-size="sm" class=ghost data-do=act>
                {word}
            </button>
        }
    };
    view! {
        <fieldset class="sw-scopes" data-all=facts.all.join(" ") data-defaults=facts.defaults.join(" ")>
            <legend>{t.s("keys-scopes", "Scopes")}</legend>
            <div class="sw-groups">{groups}</div>
            <div class="sw-row">
                {set("all", t.s("keys-select-all", "Select all"))}
                {set("read", t.s("keys-read-only", "Read-only"))}
                {set("clear", t.s("keys-clear", "Clear"))}
            </div>
        </fieldset>
    }
}

/// The two restriction fields, shared by the new key and each key's own.
fn restrictions(prefix: &str, cidrs: String, limit: String, max: u32) -> impl IntoView + use<> {
    let t = use_t("key-restrictions");
    let (cidr_id, limit_id) = ([prefix, "-cidrs"].concat(), [prefix, "-limit"].concat());
    let (cidr_help, limit_help) = ([&cidr_id, "-help"].concat(), [&limit_id, "-help"].concat());
    let (cidr_errors, limit_error) = ([&cidr_id, "-errors"].concat(), [&limit_id, "-error"].concat());
    view! {
        <div class="sw-field">
            <label for=cidr_id.clone()>{t.s("allowed-label", "Allowed addresses")}</label>
            <p id=cidr_help.clone() class="sw-note">
                {t
                    .with(
                        "allowed-help",
                        "One IPv4 or IPv6 address or range per line, such as 203.0.113.7 or 198.51.100.0/24. Up to {{max}}. Leave empty to allow any address.",
                        &[("max", &MAX_ALLOWED)],
                    )}
            </p>
            <textarea
                id=cidr_id
                data-slot="textarea"
                class="sw-input"
                name="cidrs"
                rows="4"
                dir="ltr"
                spellcheck="false"
                autocapitalize="off"
                autocomplete="off"
                aria-describedby=cidr_help
                inner_html=esc(&cidrs)
            ></textarea>
            <ul id=cidr_errors class="sw-errors" data-cidr-errors="" hidden=""></ul>
        </div>
        <div class="sw-field">
            <label for=limit_id.clone()>{t.s("limit-label", "Requests per minute")}</label>
            <p id=limit_help.clone() class="sw-note">
                {t
                    .with(
                        "limit-help",
                        "Blank uses your plan limit of {{max}} a minute. A lower number applies to this key only.",
                        &[("max", &max)],
                    )}
            </p>
            <input
                id=limit_id
                data-slot="input"
                class="sw-input sw-input--short"
                name="limit"
                type="number"
                inputmode="numeric"
                min="1"
                max=max.to_string()
                placeholder=max.to_string()
                value=limit
                data-max=max.to_string()
                aria-describedby=limit_help
            />
            <p id=limit_error class="sw-errors" data-limit-error="" hidden=""></p>
        </div>
    }
}

fn line(key: Key, max: u32, at: Moment) -> impl IntoView {
    let t = use_t("f-devplatform");
    let limits = use_t("key-restrictions");
    let expired = key.expires_at.as_deref().and_then(Moment::read).is_some_and(|expires| expires < at);
    let state = if key.suspended_at.is_some() {
        "suspended"
    } else if expired {
        "expired"
    } else if key.test_mode {
        "test"
    } else {
        "on"
    };
    let used = match &key.last_used_at {
        Some(used) => t.with("keys-last-used", "last used {{date}}", &[("date", &day(used))]).into_owned(),
        None => t.s("keys-never-used", "never used").to_owned(),
    };
    let expires = key.expires_at.as_deref().map(|expires| {
        let words = if expired {
            t.s("keys-expired", "expired").to_owned()
        } else {
            t.with("keys-expires-on", "expires {{date}}", &[("date", &day(expires))]).into_owned()
        };
        view! { <span class=expired.then_some("sw-bad")>" · " {words}</span> }
    });
    let secret = [&key.prefix, "…", key.last_four.as_deref().unwrap_or_default()].concat();
    let refused = (key.refusals.count > 0).then(|| {
        let count = key.refusals.count;
        let words = match &key.refusals.last_prefix {
            Some(address) => limits
                .count(
                    "refused-with-address",
                    "Refused requests: {{count}} in the last 7 days, last from {{address}}",
                    "Refused requests: {{count}} in the last 7 days, last from {{address}}",
                    count,
                )
                .replace("{{address}}", address),
            None => limits
                .count(
                    "refused",
                    "Refused requests: {{count}} in the last 7 days",
                    "Refused requests: {{count}} in the last 7 days",
                    count,
                )
                .into_owned(),
        };
        view! { <p class="sw-refused">{icon(Icon::ShieldAlert, "size-3.5 shrink-0")} <span>{words}</span></p> }
    });
    let suspended = key.suspended_at.as_deref().map(|since| {
        let t = use_t("admin-api-oversight");
        let reason = key.suspend_reason.as_deref().unwrap_or_default();
        let words =
            t.with("owner-suspended", "Suspended {{date}}: {{reason}}", &[("date", &day(since)), ("reason", &reason)]);
        view! {
            <p class="sw-suspended">
                {words.into_owned()} " "
                <a href=localized("/settings/feedback")>{t.s("owner-reply", "Reply in the feedback inbox")}</a>
            </p>
        }
    });
    let restricted = (!key.allowed_cidrs.is_empty())
        .then(|| view! { <span class="sw-tag">{limits.s("restricted", "Restricted")}</span> });
    let scopes = (!key.scopes.is_empty()).then(|| {
        let tags =
            key.scopes.iter().map(|s| view! { <span class="sw-tag" dir="ltr">{s.clone()}</span> }).collect_view();
        view! { <div class="sw-tags">{tags}</div> }
    });
    let cidrs = key.allowed_cidrs.join("\n");
    let own = key.rate_limit_per_minute.map(|n| n.to_string()).unwrap_or_default();
    let fields = restrictions(&["key-", &key.id].concat(), cidrs.clone(), own.clone(), max);
    view! {
        <li class="sw-line" data-id=key.id.clone() data-state=state>
            <span class="sw-jack" aria-hidden="true"><i></i></span>
            <div class="sw-line__who">
                <p class="sw-line__name">
                    <span dir="auto">{key.name.clone()}</span>
                    {restricted}
                </p>
                <p class="sw-line__meta">
                    <bdi dir="ltr">{secret}</bdi>
                    " · "
                    {used}
                    {expires}
                </p>
            </div>
            <div class="sw-line__acts">
                {icon_button("usage", Icon::Activity, t.s("keys-show-usage", "Show usage").to_owned(), Some(false))}
                {icon_button(
                    "limits",
                    Icon::Settings2,
                    limits.s("show-restrictions", "Restrictions").to_owned(),
                    Some(false),
                )}
                {icon_button("rotate", Icon::RefreshCw, t.s("keys-rotate", "Rotate key").to_owned(), None)}
                {icon_button("revoke", Icon::Trash2, t.s("keys-revoke", "Revoke key").to_owned(), None)}
            </div>
            <div class="sw-line__more">
                {refused}
                {suspended}
                <div class="sw-usage" data-usage="" hidden=""></div>
                <form class="sw-limits" data-limits="" data-was-cidrs=cidrs data-was-limit=own hidden="" novalidate="">
                    {fields}
                    <div>
                        <button
                            type="submit"
                            data-slot="button"
                            data-variant="default"
                            data-size="sm"
                            class=Variant::Default.class(Size::Sm)
                            disabled=""
                        >
                            {limits.s("save", "Save restrictions")}
                        </button>
                    </div>
                </form>
                {scopes}
            </div>
        </li>
    }
}

/// The lines, under how many there are. With none, the jacks wait for one and say how.
fn key_list(keys: Vec<Key>, max: u32) -> impl IntoView {
    let t = use_t("f-devplatform");
    let count = keys.len();
    let body = if keys.is_empty() {
        let jacks = (0..3).map(|_| view! { <span class="sw-jack sw-jack--free"><i></i></span> }).collect_view();
        view! {
            <div class="sw-empty">
                <div class="sw-empty__jacks" aria-hidden="true">{jacks}</div>
                <p>{t.s("keys-empty", "No keys yet. Create one to get started.")}</p>
                <button
                    type="button"
                    data-slot="button"
                    data-variant="default"
                    data-size="default"
                    class=Variant::Default.class(Size::Default)
                    data-do="begin"
                >
                    {icon(Icon::Plus, "")}
                    " "
                    {t.s("keys-create", "Create key")}
                </button>
            </div>
        }
        .into_any()
    } else {
        let at = now();
        view! { <ul class="sw-lines">{keys.into_iter().map(|key| line(key, max, at)).collect_view()}</ul> }.into_any()
    };
    view! {
        <div class="sw-title2">
            <p class="sw-count" aria-hidden="true">{count}</p>
            <h2>{icon(Icon::KeyRound, "size-5")} <span>{t.s("keys-title", "Your API keys")}</span></h2>
        </div>
        {body}
    }
}

pub fn keys_part(_: &Address, answers: &Answers) -> Option<Drawn> {
    use_user()?;
    let keys: Keys = answers.found(0)?;
    drawn(key_list(keys.keys, keys.max_rate_limit_per_minute))
}

fn created(t: T) -> impl IntoView {
    view! {
        <div class="sw-reveal" data-reveal="" role="status" hidden="">
            <div class="sw-reveal__head">
                <p>{t.s("keys-copy-now", "Copy your key now — it won't be shown again.")}</p>
                {icon_button("dismiss", Icon::X, t.s("keys-dismiss", "Dismiss").to_owned(), None)}
            </div>
            <div class="sw-reveal__key">
                <code dir="ltr" tabindex="0" data-secret=""></code>
                {icon_button("copy-secret", Icon::Copy, t.s("keys-copy-key", "Copy API key").to_owned(), None)}
            </div>
        </div>
    }
}

fn bench(t: T, facts: &Facts, max: u32) -> impl IntoView {
    let expiry = [
        (0, t.s("keys-expiry-never", "Never")),
        (30, t.s("keys-expiry-30", "30 days")),
        (90, t.s("keys-expiry-90", "90 days")),
        (365, t.s("keys-expiry-365", "1 year")),
    ]
    .map(|(days, word)| view! { <option value=days.to_string()>{word}</option> })
    .collect_view();
    view! {
        <div class="sw-bench">
            <form class="sw-new" data-new="" novalidate="">
                <input
                    data-slot="input"
                    class="sw-input"
                    name="name"
                    maxlength="100"
                    autocomplete="off"
                    dir="auto"
                    aria-label=t.s("keys-name-label", "Key name")
                    placeholder=t.s("keys-name-placeholder", "Key name (e.g. \"My bot\")")
                />
                {scope_boxes(t, facts)}
                {restrictions("new-key", String::new(), String::new(), max)}
                <div class="sw-row sw-row--end">
                    <label for="api-key-expiry" class="sw-note">{t.s("keys-expires", "Expires")}</label>
                    <select data-slot="select" class="sw-input sw-input--short" id="api-key-expiry" name="expiry">
                        {expiry}
                    </select>
                    <button
                        type="submit"
                        data-slot="button"
                        data-variant="default"
                        data-size="sm"
                        class=Variant::Default.class(Size::Sm)
                        disabled=""
                    >
                        {icon(Icon::Plus, "")}
                        " "
                        {t.s("keys-create", "Create key")}
                    </button>
                </div>
            </form>
            <form class="sw-test" data-test="">
                <h3>{icon(Icon::FlaskConical, "size-4")} <span>{t.s("testKeys-title", "Test-mode key")}</span></h3>
                <p class="sw-note">
                    {t
                        .s(
                            "testKeys-blurb",
                            "An rmh_test_ key works against every endpoint but only returns sample data, and writes are acknowledged without changing anything. Build against it safely.",
                        )}
                </p>
                <div class="sw-row">
                    <input
                        data-slot="input"
                        class="sw-input"
                        name="name"
                        maxlength="100"
                        autocomplete="off"
                        dir="auto"
                        aria-label=t.s("testKeys-name", "Test key name")
                        placeholder=t.s("testKeys-name", "Test key name")
                    />
                    <button
                        type="submit"
                        data-slot="button"
                        data-variant="default"
                        data-size="sm"
                        class=Variant::Default.class(Size::Sm)
                        disabled=""
                    >
                        {t.s("testKeys-create", "Create test key")}
                    </button>
                </div>
            </form>
        </div>
    }
}

fn board(t: T, facts: &Facts, keys: Keys) -> impl IntoView {
    if !keys.has_api_access {
        return view! {
            <section class="sw-board sw-locked">
                {icon(Icon::ShieldCheck, "size-10")}
                <h2>{t.s("keys-subscription-title", "A subscription is required")}</h2>
                <p>
                    {t
                        .s(
                            "keys-subscription-body",
                            "The developer API needs an active Pro plan or higher. Your access is checked on every request, so it stays in sync with your subscription.",
                        )}
                </p>
                <a
                    href=localized("/store?tab=membership")
                    data-slot="button"
                    data-variant="default"
                    data-size="default"
                    class=Variant::Default.class(Size::Default)
                >
                    {t.s("keys-view-plans", "View plans")}
                </a>
            </section>
        }
        .into_any();
    }
    let max = keys.max_rate_limit_per_minute;
    view! {
        <section class="sw-board">
            {created(t)}
            <div class="sw-split">
                <div class="sw-list" data-list="/api/rs/developer-keys">{key_list(keys.keys, max)}</div>
                {bench(t, facts, max)}
            </div>
            <p class="sw-docs">
                {icon(Icon::BookOpen, "size-3.5")}
                <span>
                    {t.s("keys-docs-lead", "New here?")} " "
                    <a href=facts.docs.clone() target="_blank" rel="noreferrer">
                        {t.s("keys-docs-link", "Read the API documentation")}
                    </a>
                </span>
            </p>
        </section>
    }
    .into_any()
}

/// Each recipe is a cord from what happens to what is done about it.
fn cords(recipes: Vec<Recipe>) -> impl IntoView {
    let t = use_t("f-devplatform");
    let count = recipes.len();
    let body = if recipes.is_empty() {
        view! {
            <div class="sw-empty sw-empty--cord">
                <div class="sw-cord sw-cord--loose" aria-hidden="true">
                    <span class="sw-jack sw-jack--free"><i></i></span>
                    <span class="sw-cord__run"></span>
                    <span class="sw-jack sw-jack--free"><i></i></span>
                </div>
                <p>{t.s("recipes-none", "No recipes yet. Name one, pick both ends and add it.")}</p>
            </div>
        }
        .into_any()
    } else {
        let rows = recipes
            .into_iter()
            .map(|r| {
                let mut fired = t.count("recipes-fired", "Fired {{count}} time", "Fired {{count}} times", r.fire_count).into_owned();
                if let Some(error) = &r.last_error {
                    fired = [fired.as_str(), " · ", error].concat();
                }
                let (act, glyph, word) = if r.enabled {
                    ("pause", Icon::Pause, t.s("recipes-pause", "Pause recipe"))
                } else {
                    ("resume", Icon::Play, t.s("recipes-resume", "Resume recipe"))
                };
                view! {
                    <li class="sw-recipe" data-id=r.id data-off=(!r.enabled).then_some("")>
                        <div class="sw-recipe__name">
                            <p dir="auto">{r.name}</p>
                            <p class="sw-line__meta">{fired}</p>
                        </div>
                        <div class="sw-line__acts">
                            {icon_button(act, glyph, word.to_owned(), None)}
                            {icon_button("delete", Icon::Trash2, t.s("recipes-delete", "Delete recipe").to_owned(), None)}
                        </div>
                        <p class="sw-cord">
                            <span class="sw-plug">{r.trigger_label}</span>
                            <span class="sw-cord__run" aria-hidden="true"></span>
                            <span class="sr-only">"→"</span>
                            <span class="sw-plug">{r.action_label}</span>
                        </p>
                    </li>
                }
            })
            .collect_view();
        view! { <ul>{rows}</ul> }.into_any()
    };
    view! { <div data-count=count.to_string()>{body}</div> }
}

pub fn recipes_part(_: &Address, answers: &Answers) -> Option<Drawn> {
    use_user()?;
    let Recipes { recipes, .. } = answers.found(0)?;
    drawn(cords(recipes))
}

fn options(first: &'static str, list: Vec<Named>) -> impl IntoView {
    view! {
        <option value="">{first}</option>
        {list.into_iter().map(|n| view! { <option value=n.id>{n.name}</option> }).collect_view()}
    }
}

fn recipes(t: T, held: Option<Recipes>) -> impl IntoView {
    let Recipes { recipes, options: choices } = held?;
    let full = recipes.len() >= MOST_RECIPES;
    Some(view! {
        <section class="sw-panel sw-recipes" aria-labelledby="recipes-heading">
            <h2 id="recipes-heading">{icon(Icon::Workflow, "size-5")} <span>{t.s("recipes-title", "Recipes")}</span></h2>
            <p class="sw-note">
                {t
                    .with(
                        "recipes-blurb",
                        "When something happens, do something: post to a Discord channel or notify yourself. Each recipe is rate-limited, and you can keep up to {{max}}.",
                        &[("max", &MOST_RECIPES)],
                    )}
            </p>
            <form class="sw-recipe-new" data-recipe="" data-full=full.then_some("") data-max=MOST_RECIPES.to_string() novalidate="">
                <input
                    data-slot="input"
                    class="sw-input"
                    name="name"
                    maxlength="80"
                    dir="auto"
                    autocomplete="off"
                    aria-label=t.s("recipes-name", "Recipe name")
                    placeholder=t.s("recipes-name", "Recipe name")
                />
                <div class="sw-two">
                    <select data-slot="select" class="sw-input" name="trigger" aria-label=t.s("recipes-when", "When")>
                        <option value="new_follower">{t.s("recipes-t-follower", "When someone follows me")}</option>
                        <option value="new_pb">{t.s("recipes-t-pb", "When I set a personal best")}</option>
                        <option value="price_below">{t.s("recipes-t-price", "When a market item drops below…")}</option>
                    </select>
                    <select data-slot="select" class="sw-input" name="action" aria-label=t.s("recipes-then", "Then")>
                        <option value="dm_self">{t.s("recipes-a-notify", "Notify me")}</option>
                        <option value="discord_webhook">{t.s("recipes-a-discord", "Post to a Discord webhook")}</option>
                    </select>
                </div>
                <select data-slot="select" class="sw-input" name="game" aria-label=t.s("recipes-game", "Game") data-when="new_pb" hidden="">
                    {options(t.s("recipes-pickGame", "Pick a game"), choices.games)}
                </select>
                <div class="sw-two" data-when="price_below" hidden="">
                    <select data-slot="select" class="sw-input" name="item" aria-label=t.s("recipes-item", "Item")>
                        {options(t.s("recipes-pickItem", "Pick an item"), choices.items)}
                    </select>
                    <input
                        data-slot="input"
                        class="sw-input"
                        name="price"
                        type="number"
                        min="1"
                        inputmode="numeric"
                        aria-label=t.s("recipes-price", "Price in coins")
                        placeholder=t.s("recipes-price", "Price in coins")
                    />
                </div>
                <input
                    data-slot="input"
                    class="sw-input"
                    name="discord"
                    maxlength="300"
                    dir="ltr"
                    autocomplete="off"
                    aria-label=t.s("recipes-discordUrl", "Discord webhook URL")
                    placeholder="https://discord.com/api/webhooks/…"
                    data-when="discord_webhook"
                    hidden=""
                />
                <div class="sw-row sw-row--end">
                    <button
                        type="submit"
                        data-slot="button"
                        data-variant="default"
                        data-size="sm"
                        class=Variant::Default.class(Size::Sm)
                        disabled=""
                    >
                        {t.s("recipes-create", "Add recipe")}
                    </button>
                </div>
            </form>
            <div data-list="/api/rs/developer-recipes">{cords(recipes)}</div>
        </section>
    })
}

fn badges(t: T, user: &str) -> impl IntoView {
    let rows = [
        (t.s("badges-streak", "Daily streak"), ["/api/badge/", user, "/streak.svg"].concat()),
        (t.s("badges-game", "Game score (replace GAME_ID)"), ["/api/badge/", user, "/GAME_ID.svg"].concat()),
    ]
    .map(|(label, path)| {
        let markdown = ["![", label, "](https://rmhstudios.com", &path, ")"].concat();
        view! {
            <li class="sw-badge">
                <div>
                    <p class="sw-note">{label}</p>
                    <code dir="ltr" tabindex="0" data-markdown=path data-label=label>{markdown}</code>
                </div>
                {icon_button("copy-badge", Icon::Copy, t.s("badges-copy", "Copy Markdown").to_owned(), None)}
            </li>
        }
    })
    .collect_view();
    view! {
        <section class="sw-panel sw-badges" aria-labelledby="badges-heading">
            <h2 id="badges-heading">{icon(Icon::Award, "size-5")} <span>{t.s("badges-title", "Stat badges")}</span></h2>
            <p class="sw-note">
                {t
                    .s(
                        "badges-blurb",
                        "Public SVG badges for your README or site. They show your best score and rank, or your streak, and refresh every few minutes.",
                    )}
            </p>
            <ul>{rows}</ul>
        </section>
    }
}

/// The board with nothing plugged in: what a key could reach, and the way in.
fn signed_out(t: T, facts: &Facts) -> impl IntoView {
    let jacks = facts
        .groups
        .iter()
        .map(|g| {
            view! {
                <li>
                    <span class="sw-jack sw-jack--free" aria-hidden="true"><i></i></span>
                    <span>{g.group.clone()}</span>
                </li>
            }
        })
        .collect_view();
    view! {
        <section class="sw-board sw-out">
            <div class="sw-out__way">
                <h2>{t.s("developer-sign-in", "Sign in to manage developer keys")}</h2>
                <a
                    href="/login?callbackURL=%2Fdeveloper"
                    data-slot="button"
                    data-variant="default"
                    data-size="default"
                    class=Variant::Default.class(Size::Default)
                >
                    {use_t("common").s("sign-in", "Sign in")}
                </a>
            </div>
            <figure class="sw-call">
                <figcaption>{t.s("developer-try-request", "A request")}</figcaption>
                <pre dir="ltr">
                    <code>
                        {format!(
                            "curl https://rmhstudios.com{} \\\n  -H \"Authorization: Bearer $RMH_KEY\"",
                            facts.example.path,
                        )}
                    </code>
                </pre>
                <figcaption>{t.s("developer-try-answer", "Its answer")}</figcaption>
                <pre dir="ltr" tabindex="0">
                    <code>{facts.example.answer.clone()}</code>
                </pre>
            </figure>
            <h3 class="sw-out__can">{t.s("developer-can", "What a key can reach")}</h3>
            <ul class="sw-out__jacks">{jacks}</ul>
        </section>
    }
}

pub fn draw(_: &Address, answers: &Answers) -> Option<Drawn> {
    let facts: Facts = answers.found(answers.0.len().checked_sub(1)?)?;
    let t = use_t("f-devplatform");
    let site = use_t("site");
    let user = use_user();
    let body = match &user {
        None => signed_out(site, &facts).into_any(),
        Some(user) => {
            let keys: Keys = answers.found(0)?;
            // A list that could not be read leaves its section out; the keys are what the page is for.
            let held: Option<Recipes> = answers.found(1);
            view! {
                {board(t, &facts, keys)}
                <div class="sw-under">{recipes(t, held)} {badges(t, &user.id)}</div>
            }
            .into_any()
        }
    };
    drawn(view! {
        <div class="sw-page" data-dev=user.map(|_| "keys") data-shell-wide="">
            <span hidden="" data-shell-margin="off" data-shell-wide=""></span>
            <header class="sw-head">
                <h1>{site.s("developer-title", "Developer API")}</h1>
                <p class="sw-lead">{site.s("developer-plan", "The REST API is available to Pro subscribers and above.")}</p>
                {head_links(site, facts.docs.clone())}
            </header>
            {body}
            {practices()}
        </div>
    })
}
