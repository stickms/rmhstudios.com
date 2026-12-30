//! A profile (`/u/:userid`, `components/feed/ProfileColumn.tsx`), drawn as a backstage pass: the front is who, the back
//! is what they did.
//! The showcase is `profile_show.rs` and the guestbook `profile_guestbook.rs`; the editors (`?edit=1`, `?showcase=1`)
//! are the script's (`browser/profile_edit.rs`).

use std::sync::Arc;

use leptos::prelude::*;
use serde::Deserialize;

use super::profile_show::{self, Module, ProfileData, Shown};
use super::{Answers, Drawn, Head, Image, Said};
use crate::address::{Address, segment};
use crate::avatar::{initials_of, proxied};
use crate::dates::{Day, Moment};
use crate::i18n::use_t;
use crate::icons::{Icon, icon};
use crate::link::localized;
use crate::ui::{Badges, PageTabs, Post, PostCard, Size, Tab as Strip, Variant};
use crate::viewer::use_user;

#[derive(Deserialize, Default)]
#[serde(default)]
struct Paint {
    color: Option<String>,
    gradient: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct Cosmetics {
    name_color: Option<Paint>,
    avatar_frame: Option<Paint>,
    theme: Option<Paint>,
    banner: Option<Paint>,
    badge: Option<crate::ui::post::Badge>,
    pet: Option<Pet>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Pet {
    art: Option<String>,
    emoji: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Presence {
    state: String,
    label: Option<String>,
}

#[derive(Deserialize)]
struct Link {
    label: String,
    url: String,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Status {
    emoji: Option<String>,
    text: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct Profile {
    id: String,
    name: Option<String>,
    username: Option<String>,
    handle: Option<String>,
    image: String,
    is_verified: bool,
    is_admin: bool,
    is_bot: bool,
    created_at: String,
    bio: Option<String>,
    location: Option<String>,
    website: Option<String>,
    links: Vec<Link>,
    banner_url: Option<String>,
    show_likes: bool,
    guestbook_mode: Option<String>,
    birthday_today: bool,
    can_see_follow_lists: Option<bool>,
    profile_song_spotify_id: Option<String>,
    profile_song_preview_url: Option<String>,
    profile_song_title: Option<String>,
    profile_song_artist: Option<String>,
    profile_song_album_art: Option<String>,
    status: Option<Status>,
    modules: Vec<Module>,
    pronouns: Option<String>,
    timezone: Option<String>,
    pronunciation_url: Option<String>,
    presence: Presence,
    cosmetics: Option<Cosmetics>,
    follower_count: u64,
    following_count: u64,
    rmhark_count: u64,
    is_following: bool,
    follows_you: bool,
    viewer_has_muted: bool,
    viewer_has_blocked: bool,
    is_own_profile: bool,
    is_member: bool,
    member_count: u64,
    membership_price_coins: Option<u64>,
    tip_goal: Option<f64>,
    tip_goal_label: Option<String>,
    tips_this_month: f64,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct List {
    items: Vec<Post>,
    next_cursor: Option<String>,
    has_more: bool,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct Achievement {
    name: String,
    description: String,
    icon: String,
    tier: String,
    unlocked: bool,
    unlocked_at: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct Stats {
    unlocked: u64,
    total: u64,
    coins_earned: u64,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Achievements {
    achievements: Vec<Achievement>,
    stats: Stats,
}

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Posts,
    Likes,
    Achievements,
    Shelves,
    Kudos,
    Guestbook,
}

impl Tab {
    /// A tab there is none of shows the posts, as React's does.
    fn of(address: &Address) -> Self {
        match address.query("tab") {
            Some("likes") => Self::Likes,
            Some("achievements") => Self::Achievements,
            Some("shelves") => Self::Shelves,
            Some("kudos") => Self::Kudos,
            Some("guestbook") => Self::Guestbook,
            _ => Self::Posts,
        }
    }

    fn id(self) -> &'static str {
        match self {
            Self::Posts => "rmharks",
            Self::Likes => "likes",
            Self::Achievements => "achievements",
            Self::Shelves => "shelves",
            Self::Kudos => "kudos",
            Self::Guestbook => "guestbook",
        }
    }
}

fn who(address: &Address) -> String {
    segment(address.param("userid").trim_start_matches('@'))
}

fn api(id: &str, rest: &str) -> String {
    ["/api/profile/", id, rest].concat()
}

fn list_of(id: &str, likes: bool) -> String {
    api(id, if likes { "/likes?limit=20" } else { "/rmharks?limit=20" })
}

pub fn asks(address: &Address) -> Vec<String> {
    let id = who(address);
    vec![api(&id, ""), list_of(&id, address.query("tab") == Some("likes")), ["/api/achievements/", &id].concat()]
}

fn now() -> Moment {
    Moment::from_ms(
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64),
    )
}

pub fn page(address: &Address, answers: &Answers) -> Option<Drawn> {
    let tab = Tab::of(address);
    let user = use_user();
    let path = ["/u/", &segment(address.param("userid"))].concat();
    let Said::Found(profile) = answers.said::<Profile>(0)? else {
        let head =
            Head { title: "User Not Found | RMH".into(), path, hidden: true, no_canonical: true, ..Head::default() };
        return Some(Drawn { view: missing().into_any(), head: Some(head), status: 404 });
    };
    let guestbook = profile.is_own_profile || profile.guestbook_mode.as_deref().is_some_and(|m| m != "off");
    // A tab this reader is not offered shows the posts, as React's does.
    let tab = match tab {
        Tab::Likes if !(profile.is_own_profile || profile.show_likes) => Tab::Posts,
        Tab::Guestbook if !guestbook => Tab::Posts,
        tab => tab,
    };
    let list: List = match tab {
        Tab::Posts | Tab::Likes => answers.found(1)?,
        _ => List::default(),
    };
    let achievements: Achievements = answers.found(2).unwrap_or_default();
    let mut data: ProfileData = answers.found(3).unwrap_or_default();
    provide_context(Arc::new(std::mem::take(&mut data.badges)));
    let head = head(&profile, address);
    let reader = user.as_ref().map(|user| user.id.as_str());
    let view = view(&profile, &data, tab, &list, &achievements, reader, now());
    Some(Drawn { view: view.into_any(), head: Some(head), status: 200 })
}

fn head(profile: &Profile, address: &Address) -> Head {
    let name = profile.name.as_deref().filter(|n| !n.is_empty()).unwrap_or("Unknown");
    let handle = profile.handle.as_deref().or(profile.username.as_deref()).filter(|h| !h.is_empty());
    let id = handle.map_or_else(|| who(address), segment);
    let path = ["/u/", &id].concat();
    let title = match handle {
        Some(handle) => format!("{name} (@{handle}) | RMH"),
        None => [name, " | RMH"].concat(),
    };
    let description = match profile.bio.as_deref().filter(|bio| !bio.is_empty()) {
        Some(bio) => bio.to_owned(),
        None => [name, "'s profile on RMH"].concat(),
    };
    let mut person = serde_json::json!({
        "@context": "https://schema.org",
        "@type": "Person",
        "name": name,
        "description": description,
        "url": format!("https://rmhstudios.com{path}"),
    });
    if let Some(handle) = handle {
        person["alternateName"] = ["@", handle].concat().into();
    }
    if !profile.image.is_empty() {
        person["image"] = profile.image.clone().into();
    }
    let ground = worn(profile).and_then(crate::calc::hue::of).unwrap_or((f64::from(hue(&profile.id)), 0.16));
    Head {
        title,
        description,
        ground: Some(ground),
        kind: "profile",
        image: Some(Image { url: ["/api/og/profile/", &id].concat(), size: Some((1200, 630)), alt: None }),
        feed: handle.map(|handle| (format!("{name} — posts"), format!("/u/{handle}/rss.xml"))),
        json_ld: vec![person],
        path,
        ..Head::default()
    }
}

fn missing() -> impl IntoView {
    let t = use_t("feed");
    view! {
        <div data-slot="site-main-column" class="pass-gone">
            {petals()}
            <h1 class="pass-gone__title">{t.s("user-not-found", "User not found")}</h1>
            <a href=localized("/") data-slot="button" data-variant="default" class=Variant::Default.class(Size::Default)>{t.s("go-home", "Go Home")}</a>
        </div>
    }
}

/// The mark's six petals.
fn petals() -> AnyView {
    let petal = |turn: u16| {
        view! { <ellipse cx="50" cy="24" rx="13" ry="22" transform=format!("rotate({turn} 50 50)")></ellipse> }
    };
    view! {
        <svg class="pass-mark" viewBox="0 0 100 100" fill="currentColor" aria-hidden="true">
            {[0, 60, 120, 180, 240, 300].map(petal).collect_view()}
        </svg>
    }
    .into_any()
}

/// The colour they chose: their name's, their theme's or their frame's.
fn worn(profile: &Profile) -> Option<&str> {
    let c = profile.cosmetics.as_ref()?;
    [&c.name_color, &c.theme, &c.avatar_frame]
        .into_iter()
        .flatten()
        .find_map(|paint| first_hex(paint.color.as_deref()).or_else(|| first_hex(paint.gradient.as_deref())))
}

/// The person's own colour: the one they chose, or one their id picks, so that everyone has one.
fn colour(profile: &Profile) -> String {
    match worn(profile) {
        Some(hex) => ["--pass-own:", hex].concat(),
        None => format!("--pass-own:oklch(0.55 0.19 {})", hue(&profile.id)),
    }
}

fn first_hex(text: Option<&str>) -> Option<&str> {
    let text = &text?[text?.find('#')?..];
    let end = text[1..].find(|c: char| !c.is_ascii_hexdigit()).map_or(text.len(), |at| at + 1);
    matches!(end, 4 | 7).then(|| &text[..end])
}

pub(super) fn hue(id: &str) -> u32 {
    id.bytes().fold(7u32, |n, b| n.wrapping_mul(31).wrapping_add(b.into())) % 360
}

fn view(
    profile: &Profile,
    data: &ProfileData,
    tab: Tab,
    list: &List,
    achievements: &Achievements,
    reader: Option<&str>,
    now: Moment,
) -> impl IntoView {
    let t = use_t("feed");
    let name = profile
        .name
        .as_deref()
        .filter(|n| !n.is_empty())
        .or(profile.username.as_deref().filter(|n| !n.is_empty()))
        .unwrap_or_else(|| t.s("user", "User"))
        .to_owned();
    let handle = profile.handle.clone().filter(|h| !h.is_empty());
    let address = ["/u/", &segment(handle.as_deref().unwrap_or(&profile.id))].concat();
    // How large the name can be set and still fit.
    let longest = name.split_whitespace().map(|word| word.chars().count()).max().unwrap_or(1);
    let size = match (longest, name.chars().count()) {
        (0..=7, 0..=9) => "xl",
        (0..=11, 0..=26) => "l",
        _ => "m",
    };
    view! {
        <div
            data-slot="site-main-column"
            class="pass-page"
            data-pass=profile.id.clone()
            data-handle=handle.clone()
            data-name=name.clone()
            data-muted=profile.viewer_has_muted.then_some("")
            data-blocked=profile.viewer_has_blocked.then_some("")
            data-own=profile.is_own_profile.then_some("")
            style=colour(profile)
        >
            <span hidden="" data-shell-margin="off" data-shell-wide=""></span>
            <div class="pass-top">
                <button type="button" class="page-heading__back" data-back>
                    {icon(Icon::ArrowLeft, "")}
                    <span>{t.s("back", "Back")}</span>
                </button>
                <button
                    type="button"
                    data-slot="button" data-variant="ghost" class=Variant::Ghost.class(Size::IconSm)
                    data-pass-menu
                    aria-haspopup="menu"
                    aria-expanded="false"
                    aria-label=use_t("profile-reports")
                        .with("more-options-for", "More options for {{name}}", &[("name", &name)])
                        .into_owned()
                >
                    {icon(Icon::MoreHorizontal, "")}
                </button>
            </div>
            <div class="pass">
                <span class="pass-strap" aria-hidden="true"></span>
                {front(profile, data, &name, size, reader, &address)}
                {back(profile, achievements, &address)}
            </div>
            {menu(profile, reader)}
            {showcase(profile, data)}
            {tabs(profile, tab, &address)}
            <div class="pass-body">{body(tab, list, achievements, now)}</div>
        </div>
    }
}

fn face_of(profile: &Profile, name: &str) -> AnyView {
    let frame = profile.cosmetics.as_ref().and_then(|c| c.avatar_frame.as_ref());
    let paint = frame.and_then(|f| f.gradient.as_deref().or(f.color.as_deref()));
    let style = paint.filter(|p| !p.contains(';')).map(|p| ["background:", p].concat());
    let own = !profile.image.is_empty() && profile.image != "/images/social/default_avatar.png";
    let picture = if own {
        view! {
            <img src=proxied(&profile.image, 448) alt=name.to_owned() width="200" height="200" decoding="async" />
        }
        .into_any()
    } else {
        let initials = initials_of(name);
        let initials = if initials.is_empty() { "U".into() } else { initials };
        view! { <span role="img" aria-label=name.to_owned()>{initials}</span> }.into_any()
    };
    let presence = match profile.presence.state.as_str() {
        "online" => Some(("on", use_t("feed").s("presence-online", "Online").to_owned())),
        "away" => Some(("away", use_t("feed").s("pass-away", "Away").to_owned())),
        "in_game" => Some(("on", profile.presence.label.clone().unwrap_or_default())),
        _ => None,
    };
    view! {
        <div class="pass-face" style=style>
            {picture}
            {presence
                .map(|(state, words)| {
                    view! { <span class="pass-face__presence" data-state=state title=words.clone()><span class="sr-only">{words.clone()}</span></span> }
                })}
        </div>
    }
    .into_any()
}

/// The blocks its owner chose. The owner has the box even while it is empty, for the first block to arrive in.
fn showcase(profile: &Profile, data: &ProfileData) -> Option<AnyView> {
    if profile.modules.is_empty() && !profile.is_own_profile {
        return None;
    }
    let shown = Shown {
        id: profile.id.clone(),
        follower_count: profile.follower_count,
        following_count: profile.following_count,
        rmhark_count: profile.rmhark_count,
        status: profile.status.as_ref().map(|s| serde_json::json!({ "emoji": s.emoji, "text": s.text })),
        is_own_profile: profile.is_own_profile,
        modules: profile.modules.clone(),
    };
    let kinds: Vec<&str> = shown.modules.iter().map(|m| m.kind.as_str()).filter(|k| profile_show::fetched(k)).collect();
    let kinds = (!kinds.is_empty()).then(|| kinds.join(","));
    let made = profile_show::made_param(&shown.modules);
    Some(
        view! {
            <div class="pass-show" data-showcase=kinds.unwrap_or_default() data-made=made>
                {profile_show::showcase(&shown, &data.picks, None)}
            </div>
        }
        .into_any(),
    )
}

/// The equipped pet: its painted picture, or its emoji.
fn pet(profile: &Profile, data: &ProfileData) -> Option<AnyView> {
    let pet = profile.cosmetics.as_ref()?.pet.as_ref()?;
    let words = use_t("feed").s("equipped-pet", "Equipped pet");
    let art = pet.art.as_ref().and_then(|art| data.pets.get(art));
    Some(match art {
        Some(svg) => {
            view! { <span class="pass-pet" role="img" aria-label=words title=words inner_html=svg.clone()></span> }
                .into_any()
        }
        None => {
            let emoji = pet.emoji.clone().filter(|e| !e.is_empty())?;
            view! { <span class="pass-pet" title=words>{emoji}</span> }.into_any()
        }
    })
}

fn marks(profile: &Profile) -> AnyView {
    let t = use_t("feed");
    let badge = profile.cosmetics.as_ref().and_then(|c| c.badge.as_ref()).and_then(crate::ui::post::badge);
    let mark = |which, words: &'static str| {
        view! { <span class="pass-tick" role="img" aria-label=words title=words>{icon(which, "")}</span> }
    };
    view! {
        <span class="pass-marks">
            {badge}
            {profile.is_verified.then(|| mark(Icon::BadgeCheck, t.s("verified", "Verified")))}
            {profile.is_admin.then(|| mark(Icon::ShieldCheck, t.s("admin", "Admin")))}
            {profile.is_bot.then(crate::ui::post::automated)}
        </span>
    }
    .into_any()
}

fn front(
    profile: &Profile,
    data: &ProfileData,
    name: &str,
    size: &'static str,
    reader: Option<&str>,
    address: &str,
) -> AnyView {
    let t = use_t("feed");
    let banner = profile.banner_url.as_deref().filter(|b| !b.is_empty()).map(|url| {
        view! { <img class="pass-front__banner" src=proxied(url, 1920) alt="" decoding="async" /> }
    });
    let handle = profile.handle.clone().filter(|h| !h.is_empty());
    let joined = Moment::read(&profile.created_at)
        .map(|at| t.with("joined-date", "Joined {{date}}", &[("date", &at.day(Day::Month))]).into_owned());
    let website = profile.website.clone().filter(|w| !w.is_empty()).map(|url| {
        let shown = url.trim_start_matches("https://").trim_start_matches("http://").trim_end_matches('/').to_owned();
        view! {
            <span class="pass-fact">
                {icon(Icon::Link2, "")}
                <a href=safe(&url) target="_blank" rel="noopener noreferrer"><bdi>{shown}</bdi></a>
            </span>
        }
    });
    let status = profile.status.as_ref().filter(|s| s.emoji.is_some() || s.text.is_some()).map(|s| {
        view! {
            <span class="pass-status" data-slot="status-badge">
                <span aria-hidden="true">{s.emoji.clone()}</span>
                <span>{s.text.clone()}</span>
            </span>
        }
    });
    let featured = handle
        .as_deref()
        .is_some_and(|h| h.eq_ignore_ascii_case("superflameaura"))
        .then(|| view! { <a href=localized("/sohumbum")>"Pledge status"</a> });
    let links = (featured.is_some() || !profile.links.is_empty()).then(|| {
        view! {
            <p class="pass-links" aria-label=t.s("profile-links", "Profile links")>
                {featured}
                {profile
                    .links
                    .iter()
                    .map(|link| {
                        view! { <a href=safe(&link.url) target="_blank" rel="noopener noreferrer">{link.label.clone()}</a> }
                    })
                    .collect_view()}
            </p>
        }
    });
    let count = |value: u64, words: String, list: Option<&'static str>| {
        let body = view! { <b>{value.to_string()}</b> " " <span>{words}</span> };
        match list {
            Some(list) => view! {
                <button type="button" class="pass-count" data-social=list aria-haspopup="dialog">{body}</button>
            }
            .into_any(),
            None => view! { <span class="pass-count">{body}</span> }.into_any(),
        }
    };
    let open = |list: &'static str| (profile.can_see_follow_lists != Some(false)).then_some(list);
    let followers =
        t.count("followers-count-label", "Follower", "Followers", profile.follower_count as usize).into_owned();
    let posts = t.count("rmharks-count-label", "RMHark", "RMHarks", profile.rmhark_count as usize).into_owned();
    view! {
        <header class="pass-front">
            {banner}
            <span class="pass-slot" aria-hidden="true"></span>
            {petals()}
            <div class="pass-id">
                {face_of(profile, name)}
                <div class="pass-who">
                    <h1 class="pass-name" data-size=size dir="auto">{name.to_owned()}</h1>
                    <p class="pass-handle">
                        {handle.map(|h| view! { <bdi dir="ltr">{["@", &h].concat()}</bdi> })}
                        {profile.follows_you.then(|| view! { <span>{t.s("follows-you", "Follows you")}</span> })}
                        {profile
                            .birthday_today
                            .then(|| view! { <span>{use_t("f-gifting").s("birthday-today", "It's their birthday today")}</span> })}
                        {marks(profile)}
                        {pet(profile, data)}
                    </p>
                    <p class="t-meta" data-away hidden></p>
                </div>
                {song(profile)}
            </div>
            {profile.bio.clone().filter(|b| !b.is_empty()).map(|bio| view! { <p class="pass-bio" dir="auto">{bio}</p> })}
            {(profile.is_own_profile && profile.bio.as_deref().is_none_or(str::is_empty))
                .then(|| {
                    view! {
                        <a class="pass-addbio" href=localized(&[address, "?edit=1"].concat()) data-profile-edit>
                            {t.s("add-profile-bio", "Add a bio so people know what you make and love.")}
                        </a>
                    }
                })}
            {extras(profile, name)}
            <div class="pass-facts">
                {profile
                    .location
                    .clone()
                    .filter(|l| !l.is_empty())
                    .map(|l| view! { <span class="pass-fact">{icon(Icon::MapPin, "")} <bdi>{l}</bdi></span> })}
                {website}
                {joined.map(|words| view! { <span class="pass-fact">{icon(Icon::CalendarDays, "")} <span dir="auto">{words}</span></span> })}
                {status}
            </div>
            {links}
            <div class="pass-stats" aria-label=t.s("profile-stats", "Profile stats")>
                {count(profile.follower_count, followers, open("followers"))}
                {count(profile.following_count, t.s("following-label", "Following").into(), open("following"))}
                {count(profile.rmhark_count, posts, None)}
            </div>
            <div class="pass-acts">
                {acts(profile, reader, address)}
                <button type="button" class="pass-turn" data-turn aria-expanded="false" aria-controls="pass-back">
                    {icon(Icon::RotateCw, "")}
                    <span>{t.s("pass-turn", "Turn over")}</span>
                </button>
            </div>
            <p role="alert" class="pass-error" data-error hidden></p>
        </header>
    }
    .into_any()
}

/// `safeHref` (`lib/url-safety.ts`): a web or mail address, or nothing.
fn safe(url: &str) -> String {
    let lower = url.trim().to_ascii_lowercase();
    let ok = ["https://", "http://", "mailto:"].iter().any(|start| lower.starts_with(start));
    if ok { url.trim().to_owned() } else { "#".into() }
}

fn extras(profile: &Profile, name: &str) -> Option<AnyView> {
    let t = use_t("f-profile-plus");
    let clip = profile.pronunciation_url.clone().filter(|u| !u.is_empty());
    let zone = profile.timezone.clone().filter(|z| !z.is_empty());
    let pronouns = profile.pronouns.clone().filter(|p| !p.is_empty());
    (clip.is_some() || zone.is_some() || pronouns.is_some()).then(|| {
        view! {
            <div class="pass-extras">
                {pronouns.map(|p| view! { <span>{p}</span> })}
                {clip
                    .map(|url| {
                        let words = t.with("pronunciation-play", "Hear how to say {{name}}", &[("name", &name)]).into_owned();
                        view! {
                            <button
                                type="button"
                                class="pass-chip"
                                data-audio=url
                                aria-pressed="false"
                                aria-label=words
                            >
                                {icon(Icon::Volume2, "")}
                                {t.s("pronunciation-label", "Pronunciation")}
                            </button>
                        }
                    })}
                {zone.map(|zone| view! { <span data-zone=zone data-name=name.to_owned() hidden></span> })}
            </div>
        }
        .into_any()
    })
}

/// The profile's song: its picture turns while it plays. Nothing is loaded until it is asked for.
fn song(profile: &Profile) -> Option<AnyView> {
    let t = use_t("feed");
    let id = profile.profile_song_spotify_id.clone()?;
    let art = profile.profile_song_album_art.clone()?;
    let unknown = t.s("unknown", "Unknown");
    let title = profile.profile_song_title.clone().unwrap_or_else(|| unknown.into());
    let artist = profile.profile_song_artist.clone().unwrap_or_else(|| unknown.into());
    let words = [&title, " · ", &artist].concat();
    Some(
        view! {
            <button
                type="button"
                class="pass-song"
                data-audio=profile.profile_song_preview_url.clone().unwrap_or_default()
                data-spotify=id
                aria-pressed="false"
                aria-label=words.clone()
                title=words
            >
                <img src=proxied(&art, 128) alt="" width="64" height="64" decoding="async" />
                {icon(Icon::Play, "")}
            </button>
        }
        .into_any(),
    )
}

/// The two choices most people make, or the one a reader has.
fn acts(profile: &Profile, reader: Option<&str>, address: &str) -> AnyView {
    let t = use_t("feed");
    if profile.is_own_profile {
        return view! {
            <a data-slot="button" data-variant="default" class=Variant::Default.class(Size::Default) href=localized(&[address, "?edit=1"].concat()) data-profile-edit>
                {t.s("edit-profile", "Edit profile")}
            </a>
            <button type="button" data-slot="button" data-variant="ghost" class=Variant::Ghost.class(Size::Default) data-status-edit>
                {use_t("c-status").s("set-status", "Set a status")}
            </button>
            // A first showcase; once there is one, its own button edits it.
            <a data-slot="button" data-variant="ghost" class=Variant::Ghost.class(Size::Default) href=localized(&[address, "?showcase=1"].concat()) data-showcase-edit data-showcase-start hidden=(!profile.modules.is_empty()).then_some("")>
                {use_t("c-profile-modules").s("showcase-start", "Start your showcase")}
            </a>
        }
        .into_any();
    }
    if reader.is_none() {
        let to = ["/login?callbackURL=", &segment(address)].concat();
        return view! {
            <a data-slot="button" data-variant="primary" class=Variant::Primary.class(Size::Default) href=localized(&to)>
                {t.s("sign-in-to-follow", "Sign in to follow")}
            </a>
        }
        .into_any();
    }
    let follow = if profile.is_following { Variant::Default } else { Variant::Primary };
    view! {
        <button
            type="button"
            data-slot="button" data-variant=follow.name()
            class=follow.class(Size::Default)
            data-follow
            aria-pressed=profile.is_following.to_string()
            data-on=t.s("following", "Following")
            data-off=t.s("follow", "Follow")
        >
            {if profile.is_following { t.s("following", "Following") } else { t.s("follow", "Follow") }}
        </button>
        <button type="button" data-slot="button" data-variant="default" class=Variant::Default.class(Size::Default) data-message>
            {icon(Icon::MessageCircle, "")}
            {t.s("message", "Message")}
        </button>
    }
    .into_any()
}

/// The back of the pass: what they did. Its activity and shop arrive by themselves (`back` below).
fn back(profile: &Profile, achievements: &Achievements, address: &str) -> AnyView {
    let t = use_t("feed");
    let mut top: Vec<&Achievement> = achievements.achievements.iter().filter(|a| a.unlocked).collect();
    let rank = |tier: &str| ["bronze", "silver", "gold", "platinum"].iter().position(|t| *t == tier);
    top.sort_by(|a, b| (rank(&b.tier), &b.unlocked_at).cmp(&(rank(&a.tier), &a.unlocked_at)));
    let strip = (!top.is_empty()).then(|| {
        let unlocked = achievements.stats.unlocked;
        let words = t
            .count("achievements-count", "{{count}} achievement", "{{count}} achievements", unlocked as usize)
            .replace("{{count}}", &unlocked.to_string());
        view! {
            <a class="pass-medals" href=[address, "?tab=achievements#profile-tabs"].concat() title=t.s("achievements-showcase", "View all achievements")>
                {top
                    .iter()
                    .take(3)
                    .map(|a| {
                        view! {
                            <span class="pass-medal" data-tier=a.tier.clone() title=a.name.clone()>
                                <span aria-hidden="true">{a.icon.clone()}</span>
                                <span class="sr-only">{a.name.clone()}</span>
                            </span>
                        }
                    })
                    .collect_view()}
                <span>{words}</span>
            </a>
        }
    });
    let price = profile.membership_price_coins.filter(|p| *p > 0);
    let membership = price.map(|price| {
        let count = profile.member_count;
        let said = if profile.is_own_profile {
            let words = t.count(
                "creator-member-summary",
                "{{count}} member · {{price}} coins/month",
                "{{count}} members · {{price}} coins/month",
                count as usize,
            );
            view! { <p>{words.replace("{{count}}", &count.to_string()).replace("{{price}}", &price.to_string())}</p> }
                .into_any()
        } else if profile.is_member {
            view! { <p><b>{t.s("you-are-a-member", "You're a member")}</b></p> }.into_any()
        } else {
            let words = t.count(
                "membership-pitch",
                "Support this creator for {{price}} coin/month.",
                "Support this creator for {{price}} coins/month.",
                price as usize,
            );
            view! {
                <p>{words.replace("{{price}}", &price.to_string())}</p>
                <button
                    type="button"
                    data-slot="button" data-variant="default" class=Variant::Default.class(Size::Sm)
                    data-join=price.to_string()
                    disabled=use_user().is_none()
                >
                    {t.s("become-a-member", "Become a member")}
                </button>
            }
            .into_any()
        };
        view! {
            <section class="pass-block" aria-labelledby="pass-membership">
                <h2 id="pass-membership">{t.s("creator-membership", "Creator membership")}</h2>
                {said}
            </section>
        }
    });
    let goal = profile.tip_goal.filter(|g| *g > 0.0).map(|goal| {
        let done = (profile.tips_this_month / goal * 100.0).clamp(0.0, 100.0);
        view! {
            <section class="pass-block" aria-labelledby="pass-goal">
                <h2 id="pass-goal">
                    {profile.tip_goal_label.clone().filter(|l| !l.is_empty()).unwrap_or_else(|| t.s("tip-goal", "Tip goal").into())}
                </h2>
                <p>{format!("{} / {goal}", profile.tips_this_month)}</p>
                <div class="pass-goal" role="progressbar" aria-labelledby="pass-goal" aria-valuemin="0" aria-valuemax="100" aria-valuenow=format!("{done:.0}")>
                    <div style=format!("inline-size:{done:.1}%")></div>
                </div>
            </section>
        }
    });
    view! {
        <section class="pass-back" id="pass-back" aria-label=t.s("pass-back", "Back of the pass")>
            <div class="pass-activity" data-activity></div>
            <div class="pass-kept">
                {strip}
                {membership}
                {goal}
                <div data-shop></div>
            </div>
            <button type="button" class="pass-turn" data-turn aria-expanded="false" aria-controls="pass-back">
                {icon(Icon::RotateCw, "")}
                <span>{t.s("pass-turn", "Turn over")}</span>
            </button>
        </section>
    }
    .into_any()
}

fn row(act: &'static str, which: Icon, words: &'static str) -> AnyView {
    view! {
        <button type="button" data-menu-item="" data-slot="menu-item" data-tone="default" role="menuitem" data-act=act class="pass-row">
            {icon(which, "h-4 w-4")}
            <span>{words}</span>
        </button>
    }
    .into_any()
}

fn to_row(to: String, which: Icon, words: &'static str) -> AnyView {
    view! {
        <a data-menu-item="" data-slot="menu-item" role="menuitem" href=to class="pass-row">
            {icon(which, "h-4 w-4")}
            <span>{words}</span>
        </a>
    }
    .into_any()
}

/// The rows of the "…", in a template the script opens.
fn menu(profile: &Profile, reader: Option<&str>) -> AnyView {
    let feed = use_t("feed");
    let copy = row("copy", Icon::Link2, feed.s("copy-profile-link-short", "Copy link"));
    let line = || view! { <hr role="separator" /> };
    let other = reader.is_some_and(|id| id != profile.id) && !profile.is_own_profile;
    let rows = if profile.is_own_profile {
        view! {
            {to_row(localized("/analytics"), Icon::ChartColumn, feed.s("creator-analytics", "Creator analytics"))}
            {to_row(localized("/settings/profile"), Icon::Palette, feed.s("profile-cosmetics-title", "Profile customization"))}
            {to_row(localized("/settings/preview"), Icon::Eye, use_t("profile-preview").s("preview-profile", "Preview as others see it"))}
            {line()}
            {row("card", Icon::QrCode, use_t("f-profile-plus").s("share-card", "Share card"))}
            {copy}
        }
        .into_any()
    } else if !other {
        copy
    } else {
        let reports = use_t("profile-reports");
        let with = profile.handle.clone().unwrap_or_else(|| profile.id.clone());
        let block = (profile.viewer_has_blocked || !profile.is_admin).then(|| {
            row(
                "block",
                Icon::Ban,
                if profile.viewer_has_blocked { reports.s("unblock", "Unblock") } else { reports.s("block", "Block") },
            )
        });
        view! {
            {row("call", Icon::Phone, feed.s("call-start", "Call"))}
            {row("group", Icon::UsersRound, use_t("c-groupcall").s("start", "Start a group call"))}
            <a data-menu-item="" data-slot="menu-item" role="menuitem" class="pass-row" data-office hidden href=localized(&["/office-hours/", &segment(&profile.id)].concat())>
                {icon(Icon::CalendarClock, "h-4 w-4")}
                <span>{use_t("f-calendar").s("book-office-hours", "Book office hours")}</span>
            </a>
            {to_row(localized(&["/progress/compare?with=", &segment(&with)].concat()), Icon::Trophy, use_t("achievement-compare").s("profile-link", "Compare achievements"))}
            {line()}
            {row("tip", Icon::Coins, feed.s("send-a-tip", "Send a tip"))}
            {row("gift", Icon::Gift, feed.s("gift-a-membership", "Gift a membership"))}
            {row("builds", Icon::Heart, feed.s("notify-builds", "Notify me about builds"))}
            {row("list", Icon::ListPlus, use_t("c-lists").s("add-to-list", "Add to list"))}
            {copy}
            {line()}
            {if profile.viewer_has_muted {
                row("unmute", Icon::Volume2, reports.s("unmute", "Unmute"))
            } else {
                row("mute", Icon::VolumeX, reports.s("mute", "Mute"))
            }}
            {block}
            {line()}
            {row("report", Icon::Flag, reports.s("report-profile", "Report"))}
            {row("impersonation", Icon::UserRoundX, reports.s("report-impersonation", "Pretending to be someone"))}
        }
        .into_any()
    };
    let label = use_t("profile-reports").s("menu-label", "Profile actions");
    view! { <template data-pass-rows data-label=label>{rows}</template> }.into_any()
}

fn tabs(profile: &Profile, current: Tab, address: &str) -> AnyView {
    let t = use_t("feed");
    let link = |tab: Tab, words: &'static str| {
        let query = if tab == Tab::Posts { String::new() } else { ["?tab=", tab.id()].concat() };
        let to = [&localized(address), &query, "#profile-tabs"].concat();
        Strip { label: words.into(), to, current: tab == current }
    };
    let mut tabs = vec![link(Tab::Posts, t.s("rmharks-label", "RMHarks"))];
    if profile.is_own_profile || profile.show_likes {
        tabs.push(link(Tab::Likes, t.s("likes", "Likes")));
    }
    tabs.push(link(Tab::Achievements, t.s("achievements", "Achievements")));
    if profile.is_own_profile || profile.guestbook_mode.as_deref().is_some_and(|m| m != "off") {
        tabs.push(link(Tab::Guestbook, t.s("guestbook-tab", "Guestbook")));
    }
    // Another's shelves are offered by the script, once they are known to hold something.
    let shelves = use_t("f-reading").s("profile-shelves-tab", "Shelves");
    if profile.is_own_profile || current == Tab::Shelves {
        tabs.push(link(Tab::Shelves, shelves));
    }
    tabs.push(link(Tab::Kudos, use_t("f-gifting").s("kudos-tab", "Kudos")));
    view! {
        <div class="pass-tabs" id="profile-tabs" data-shelves=link(Tab::Shelves, shelves).to data-shelves-words=shelves>
            <PageTabs label=t.s("profile-sections", "Profile sections") tabs=tabs />
        </div>
    }
    .into_any()
}

fn body(tab: Tab, list: &List, achievements: &Achievements, now: Moment) -> AnyView {
    let t = use_t("feed");
    match tab {
        Tab::Posts | Tab::Likes => {
            if list.items.is_empty() {
                let words = if tab == Tab::Posts {
                    t.s("no-rmharks-yet", "No RMHarks yet")
                } else {
                    t.s("no-likes-yet", "No likes yet")
                };
                return view! { <div class="pass-none">{petals()} <p>{words}</p></div> }.into_any();
            }
            let cursor = list.next_cursor.clone().filter(|_| list.has_more);
            let end = match cursor {
                Some(cursor) => view! {
                    <div class="pass-more" data-more=cursor data-of=tab.id()></div>
                }
                .into_any(),
                None => view! { <p class="pass-end">{t.s("reached-the-end", "You've reached the end")}</p> }.into_any(),
            };
            view! { <div data-rows>{rows(&list.items, now, None)}</div> {end} }.into_any()
        }
        Tab::Achievements => medals(achievements),
        // Filled in by the script, from the part that knows the person's id.
        Tab::Shelves | Tab::Kudos | Tab::Guestbook => {
            view! { <div class="pass-panel" data-panel=tab.id() aria-busy="true"></div> }.into_any()
        }
    }
}

/// Which heading a post of this time goes under (`groupPostsByPeriod`).
fn period(at: Moment, now: Moment) -> String {
    const WEEK: i64 = 7 * 86_400_000;
    let t = use_t("feed");
    match now.ms() - at.ms() {
        age if age < WEEK => t.s("profile-period-this-week", "This week").into(),
        age if age < 2 * WEEK => t.s("profile-period-last-week", "Last week").into(),
        _ => at.day(Day::Month),
    }
}

/// The posts under their headings. `under` is the heading already on the page.
fn rows(items: &[Post], now: Moment, under: Option<&str>) -> AnyView {
    let mut heading = under.map(str::to_owned);
    items
        .iter()
        .map(|post| {
            let said = Moment::read(&post.created_at).map(|at| period(at, now));
            let new = said.is_some() && said != heading;
            if new {
                heading.clone_from(&said);
            }
            let title = said.filter(|_| new).map(|words| view! { <h2 class="pass-period">{words}</h2> });
            let card = if post.can_draw() {
                view! { <PostCard post=post now=now /> }.into_any()
            } else {
                // Not a post: it is on a page of its own.
                let author = post.user.as_ref().map(crate::ui::post::path_of).unwrap_or_default();
                let to = [&author, "/post/", &segment(&post.id)].concat();
                view! {
                    <a class="pass-elsewhere" href=localized(&to)>{use_t("feed").s("pass-open-post", "Open this post")}</a>
                }
                .into_any()
            };
            view! { {title} {card} }
        })
        .collect_view()
        .into_any()
}

fn medals(said: &Achievements) -> AnyView {
    let t = use_t("f-discovery");
    let total = t.with("album-of", "of {{total}} unlocked", &[("total", &said.stats.total)]).into_owned();
    let coins = said.stats.coins_earned;
    let coins = t
        .count("album-coins", "{{formatted}} coin from them", "{{formatted}} coins from them", coins as usize)
        .replace("{{formatted}}", &coins.to_string());
    let mut all: Vec<&Achievement> = said.achievements.iter().collect();
    all.sort_by_key(|a| !a.unlocked);
    view! {
        <div class="pass-album">
            <p class="pass-album__count"><b>{said.stats.unlocked.to_string()}</b> " " {total}</p>
            <p class="t-meta">{coins}</p>
            <ul>
                {all
                    .iter()
                    .map(|a| {
                        view! {
                            <li data-tier=a.tier.clone() data-locked=(!a.unlocked).then_some("")>
                                <span class="pass-medal" data-tier=a.tier.clone() aria-hidden="true">{a.icon.clone()}</span>
                                <b>{a.name.clone()}</b>
                                <span>{a.description.clone()}</span>
                                {(!a.unlocked).then(|| view! { <span class="sr-only">{use_t("feed").s("pass-locked", "Locked")}</span> })}
                            </li>
                        }
                    })
                    .collect_view()}
            </ul>
        </div>
    }
    .into_any()
}

// What arrives after the page: more rows, the back of the pass, the two tabs that need the person's id.

fn given(address: &Address, name: &str) -> String {
    segment(address.query(name).unwrap_or_default())
}

pub fn rows_asks(address: &Address) -> Vec<String> {
    let mut path = list_of(&given(address, "id"), address.query("of") == Some("likes"));
    path.push_str("&cursor=");
    path.push_str(&given(address, "cursor"));
    vec![path]
}

pub fn more(address: &Address, answers: &Answers) -> Option<Drawn> {
    let list: List = answers.found(0)?;
    let badges: Badges = answers.found(1).unwrap_or_default();
    provide_context(Arc::new(badges));
    let next = list.next_cursor.clone().filter(|_| list.has_more);
    let view = view! {
        <div data-rows>{rows(&list.items, now(), address.query("heading"))}</div>
        {next.map(|cursor| view! { <div data-next=cursor></div> })}
    };
    super::drawn(view)
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Activity {
    days: std::collections::HashMap<String, u32>,
    total: u32,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Product {
    title: String,
    price: u64,
    active: bool,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Storefront {
    products: Vec<Product>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Shelved {
    shelf: String,
    slug: String,
    title: String,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct Shelves {
    entries: Vec<Shelved>,
    prefs: std::collections::HashMap<String, serde_json::Value>,
    is_owner: bool,
}

pub fn back_asks(address: &Address) -> Vec<String> {
    let id = given(address, "id");
    vec![api(&id, "/activity"), api(&id, "/shelves"), ["/api/storefront/", &given(address, "key")].concat()]
}

const DAY: i64 = 86_400_000;
const WEEKS: i64 = 26;

/// Posts a day for half a year, as the globe's dots: the more that day, the larger.
fn activity(said: &Activity, now: Moment) -> Option<AnyView> {
    if said.total == 0 {
        return None;
    }
    let start = now.ms().div_euclid(DAY) - (WEEKS * 7 - 1);
    let counts: Vec<u32> = (0..WEEKS * 7)
        .map(|i| said.days.get(&Moment::from_ms((start + i) * DAY).iso()[..10]).copied().unwrap_or(0))
        .collect();
    let max = counts.iter().copied().max().unwrap_or(0);
    let dots = counts
        .iter()
        .enumerate()
        .map(|(i, count)| {
            let level = level(*count, max);
            let (x, y) = (i / 7 * 10 + 5, i % 7 * 10 + 5);
            let r = ["1.4", "2.4", "3.2", "3.9", "4.6"][level];
            view! { <circle cx=x.to_string() cy=y.to_string() r=r data-l=level.to_string()></circle> }
        })
        .collect_view();
    let (current, longest) = streaks(&counts);
    let t = use_t("feed");
    let total = t
        .count(
            "activity-summary",
            "Posts in the last {{weeks}} week: {{total}}",
            "Posts in the last {{weeks}} weeks: {{total}}",
            WEEKS as usize,
        )
        .replace("{{weeks}}", &WEEKS.to_string())
        .replace("{{total}}", &said.total.to_string());
    let streak = t
        .with(
            "activity-streak",
            "Current streak: {{current}} days · Longest: {{longest}} days",
            &[("current", &current), ("longest", &longest)],
        )
        .into_owned();
    Some(
        view! {
            <h2>{t.s("activity-title", "Posting activity")}</h2>
            <svg class="pass-dots" viewBox=format!("0 0 {} 70", WEEKS * 10) role="img" aria-label=total.clone()>{dots}</svg>
            <p class="t-meta">{total}</p>
            <p class="t-meta">{streak}</p>
        }
        .into_any(),
    )
}

/// `heatLevel` (`lib/profile/activity.ts`).
fn level(count: u32, max: u32) -> usize {
    if count == 0 || max == 0 { 0 } else { (count * 4).div_ceil(max).clamp(1, 4) as usize }
}

/// `postingStreaks`: an empty today does not end the current run, the day is not over.
fn streaks(days: &[u32]) -> (usize, usize) {
    let longest = days.split(|n| *n == 0).map(<[u32]>::len).max().unwrap_or(0);
    let until = if days.last() == Some(&0) { &days[..days.len() - 1] } else { days };
    (until.iter().rev().take_while(|n| **n > 0).count(), longest)
}

fn shop(said: &Storefront, key: &str, own: bool) -> Option<AnyView> {
    let t = use_t("feed");
    let to = localized(&["/store/", key].concat());
    let products: Vec<&Product> = said.products.iter().filter(|p| p.active).take(3).collect();
    if products.is_empty() {
        return own.then(|| {
            view! {
                <section class="pass-block">
                    <h2>{t.s("profile-shop-empty-title", "Your shop")}</h2>
                    <p>{t.s("profile-shop-empty-hint", "Sell downloads and extras to people who follow you.")}</p>
                    <a data-slot="button" data-variant="default" class=Variant::Default.class(Size::Sm) href=to>{t.s("profile-shop-open", "Open your shop")}</a>
                </section>
            }
            .into_any()
        });
    }
    Some(
        view! {
            <section class="pass-block">
                <h2>{t.s("profile-shop-title", "Shop")} <a href=to.clone()>{t.s("profile-shop-see-all", "See all")}</a></h2>
                <ul class="pass-shop">
                    {products
                        .iter()
                        .map(|p| {
                            view! {
                                <li><a href=to.clone()><span>{p.title.clone()}</span> <b>{p.price.to_string()} " " {icon(Icon::Coins, "")}</b></a></li>
                            }
                        })
                        .collect_view()}
                </ul>
            </section>
        }
        .into_any(),
    )
}

fn shelves(said: &Shelves) -> AnyView {
    let t = use_t("f-reading");
    if said.entries.is_empty() {
        let words = if said.is_owner {
            view! {
                <p>
                    {t.s("profile-shelves-owner-empty", "Nothing on your shelves yet.")} " "
                    <a href=localized("/library?view=reading&tab=shelves")>{t.s("manage-shelves", "Manage shelves")}</a>
                </p>
            }
            .into_any()
        } else {
            view! { <p>{t.s("profile-shelves-empty", "No public shelves.")}</p> }.into_any()
        };
        return view! { <div class="pass-none">{petals()} {words}</div> }.into_any();
    }
    let shelf = |id: &'static str, public: &str, words: &'static str| {
        let items: Vec<&Shelved> = said.entries.iter().filter(|e| e.shelf == id).collect();
        let hidden = said.is_owner && said.prefs.get(public).and_then(serde_json::Value::as_bool) != Some(true);
        (!items.is_empty()).then(|| {
            view! {
                <section class="pass-shelf">
                    <h3>
                        {words} " (" {items.len().to_string()} ")"
                        {hidden.then(|| view! { <span class="t-meta">{t.s("only-you", "Only you can see this shelf")}</span> })}
                    </h3>
                    <ul>
                        {items
                            .iter()
                            .map(|e| view! { <li><a href=localized(&["/library/", &segment(&e.slug)].concat())>{e.title.clone()}</a></li> })
                            .collect_view()}
                    </ul>
                </section>
            }
        })
    };
    view! {
        {shelf("want", "wantPublic", t.s("shelf-want", "Want to read"))}
        {shelf("reading", "readingPublic", t.s("shelf-reading", "Reading"))}
        {shelf("read", "readPublic", t.s("shelf-read", "Read"))}
    }
    .into_any()
}

/// The activity, the shop and the shelves, each in a `template` the script moves to its place.
pub fn back_part(address: &Address, answers: &Answers) -> Option<Drawn> {
    let said: Activity = answers.found(0).unwrap_or_default();
    let shelved: Shelves = answers.found(1).unwrap_or_default();
    let store: Storefront = answers.found(2).unwrap_or_default();
    let own = address.query("own").is_some();
    let view = view! {
        <template data-for="activity">{activity(&said, now())}</template>
        <template data-for="shop">{shop(&store, &given(address, "key"), own)}</template>
        <template data-for="shelves" data-count=shelved.entries.len().to_string()>{shelves(&shelved)}</template>
    };
    super::drawn(view)
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Kudo {
    id: String,
    reason: String,
    from: From_,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct From_ {
    id: String,
    name: Option<String>,
    handle: Option<String>,
    image: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct Kudos {
    kudos: Vec<Kudo>,
    next_cursor: Option<String>,
    can_give: bool,
}

pub fn kudos_asks(address: &Address) -> Vec<String> {
    let mut path = api(&given(address, "id"), "/kudos");
    if address.query("cursor").is_some() {
        path.push_str("?cursor=");
        path.push_str(&given(address, "cursor"));
    }
    vec![path]
}

pub fn kudos(address: &Address, answers: &Answers) -> Option<Drawn> {
    let said: Kudos = answers.found(0).unwrap_or_default();
    let t = use_t("f-gifting");
    let me = use_user().map(|user| user.id);
    let owner = address.query("id");
    let own = me.as_deref() == owner;
    let first = address.query("cursor").is_none();
    let form = (first && me.is_some() && !own).then(|| {
        let words = t.s("kudos-placeholder", "Thanks for… (helped me with my chart)");
        view! {
            <form class="pass-give" data-give>
                <textarea rows="2" maxlength="140" dir="auto" data-slot="textarea" aria-label=words placeholder=words disabled=!said.can_give></textarea>
                <p class="t-meta">{t.s("kudos-note", "Free, one per person per day.")}</p>
                <button type="submit" data-slot="button" data-variant="default" class=Variant::Default.class(Size::Sm) disabled>{t.s("kudos-give", "Give kudos")}</button>
            </form>
        }
    });
    let empty = (first && said.kudos.is_empty())
        .then(|| view! { <div class="pass-none">{petals()} <p>{t.s("kudos-empty", "No kudos yet")}</p></div> });
    let list = said
        .kudos
        .iter()
        .map(|k| {
            let name =
                k.from.name.clone().filter(|n| !n.is_empty()).or_else(|| k.from.handle.clone()).unwrap_or_default();
            let to = localized(&["/u/", &segment(k.from.handle.as_deref().unwrap_or(&k.from.id))].concat());
            let mine = own || me.as_deref() == Some(k.from.id.as_str());
            let picture = k.from.image.as_deref().filter(|i| !i.is_empty()).map(|i| proxied(i, 96));
            view! {
                <li data-kudo=k.id.clone()>
                    {picture.map(|src| view! { <img src=src alt="" width="40" height="40" loading="lazy" decoding="async" /> })}
                    <div>
                        <a href=to><bdi>{name}</bdi></a>
                        <p dir="auto">{k.reason.clone()}</p>
                    </div>
                    {mine
                        .then(|| {
                            let words = t.s("kudos-remove", "Remove this note");
                            view! {
                                <button type="button" class="pass-chip" data-remove aria-label=words title=words>
                                    {icon(Icon::X, "")}
                                </button>
                            }
                        })}
                </li>
            }
        })
        .collect_view();
    let next = said.next_cursor.clone().map(|cursor| {
        view! {
            <button type="button" data-slot="button" data-variant="ghost" class=Variant::Ghost.class(Size::Sm) data-kudos-more=cursor>{t.s("kudos-more", "Show more")}</button>
        }
    });
    super::drawn(view! {
        {form}
        {empty}
        <ul class="pass-kudos">{list}</ul>
        {next}
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dot_grows_with_the_day() {
        assert_eq!([level(0, 8), level(1, 8), level(4, 8), level(5, 8), level(8, 8)], [0, 1, 2, 3, 4]);
    }

    #[test]
    fn an_empty_today_keeps_the_run() {
        assert_eq!(streaks(&[1, 1, 1, 0, 1, 1, 0]), (2, 3));
        assert_eq!(streaks(&[0, 0]), (0, 0));
    }

    #[test]
    fn everyone_has_a_colour_and_only_a_colour_reaches_the_style() {
        assert!(hue("abc") < 360);
        assert_eq!(first_hex(Some("linear-gradient(1deg,#abc,#000)")), Some("#abc"));
        assert_eq!(first_hex(Some("url(x)")), None);
        assert_eq!(safe("javascript:alert(1)"), "#");
    }
}
