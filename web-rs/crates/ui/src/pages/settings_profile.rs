//! /settings/profile (`app/routes/_site/settings/profile.tsx` and `components/settings/Profile*`,
//! `components/profile/plus/settings/`, `components/gifting/BirthdaySettings.tsx`): what a member wears, the links on
//! their profile, more about them in four tabs, and their birthday. What the controls do is in
//! `browser/profile_settings.rs`, which draws the lists again from the parts at the foot of this file.

use leptos::prelude::*;
use serde::Deserialize;

use super::settings::{self, module};
use super::settings_acts::{encoded, signed_out};
use super::{Answers, Drawn, drawn, store};
use crate::address::Address;
use crate::calc::html::esc;
use crate::i18n::{Locale, use_t};
use crate::icons::{Icon, icon};
use crate::layout::early;
use crate::link::localized;
use crate::ui::button::{DEFAULT_SM, GHOST_SM, PRIMARY_SM};
use crate::ui::history::{switch_class, thumb_class};
use crate::viewer::use_user;

/* ── What is asked ───────────────────────────────────────────────────────── */

pub fn asks(_: &Address) -> Vec<String> {
    ["/api/shop", "/api/profile-links", "/api/profile/plus", "/api/profile/top-four", "/api/birthday"]
        .map(str::to_owned)
        .to_vec()
}

pub fn owned_asks(_: &Address) -> Vec<String> {
    vec!["/api/shop".to_owned()]
}

pub fn links_asks(_: &Address) -> Vec<String> {
    vec!["/api/profile-links".to_owned()]
}

pub fn top_asks(_: &Address) -> Vec<String> {
    vec!["/api/profile/top-four".to_owned()]
}

fn gallery_ask(address: &Address) -> String {
    let sort = if address.query("sort") == Some("popular") { "popular" } else { "new" };
    let cursor = address.query("cursor").map(|c| ["&cursor=", &encoded(c)].concat()).unwrap_or_default();
    ["/api/stamps?sort=", sort, &cursor].concat()
}

/// The stamps: mine, the wall (`id` is the reader's own, which the API would tell anyone) and everyone's.
pub fn stamps_asks(address: &Address) -> Vec<String> {
    let id = address.query("id").unwrap_or_default();
    vec![gallery_ask(address), "/api/stamps/mine".to_owned(), ["/api/profile/", &encoded(id), "/stamps"].concat()]
}

pub fn gallery_asks(address: &Address) -> Vec<String> {
    vec![gallery_ask(address)]
}

/// What the build handed over (`profileSettings()` in `scripts/web-rs/data.ts`), beside what the store takes from it.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Built {
    months: std::collections::HashMap<String, Vec<String>>,
    /// Kind, id and title.
    top_four: Vec<(String, String, String)>,
}

fn built(answers: &Answers) -> Option<Built> {
    answers.found(answers.0.len().checked_sub(1)?)
}

/* ── Cosmetics ───────────────────────────────────────────────────────────── */

/// THEME first: it shows the most on a profile. A site theme is worn from Appearance.
const KINDS: &[(&str, &str, &str)] = &[
    ("THEME", "shop-kind-profile-theme", "Profile themes"),
    ("NAME_COLOR", "shop-kind-name-color", "Name colors"),
    ("AVATAR_FRAME", "shop-kind-avatar-frame", "Frames"),
    ("BADGE", "shop-kind-badge", "Badges"),
    ("POST_FLAIR", "shop-kind-post-flair", "Flair"),
    ("BANNER", "shop-kind-banner", "Banners"),
    ("PET", "shop-kind-pet", "Pets"),
];

fn cosmetics(answers: &Answers) -> Option<AnyView> {
    let t = use_t("feed");
    let (ctx, items) = store::context(answers)?;
    let mut owned: Vec<_> = items.iter().filter(|i| i.owned && i.kind != "SITE_THEME").collect();
    if owned.is_empty() {
        return Some(
            view! {
                <div class="desk-none prof-bare">
                    <p>{icon(Icon::Sparkles, "prof-mark")}<b>{t.s("profile-cosmetics-empty-title", "No cosmetics yet")}</b></p>
                    <p>{t.s("profile-cosmetics-empty-desc", "Buy name colors, badges, frames, banners and premium themes with coins, then equip them here.")}</p>
                    <p><a class=DEFAULT_SM href=localized("/store?tab=shop")>{t.s("profile-cosmetics-empty-cta", "Go to the shop")}</a></p>
                </div>
            }
            .into_any(),
        );
    }
    owned.sort_by_key(|i| (ctx.rank(&i.rarity), i.name.to_lowercase()));
    let sections = KINDS
        .iter()
        .filter_map(|&(kind, key, english)| {
            let tiles = owned
                .iter()
                .filter(|i| i.kind == kind)
                .map(|item| {
                    let name: &[(&str, &dyn std::fmt::Display)] = &[("name", &item.name)];
                    let (label, done, word) = if item.equipped {
                        (
                            t.with("profile-cosmetics-unequip-label", "Unequip {{name}}", name),
                            t.with("profile-cosmetics-unequipped-toast", "Unequipped {{name}}", name),
                            t.s("profile-cosmetics-equipped", "Equipped"),
                        )
                    } else {
                        (
                            t.with("profile-cosmetics-equip-label", "Equip {{name}}", name),
                            t.with("profile-cosmetics-equipped-toast", "Equipped {{name}}", name),
                            t.s("profile-cosmetics-equip", "Equip"),
                        )
                    };
                    view! {
                        <li class="prof-thing" data-on=item.equipped.then_some("")>
                            <span class="prof-picture" aria-hidden="true" inner_html=ctx.picture(item)></span>
                            <span class="prof-thing__name"><bdi>{item.name.clone()}</bdi></span>
                            <span class="prof-rarity" inner_html=ctx.rarity_mark(&item.rarity)></span>
                            <button
                                type="button"
                                class=if item.equipped { PRIMARY_SM } else { DEFAULT_SM }
                                aria-pressed=if item.equipped { "true" } else { "false" }
                                aria-label=label.into_owned()
                                data-equip=item.id.clone()
                                data-on=if item.equipped { "false" } else { "true" }
                                data-done=done.into_owned()
                            >
                                {item.equipped.then(|| icon(Icon::Check, "size-4"))}
                                {word}
                            </button>
                        </li>
                    }
                })
                .collect::<Vec<_>>();
            (!tiles.is_empty()).then(|| {
                view! {
                    <section class="desk-module" aria-label=t.s(key, english)>
                        <h2 class="desk-module__name">{t.s(key, english)}</h2>
                        <ul class="prof-things">{tiles}</ul>
                    </section>
                }
            })
        })
        .collect_view();
    Some(sections.into_any())
}

/* ── Links ───────────────────────────────────────────────────────────────── */

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Link {
    id: String,
    url: String,
    label: Option<String>,
    verified_at: Option<String>,
}

#[derive(Deserialize, Default)]
struct Links {
    links: Vec<Link>,
}

/// `MAX_PROFILE_LINKS`.
const MOST_LINKS: usize = 5;

/// `linkDisplayLabel`.
fn link_name(link: &Link) -> String {
    if let Some(label) = link.label.clone().filter(|l| !l.is_empty()) {
        return label;
    }
    let Ok(at) = url::Url::parse(&link.url) else { return link.url.clone() };
    let host = at.host_str().unwrap_or_default().trim_start_matches("www.").to_owned();
    match at.path().split('/').find(|part| !part.is_empty()) {
        Some(first) => [&host, "/", first].concat(),
        None => host,
    }
}

/// `safeHref`.
fn safe(to: &str) -> String {
    let web = url::Url::parse(to).is_ok_and(|at| matches!(at.scheme(), "http" | "https"));
    if web { to.to_owned() } else { "#".to_owned() }
}

/// The list and whether it is full.
fn link_list(links: Vec<Link>) -> AnyView {
    let t = use_t("feed");
    let full = links.len() >= MOST_LINKS;
    let list = if links.is_empty() {
        view! { <p class="desk-empty">{t.s("links-empty", "No links yet.")}</p> }.into_any()
    } else {
        let rows = links
            .into_iter()
            .map(|link| {
                let verified = link.verified_at.is_some();
                let rel = if verified { "me nofollow ugc noopener noreferrer" } else { "nofollow ugc noopener noreferrer" };
                let word = if verified { t.s("links-recheck", "Re-check") } else { t.s("links-verify", "Verify") };
                view! {
                    <li class="desk-item">
                        <span class="desk-row__text">
                            <a class="desk-item__name" href=safe(&link.url) target="_blank" rel=rel><bdi>{link_name(&link)}</bdi></a>
                            <span class="desk-item__meta" dir="ltr">{link.url.clone()}</span>
                        </span>
                        {verified.then(|| view! {
                            <span class="prof-verified" role="img" aria-label=t.s("links-verified-label", "Domain verified")>
                                {icon(Icon::BadgeCheck, "size-5")}
                                <span aria-hidden="true">{t.s("links-verified-label", "Domain verified")}</span>
                            </span>
                        })}
                        <span class="desk-item__do">
                            <button type="button" class=DEFAULT_SM data-verify=link.id.clone()>
                                {icon(Icon::RefreshCw, "size-4")}
                                {word}
                            </button>
                            <button type="button" class=GHOST_SM aria-label=t.s("links-remove-aria", "Remove link") data-unlink=link.id>
                                {icon(Icon::Trash2, "size-4")}
                            </button>
                        </span>
                    </li>
                }
            })
            .collect_view();
        view! { <ul class="desk-list">{rows}</ul> }.into_any()
    };
    view! {
        <div data-links="" data-full=full.then_some("")>
            {list}
            {full.then(|| view! { <p class="desk-note desk-item">{t.s("links-limit", "You have reached the five-link limit.")}</p> })}
        </div>
    }
    .into_any()
}

fn links_module(links: Vec<Link>, handle: Option<&str>) -> impl IntoView + use<> {
    let t = use_t("feed");
    let full = links.len() >= MOST_LINKS;
    let back = handle.map(|handle| {
        let code = ["<a rel=\"me\" href=\"https://rmhstudios.com/u/", handle, "\">RMH Studios</a>"].concat();
        view! {
            <p class="desk-item prof-back">
                <span class="desk-item__meta">{t.s("links-backlink-hint", "Put this on your own page:")}</span>
                <code class="desk-item__text" dir="ltr">{code}</code>
            </p>
        }
    });
    module(
        "links",
        t.s("links-title", "Profile links"),
        view! {
            <p class="desk-note desk-item">
                {t.s("links-description", "Up to five links on your profile. Add a rel=\"me\" link back to your profile from a page you control and we will show a check beside it — it says you control that domain, nothing more.")}
            </p>
            {back}
            {link_list(links)}
            <form class="desk-item prof-form" data-add-link="">
                <label class="prof-field prof-field--wide">
                    <span>{t.s("links-url-label", "URL")}</span>
                    <input class="desk-input" type="url" name="url" inputmode="url" placeholder="https://example.com" maxlength="300" disabled=full />
                </label>
                <label class="prof-field">
                    <span>{t.s("links-label-label", "Label")}</span>
                    <input class="desk-input" name="label" placeholder=t.s("links-label-placeholder", "Optional") maxlength="60" disabled=full />
                </label>
                <button type="submit" class=PRIMARY_SM disabled="">{icon(Icon::Plus, "size-4")}{t.s("links-add", "Add link")}</button>
            </form>
        },
    )
}

/* ── More about you ──────────────────────────────────────────────────────── */

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Plus {
    pronouns: Option<String>,
    timezone: Option<String>,
    now_text: Option<String>,
    counter_enabled: bool,
    endorsements_enabled: bool,
    pronunciation_url: Option<String>,
}

/// `PRONOUNS_MAX`, `NOW_MAX`, `NOW_STALE_DAYS`.
const PRONOUNS_MAX: &str = "40";
const NOW_MAX: usize = 500;
const STALE_DAYS: usize = 60;

fn flag(key: &'static str, name: &'static str, hint: &'static str, on: bool) -> impl IntoView {
    let named = ["desk-n-", key].concat();
    let told = ["desk-h-", key].concat();
    let t = use_t("feed");
    let (word_on, word_off) = (t.s("settings-switch-on", "On"), t.s("settings-switch-off", "Off"));
    view! {
        <div class="desk-row">
            <div class="desk-row__text">
                <span class="desk-row__name" id=named.clone()>{name}</span>
                <span class="desk-row__hint" id=told.clone()>{hint}</span>
            </div>
            <div class="desk-row__control">
                <span class="desk-switch">
                    <span class="desk-state" aria-hidden="true" data-on=word_on data-off=word_off>{if on { word_on } else { word_off }}</span>
                    <button
                        type="button"
                        role="switch"
                        aria-checked=if on { "true" } else { "false" }
                        aria-labelledby=named
                        aria-describedby=told
                        data-flag=key
                        data-slot="switch"
                        class=switch_class(on)
                    >
                        <span aria-hidden="true" class=thumb_class(on)></span>
                    </button>
                </span>
            </div>
        </div>
    }
}

fn about(plus: Plus) -> impl IntoView {
    let t = use_t("f-profile-plus");
    let pronouns = plus.pronouns.unwrap_or_default();
    let zone = plus.timezone.unwrap_or_default();
    let now = plus.now_text.unwrap_or_default();
    let clip = plus.pronunciation_url;
    let zones = [
        ["<option value=\"\">", &esc(t.s("timezone-none", "Don't share")), "</option>"].concat(),
        if zone.is_empty() {
            String::new()
        } else {
            ["<option value=\"", &esc(&zone), "\" selected>", &esc(&zone.replace('_', " ")), "</option>"].concat()
        },
    ]
    .concat();
    let stale = t
        .count(
            "now-hint",
            "It greys out if you don’t update it for {{days}} day.",
            "It greys out if you don’t update it for {{days}} days.",
            STALE_DAYS,
        )
        .replace("{{days}}", &STALE_DAYS.to_string());
    let length = now.encode_utf16().count();
    let record = if clip.is_some() { t.s("pron-rerecord", "Record again") } else { t.s("pron-record", "Record (5 s)") };
    view! {
        <div class="desk-rows" data-identity="">
            <div class="desk-item prof-form" id="plus-pronouns-row">
                <label class="prof-field prof-field--wide">
                    <span>{t.s("pronouns-label", "Pronouns")}</span>
                    <input id="plus-pronouns" class="desk-input" dir="auto" maxlength=PRONOUNS_MAX placeholder=t.s("pronouns-placeholder", "they/them") value=pronouns data-plus="pronouns" />
                </label>
                <p class="desk-item__meta desk-item__more">{t.s("pronouns-hint", "Optional. Shown in your profile header.")}</p>
            </div>
            <div class="desk-item prof-form">
                <span class="prof-field prof-field--wide"><span>{t.s("pron-label", "How to say your name")}</span></span>
                <span class="desk-item__do" data-voice="" data-url=clip.clone()>
                    <button type="button" class=DEFAULT_SM data-voice-act="record">{icon(Icon::Mic, "size-4")}<span data-record-word="">{record}</span></button>
                    <button type="button" class=DEFAULT_SM data-voice-act="stop" hidden="">{icon(Icon::Square, "size-4")}<span data-stop-word=""></span></button>
                    <button type="button" class=GHOST_SM data-voice-act="play" aria-label=t.s("pron-play", "Play") hidden=clip.is_none()>{icon(Icon::Volume2, "size-4")}</button>
                    <button type="button" class=GHOST_SM data-voice-act="remove" aria-label=t.s("pron-remove", "Remove") hidden=clip.is_none()>{icon(Icon::Trash2, "size-4")}</button>
                </span>
                <p class="desk-item__meta desk-item__more">{t.s("pron-hint", "A 5-second clip. A play button appears in your profile header.")}</p>
            </div>
            <div class="desk-item prof-form">
                <label class="prof-field prof-field--wide">
                    <span>{t.s("timezone-label", "Local time")}</span>
                    <select id="plus-timezone" data-slot="select" class="desk-select" data-plus="timezone" inner_html=zones></select>
                </label>
                <button type="button" class=DEFAULT_SM data-zone-here="">{t.s("timezone-detect", "Use this device's zone")}</button>
                <p class="desk-item__meta desk-item__more" data-zone-preview="">
                    {t.s("timezone-hint", "Optional. Shows your current local time on your profile and in DMs, so people know when not to ping you.")}
                </p>
            </div>
            <div class="desk-item prof-form">
                <label class="prof-field prof-field--wide">
                    <span>{t.s("now-label", "Now")}</span>
                    <textarea id="plus-now" class="desk-input" rows="4" maxlength=NOW_MAX.to_string() data-plus="nowText" dir="auto" placeholder=t.s("now-placeholder", "What are you working on, playing, reading these days? Links are fine.")>{now}</textarea>
                </label>
                <p class="desk-item__meta desk-item__more prof-counted">
                    <span>{stale}</span>
                    <span><span data-now-count="">{length}</span>"/"{NOW_MAX}</span>
                </p>
            </div>
            {flag("endorse", t.s("endorse-switch", "Let members endorse my skills"), t.s("endorse-switch-hint", "Adds a Skills block to your profile."), plus.endorsements_enabled)}
            {flag("counter", t.s("counter-switch", "Show a visitor counter"), t.s("counter-switch-hint", "A retro hit counter. Each visitor counts once a day."), plus.counter_enabled)}
            <p class="desk-note desk-item" role="status" aria-live="polite" data-identity-said="">
                {t.s("identity-autosave-hint", "Changes save automatically.")}
            </p>
        </div>
    }
}

/* ── Top four ────────────────────────────────────────────────────────────── */

#[derive(Deserialize, Default)]
struct Pick {
    kind: String,
    id: String,
}

#[derive(Deserialize, Default)]
struct Picks {
    #[serde(default)]
    items: Vec<Pick>,
}

fn top_four(picks: Picks, choices: &[(String, String, String)]) -> impl IntoView + use<> {
    let t = use_t("f-profile-plus");
    let held: Vec<String> = picks.items.iter().map(|p| [&p.kind, ":", &p.id].concat()).collect();
    // What is no longer in the catalogue is not shown, and not sent back.
    let mut seen = Vec::new();
    let picked: Vec<_> = held
        .iter()
        .filter_map(|key| {
            let found = choices.iter().find(|(kind, id, _)| [kind, ":", id].concat() == *key)?;
            (!seen.contains(&key)).then(|| {
                seen.push(key);
                (key.clone(), found.2.clone())
            })
        })
        .take(4)
        .collect();
    let count = picked.len();
    let rows = picked
        .iter()
        .enumerate()
        .map(|(at, (key, title))| {
            view! {
                <li class="desk-item" data-pick-key=key.clone()>
                    <span class="prof-rank" aria-hidden="true">{at + 1}</span>
                    <span class="desk-item__word prof-title">{title.clone()}</span>
                    <span class="desk-item__do">
                        <button type="button" class=GHOST_SM aria-label=t.s("top-four-up", "Move up") data-move="-1" data-key=["up-", key].concat() disabled=at == 0>{icon(Icon::ArrowUp, "size-4")}</button>
                        <button type="button" class=GHOST_SM aria-label=t.s("top-four-down", "Move down") data-move="1" data-key=["down-", key].concat() disabled=at + 1 == count>{icon(Icon::ArrowDown, "size-4")}</button>
                        <button type="button" class=GHOST_SM aria-label=t.s("top-four-remove", "Remove") data-drop="" data-key=["drop-", key].concat()>{icon(Icon::X, "size-4")}</button>
                    </span>
                </li>
            }
        })
        .collect_view();
    let add = (count < 4).then(|| {
        let word = t.s("top-four-add", "Add a game or app…");
        let (game, app) = (t.s("kind-game", "Game"), t.s("kind-app", "App"));
        let mut options = ["<option value=\"\">", &esc(word), "</option>"].concat();
        for (kind, id, title) in choices {
            let key = [kind, ":", id].concat();
            if held.contains(&key) {
                continue;
            }
            let said = if kind == "game" { game } else { app };
            options.push_str(&["<option value=\"", &esc(&key), "\">", &esc(title), " · ", &esc(said), "</option>"].concat());
        }
        view! { <div class="desk-item"><select data-slot="select" class="desk-select" aria-label=word data-add-pick="" data-key="add-pick" inner_html=options></select></div> }
    });
    view! {
        <ol class="desk-list" data-picks=held.join(" ")>{rows}</ol>
        {add}
    }
}

/* ── Stamps ──────────────────────────────────────────────────────────────── */

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Stamp {
    id: String,
    name: String,
    image_url: String,
    width: u32,
    height: u32,
    #[serde(default, rename = "onMyWall")]
    on_my_wall: bool,
}

#[derive(Deserialize, Default)]
struct Stamps {
    stamps: Vec<Stamp>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Gallery {
    stamps: Vec<Stamp>,
    next_cursor: Option<String>,
}

/// `STAMP_MAX_CREATED`, `STAMP_WALL_CAP`, `STAMP_MAX_EDGE`, `STAMP_NAME_MAX`.
const MOST_MADE: usize = 12;
const WALL: usize = 50;
const EDGE: usize = 176;

fn stamp(stamp: &Stamp) -> impl IntoView + use<> {
    let grain = if stamp.width <= 64 { "image-rendering:pixelated" } else { "image-rendering:auto" };
    view! {
        <img class="prof-stamp" src=stamp.image_url.clone() alt=stamp.name.clone() width=stamp.width height=stamp.height loading="lazy" decoding="async" style=grain />
    }
}

fn gallery_rows(list: &[Stamp]) -> impl IntoView + use<> {
    let t = use_t("f-profile-plus");
    list.iter()
        .map(|s| {
            let word = if s.on_my_wall { t.s("stamp-on-wall", "On your wall") } else { t.s("stamp-add-short", "Add") };
            view! {
                <li class="prof-thing" data-stamp=s.id.clone()>
                    {stamp(s)}
                    <span class="prof-thing__name"><bdi>{s.name.clone()}</bdi></span>
                    <button type="button" class=if s.on_my_wall { PRIMARY_SM } else { DEFAULT_SM } aria-pressed=if s.on_my_wall { "true" } else { "false" } data-wall=s.id.clone() data-key=["wall-", &s.id].concat()>
                        {(!s.on_my_wall).then(|| icon(Icon::Plus, "size-4"))}
                        {word}
                    </button>
                </li>
            }
        })
        .collect_view()
}

fn next(cursor: Option<String>) -> Option<impl IntoView> {
    let t = use_t("f-profile-plus");
    cursor.map(|cursor| {
        view! { <button type="button" class=DEFAULT_SM data-stamp-more=cursor data-key="stamp-more">{t.s("stamp-more", "Show more")}</button> }
    })
}

/// What I made and what is on my wall, which a change on the wall or a new stamp draws again.
fn stamp_top(mine: &[Stamp], wall: &[Stamp]) -> impl IntoView + use<> {
    let t = use_t("f-profile-plus");
    let made = mine
        .iter()
        .map(|s| {
            let label = t.with("stamp-delete", "Delete {{name}}", &[("name", &s.name)]).into_owned();
            view! {
                <li class="prof-thing">
                    {stamp(s)}
                    <span class="prof-thing__name"><bdi>{s.name.clone()}</bdi></span>
                    <button type="button" class=GHOST_SM aria-label=label data-unmake=s.id.clone() data-key=["unmake-", &s.id].concat()>{icon(Icon::Trash2, "size-4")}</button>
                </li>
            }
        })
        .collect_view();
    let worn = wall
        .iter()
        .map(|s| {
            let label = t.with("stamp-take-off", "Remove {{name}} from my wall", &[("name", &s.name)]).into_owned();
            view! {
                <li class="prof-pin">
                    {stamp(s)}
                    <button type="button" class=GHOST_SM aria-label=label data-take-off=s.id.clone() data-key=["off-", &s.id].concat()>{icon(Icon::X, "size-4")}</button>
                </li>
            }
        })
        .collect_view();
    let quota =
        t.with("stamp-quota", "{{used}} of {{max}} made", &[("used", &mine.len()), ("max", &MOST_MADE)]).into_owned();
    let title = t
        .count("stamp-wall-title", "Your wall ({{count}}/{{max}})", "Your wall ({{count}}/{{max}})", wall.len())
        .replace("{{count}}", &wall.len().to_string())
        .replace("{{max}}", &WALL.to_string());
    view! {
        <div data-stamp-top="" data-made=mine.len()>
            <p class="desk-item__meta desk-item">{quota}</p>
            {(!mine.is_empty()).then(|| view! { <ul class="prof-things">{made}</ul> })}
            <h3 class="desk-item prof-sub">{title}</h3>
            {if wall.is_empty() {
                view! { <p class="desk-empty">{t.s("stamp-wall-empty", "Nothing on your wall yet. Collect some below.")}</p> }.into_any()
            } else {
                view! { <ul class="prof-wall">{worn}</ul> }.into_any()
            }}
        </div>
    }
}

/// The whole tab, fetched when it is first opened.
pub fn stamps(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("f-profile-plus");
    // A list that did not come is empty, as React has it.
    let gallery: Option<Gallery> = answers.found(0);
    let mine: Stamps = answers.found(1).unwrap_or_default();
    let wall: Stamps = answers.found(2).unwrap_or_default();
    let popular = address.query("sort") == Some("popular");
    let (list, cursor) = gallery.map(|g| (g.stamps, g.next_cursor)).unwrap_or_default();
    let hint = t
        .with(
            "stamp-make-hint",
            "PNG, GIF or WebP, up to {{edge}}×{{edge}} pixels. Think tiny badge or 88×31 button.",
            &[("edge", &EDGE)],
        )
        .into_owned();
    let sorts = [
        ("new", t.s("stamp-sort-new", "Newest"), !popular),
        ("popular", t.s("stamp-sort-popular", "Popular"), popular),
    ]
    .map(|(value, label, on)| {
        view! {
            <label class="desk-choice">
                <input type="radio" name="stamp-sort" value=value checked=on />
                <span>{label}</span>
            </label>
        }
    });
    drawn(view! {
        <h3 class="desk-item prof-sub">{t.s("stamp-make", "Make a stamp")}</h3>
        <p class="desk-item__meta desk-item">{hint}</p>
        <form class="desk-item prof-form" data-make-stamp="">
            <label class="prof-field prof-field--wide">
                <span>{t.s("stamp-name", "Name")}</span>
                <input class="desk-input" name="name" maxlength="40" />
            </label>
            <label class="prof-field prof-field--wide">
                <span>{t.s("stamp-image", "Image")}</span>
                <input class="desk-input" type="file" name="image" accept="image/png,image/gif,image/webp" />
            </label>
            <button type="submit" class=PRIMARY_SM disabled="">{icon(Icon::Upload, "size-4")}{t.s("stamp-create", "Create stamp")}</button>
        </form>
        {stamp_top(&mine.stamps, &wall.stamps)}
        <h3 class="desk-item prof-sub">{t.s("stamp-browse", "Collect stamps")}</h3>
        <div class="desk-item">
            <div class="desk-choices" role="radiogroup" aria-label=t.s("stamp-sort", "Sort stamps")>{sorts}</div>
        </div>
        <div data-gallery-rows="">
            {if list.is_empty() {
                view! { <p class="desk-empty">{t.s("stamp-gallery-empty", "No stamps yet. Be the first to make one.")}</p> }.into_any()
            } else {
                view! { <ul class="prof-things">{gallery_rows(&list)}</ul> }.into_any()
            }}
            <div class="desk-item" data-stamp-next="">{next(cursor)}</div>
        </div>
    })
}

/// The next of everyone's stamps.
pub fn stamps_more(_: &Address, answers: &Answers) -> Option<Drawn> {
    let gallery: Gallery = answers.found(0)?;
    drawn(view! {
        <ul>{gallery_rows(&gallery.stamps)}</ul>
        <div data-stamp-next="">{next(gallery.next_cursor)}</div>
    })
}

/* ── The card and the rings ──────────────────────────────────────────────── */

fn share(who: &str) -> impl IntoView + use<> {
    let t = use_t("f-profile-plus");
    let card = ["/api/profile/", &encoded(who), "/card"].concat();
    view! {
        <h3 class="desk-item prof-sub">{t.s("card-title", "Your profile card")}</h3>
        <p class="desk-item__meta desk-item">{t.s("card-qr", "An image with a QR code that opens your profile.")}</p>
        <div class="desk-item">
            <img class="prof-card" data-src=card.clone() alt=t.s("card-alt", "Your profile card with a QR code") width="1200" height="630" />
        </div>
        <div class="desk-item">
            <a class=DEFAULT_SM href=[&card, "?download=1"].concat() download="">{icon(Icon::Download, "size-4")}{t.s("card-download", "Download PNG")}</a>
        </div>
        <h3 class="desk-item prof-sub">{t.s("rings-title", "Webrings")}</h3>
        <p class="desk-item__meta desk-item">
            {t.s("rings-description", "Join a ring of members who share your thing, or start your own. Rings you join show a previous / next strip on your profile.")}
        </p>
        <div class="desk-item">
            <a class=DEFAULT_SM href=localized("/rings")>{icon(Icon::Link2, "size-4")}{t.s("rings-open", "Browse webrings")}</a>
        </div>
    }
}

fn more_about(
    plus: Plus,
    picks: Picks,
    choices: &[(String, String, String)],
    id: &str,
    who: &str,
) -> impl IntoView + use<> {
    let t = use_t("f-profile-plus");
    let tabs = [
        ("about", t.s("tab-about", "About you")),
        ("top-four", t.s("tab-top-four", "Top four")),
        ("stamps", t.s("tab-stamps", "Stamps")),
        ("share", t.s("tab-share", "Card & rings")),
    ]
    .map(|(value, label)| {
        view! {
            <label class="desk-choice">
                <input type="radio" name="plus-tab" value=value checked={value == "about"} />
                <span>{label}</span>
            </label>
        }
    });
    let waiting = view! {
        <div class="desk-wait" aria-busy="true"><span class="wait" data-slot="skeleton"></span></div>
    };
    module(
        "plus",
        t.s("plus-title", "More about you"),
        view! {
            <p class="desk-note desk-item">{t.s("plus-subtitle", "Everything here is optional, and each piece appears on your profile only once you set it.")}</p>
            <div class="prof-tabs">
                <div class="desk-item">
                    <div class="desk-choices" role="radiogroup" aria-label=t.s("plus-sections", "Profile sections")>{tabs}</div>
                </div>
                <div data-panel="about" id="plus-about">{about(plus)}</div>
                <div data-panel="top-four" id="plus-top-four">
                    <div data-top-four="">{top_four(picks, choices)}</div>
                    <p class="desk-note desk-item" role="status" aria-live="polite" data-top-said="">
                        {t.s("top-four-autosave-hint", "Changes save automatically.")}
                    </p>
                </div>
                <div data-panel="stamps" id="plus-stamps"><div data-stamps=id.to_owned()>{waiting}</div></div>
                <div data-panel="share" id="plus-share">{share(who)}</div>
            </div>
        },
    )
}

/* ── Birthday ────────────────────────────────────────────────────────────── */

#[derive(Deserialize)]
struct Day {
    month: u32,
    day: u32,
}

#[derive(Deserialize, Default)]
struct Birthday {
    birthday: Option<Day>,
}

fn birthday(said: Birthday, months: &[String]) -> impl IntoView + use<> {
    let t = use_t("f-gifting");
    let chosen = |on: bool| if on { " selected" } else { "" };
    let (month, day) = said.birthday.as_ref().map_or((0, 0), |b| (b.month, b.day));
    let mut month_options = ["<option value=\"\">", &esc(t.s("birthday-month", "Month")), "</option>"].concat();
    for (at, name) in months.iter().enumerate() {
        let n = at as u32 + 1;
        month_options.push_str(
            &["<option value=\"", &n.to_string(), "\"", chosen(n == month), ">", &esc(name), "</option>"].concat(),
        );
    }
    let mut day_options = ["<option value=\"\">", &esc(t.s("birthday-day", "Day")), "</option>"].concat();
    for n in 1..=31 {
        day_options.push_str(
            &["<option value=\"", &n.to_string(), "\"", chosen(n == day), ">", &n.to_string(), "</option>"].concat(),
        );
    }
    let saved = said.birthday.is_some();
    module(
        "birthday",
        t.s("birthday-title", "Birthday"),
        view! {
            <p class="desk-note desk-item">
                {t.s("birthday-desc", "Optional. Share the day and month (never the year): your followers get one nudge and your profile gets confetti that day. Anyone signed in can schedule you a gift for it.")}
            </p>
            <div class="desk-item prof-form" data-birthday="">
                <select data-slot="select" class="desk-select" name="month" aria-label=t.s("birthday-month", "Month") inner_html=month_options></select>
                <select data-slot="select" class="desk-select" name="day" aria-label=t.s("birthday-day", "Day") inner_html=day_options></select>
                <button type="button" class=PRIMARY_SM data-birthday-save="" disabled=!saved>{t.s("birthday-save", "Save")}</button>
                <button type="button" class=GHOST_SM data-birthday-remove="" hidden=!saved>{t.s("birthday-remove", "Stop sharing")}</button>
            </div>
        },
    )
}

/* ── The page ────────────────────────────────────────────────────────────── */

pub fn draw(_: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("feed");
    let user = use_user();
    let title = t.s("profile-cosmetics-title", "Profile customization");
    let body = match user {
        None => {
            signed_out(t.s("profile-cosmetics-signed-out", "Sign in to customize your profile."), "/settings/profile")
                .into_any()
        }
        // Still blocks stand here until the answers are in (`settings::page`).
        Some(_) if early() => ().into_any(),
        Some(user) => {
            let handle = user.handle.clone().filter(|h| !h.is_empty());
            let built = built(answers)?;
            let links: Links = answers.found(1).unwrap_or_default();
            let plus: Plus = answers.found(2)?;
            let picks: Picks = answers.found(3).unwrap_or_default();
            let born: Birthday = answers.found(4).unwrap_or_default();
            let months = built.months.get(Locale::current().code).or_else(|| built.months.get("en"))?;
            let basics = handle.as_deref().map(|handle| {
                module(
                    "basics",
                    t.s("profile-basics-title", "Name, bio and avatar"),
                    view! {
                        <a class="desk-item prof-go" href=localized(&["/u/", &encoded(handle), "?edit=1"].concat())>
                            <span class="desk-row__text">
                                <span class="desk-row__name">{t.s("profile-basics-edit", "Edit on your profile")}</span>
                                <span class="desk-row__hint">{t.s("profile-basics-hint", "Opens the editor on your public page, where you see the result.")}</span>
                            </span>
                            {icon(Icon::ChevronRight, "rtl:-scale-x-100 size-5")}
                        </a>
                    },
                )
            });
            let who = handle.clone().unwrap_or_else(|| user.id.clone());
            view! {
                <div class="prof" data-profile-settings="">
                    {basics}
                    <div data-cosmetics="">{cosmetics(answers)?}</div>
                    {links_module(links.links, handle.as_deref())}
                    {more_about(plus, picks, &built.top_four, &user.id, &who)}
                    {birthday(born, months)}
                </div>
            }
            .into_any()
        }
    };
    settings::private("/settings/profile", settings::page("profile", title, body))
}

/* ── The parts ───────────────────────────────────────────────────────────── */

pub fn owned_part(_: &Address, answers: &Answers) -> Option<Drawn> {
    drawn(cosmetics(answers)?)
}

pub fn links_part(_: &Address, answers: &Answers) -> Option<Drawn> {
    let links: Links = answers.found(0)?;
    drawn(link_list(links.links))
}

pub fn top_part(_: &Address, answers: &Answers) -> Option<Drawn> {
    let picks: Picks = answers.found(0)?;
    let built = built(answers)?;
    drawn(top_four(picks, &built.top_four))
}
