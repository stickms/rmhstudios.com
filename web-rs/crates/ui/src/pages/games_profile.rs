//! A player's profile (`ProfilePage.tsx`, `ShowcaseEditor.tsx`, `LookEditor.tsx`): the face and the level at the scale
//! of a poster, in the hue of the background the player wears, then what they played and earned. What the playtime
//! setting hides never reaches this page: it is drawn from what the app answered for this viewer.
//!
//! References (docs/design-sources.md SR1; ideas only): steamcommunity.com (a profile's level and showcases),
//! read.cv (one person, set large, plain lists under), strava.com (recent activity as rows with their own time).

use std::collections::HashMap;

use leptos::prelude::*;
use serde::Deserialize;

use super::games_hub::{Group, button, card, face, gone, group_row};
use super::steam::{Frame, Sub, frame, pending};
use super::{Answers, Drawn, Head, Said, games, games_member as member};
use crate::address::{Address, segment};
use crate::calc::post_text;
use crate::dates::{Day, Moment};
use crate::i18n::use_t;
use crate::link::localized;
use crate::ui::Variant;

/// `MAX_SHOWCASE` in `lib/games/showcase.ts`.
const MAX_SHOWCASE: usize = 6;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Answer {
    profile: Profile,
    signed_in: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Profile {
    id: String,
    handle: Option<String>,
    name: String,
    image: Option<String>,
    bio: Option<String>,
    location: Option<String>,
    pronouns: Option<String>,
    joined_at: String,
    is_online: bool,
    is_own_profile: bool,
    is_following: bool,
    follower_count: i64,
    following_count: i64,
    level: u32,
    level_progress: f64,
    achievements_unlocked: u32,
    achievements_total: u32,
    recent_achievements: Vec<Achievement>,
    games: Option<Games>,
    friends: Vec<Friend>,
    groups: Vec<Group>,
    badges: Vec<Badge>,
    review_count: i64,
    now_playing: Option<Playing>,
    showcase_editor: Option<Showcase>,
    look: Look,
    look_editor: Option<LookEditor>,
}

#[derive(Deserialize)]
struct Achievement {
    id: String,
    name: String,
    #[serde(default)]
    description: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Games {
    played: u32,
    total_seconds: f64,
    #[serde(rename = "last2WeeksSeconds")]
    last_2_weeks_seconds: f64,
    recent: Vec<Game>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Game {
    id: String,
    title: String,
    total_seconds: f64,
    last_played_at: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Friend {
    user_id: String,
    handle: Option<String>,
    name: String,
    image: Option<String>,
}

#[derive(Deserialize)]
struct Badge {
    id: String,
    title: String,
    level: u32,
    foil: bool,
    #[serde(default)]
    key: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Playing {
    game_id: String,
    title: String,
}

#[derive(Deserialize)]
struct Showcase {
    selected: Selected,
    achievements: Vec<Achievement>,
    badges: Vec<Badge>,
}

#[derive(Deserialize)]
struct Selected {
    achievements: Vec<String>,
    badges: Vec<String>,
}

#[derive(Deserialize)]
struct Look {
    background: Option<Worn>,
    frame: Option<Worn>,
}

#[derive(Deserialize)]
struct Worn {
    hue: u32,
    #[serde(default)]
    foil: bool,
    #[serde(default)]
    level: u32,
}

#[derive(Deserialize)]
struct LookEditor {
    selected: Chosen,
    backgrounds: Vec<Offer>,
    frames: Vec<Offer>,
}

#[derive(Deserialize)]
struct Chosen {
    background: Option<String>,
    frame: Option<String>,
}

#[derive(Deserialize)]
struct Offer {
    key: String,
    title: String,
    #[serde(default)]
    foil: bool,
    #[serde(default)]
    level: u32,
}

fn showcase_editor(editor: &Showcase) -> AnyView {
    let t = use_t("games-hub");
    let max = MAX_SHOWCASE.to_string();
    let heading = |key, english, n: usize| {
        // The number of the ticked is written again as they are ticked.
        let words = t.with(key, english, &[("n", &"%n"), ("max", &max)]).into_owned();
        view! { <legend data-said=words.clone()>{words.replace("%n", &n.to_string())}</legend> }
    };
    let row = |group: &'static str, id: &str, on: bool, full: bool, label: String| {
        view! {
            <label class="hp-check">
                <input type="checkbox" name=group value=id.to_owned() checked=on disabled=!on && full />
                <span dir="auto">{label}</span>
            </label>
        }
    };
    let chosen = &editor.selected;
    let achievements = if editor.achievements.is_empty() {
        view! { <p class="hp-sub">{t.s("steam-no-achievements", "No achievements unlocked yet.")}</p> }.into_any()
    } else {
        let full = chosen.achievements.len() >= MAX_SHOWCASE;
        editor
            .achievements
            .iter()
            .map(|a| row("achievements", &a.id, chosen.achievements.contains(&a.id), full, a.name.clone()))
            .collect_view()
            .into_any()
    };
    let badges = if editor.badges.is_empty() {
        view! { <p class="hp-sub">{t.s("steam-no-badges", "No badges crafted yet.")}</p> }.into_any()
    } else {
        let full = chosen.badges.len() >= MAX_SHOWCASE;
        editor
            .badges
            .iter()
            .map(|b| {
                let label = if b.foil {
                    format!("{} ({})", b.title, t.s("steam-market-foil", "foil"))
                } else {
                    b.title.clone()
                };
                row("badges", &b.key, chosen.badges.contains(&b.key), full, label)
            })
            .collect_view()
            .into_any()
    };
    view! {
        <div class="hp-pad">
            <button type="button" data-slot="button" data-variant="default" class=button(Variant::Default)
                data-open="hp-showcase">
                {t.s("steam-showcase-edit", "Edit showcase")}
            </button>
        </div>
        <form id="hp-showcase" class="hp-form" data-showcase=max.clone() hidden>
            <fieldset>
                {heading("steam-showcase-achievements", "Achievements ({{n}} of {{max}})", chosen.achievements.len())}
                <div class="hp-checks">{achievements}</div>
            </fieldset>
            <fieldset>
                {heading("steam-showcase-badges", "Badges ({{n}} of {{max}})", chosen.badges.len())}
                <div class="hp-checks">{badges}</div>
            </fieldset>
            <div class="hp-actions">
                <button type="submit" data-slot="button" data-variant="primary" class=button(Variant::Primary)>
                    {t.s("steam-showcase-save", "Save")}
                </button>
                <button type="button" data-slot="button" data-variant="default" class=button(Variant::Default) data-reset>
                    {t.s("steam-showcase-reset", "Show my most recent")}
                </button>
                <button type="button" data-slot="button" data-variant="default" class=button(Variant::Default)
                    data-close="hp-showcase">
                    {t.s("steam-market-cancel", "Cancel")}
                </button>
            </div>
        </form>
    }
    .into_any()
}

fn look_editor(editor: &LookEditor) -> AnyView {
    let t = use_t("games-hub");
    let none = t.s("steam-look-none", "None");
    let option = |key: &str, chosen: &Option<String>, label: String| {
        let on = chosen.as_deref() == Some(key);
        view! { <option value=key.to_owned() selected=on>{label}</option> }
    };
    let backgrounds = editor
        .backgrounds
        .iter()
        .map(|b| {
            let label =
                if b.foil { format!("{} ({})", b.title, t.s("steam-market-foil", "foil")) } else { b.title.clone() };
            option(&b.key, &editor.selected.background, label)
        })
        .collect_view();
    let frames = editor
        .frames
        .iter()
        .map(|f| {
            let level = t.with("steam-look-level", "level {{n}}", &[("n", &f.level)]);
            option(&f.key, &editor.selected.frame, format!("{} · {level}", f.title))
        })
        .collect_view();
    let locked = (editor.backgrounds.is_empty() && editor.frames.is_empty()).then(|| {
        view! {
            <p class="hp-sub">
                {t.s("steam-look-locked", "Craft a badge to unlock a background, and badge levels 3 and 5 for frames.")}
            </p>
        }
    });
    view! {
        <button type="button" data-slot="button" data-variant="default" class=button(Variant::Default) data-open="hp-look">
            {t.s("steam-look-edit", "Customize profile")}
        </button>
        <form id="hp-look" class="hp-form" data-look="" hidden>
            {locked}
            <label>
                <span>{t.s("steam-look-background", "Background")}</span>
                <select data-slot="select" name="background">
                    <option value="">{none}</option>
                    {backgrounds}
                </select>
            </label>
            <label>
                <span>{t.s("steam-look-frame", "Avatar frame")}</span>
                <select data-slot="select" name="frame">
                    <option value="">{none}</option>
                    {frames}
                </select>
            </label>
            <div class="hp-actions">
                <button type="submit" data-slot="button" data-variant="primary" class=button(Variant::Primary)>
                    {t.s("steam-showcase-save", "Save")}
                </button>
                <button type="button" data-slot="button" data-variant="default" class=button(Variant::Default)
                    data-close="hp-look">
                    {t.s("steam-market-cancel", "Cancel")}
                </button>
            </div>
        </form>
    }
    .into_any()
}

/// "last played today", and so on, by the days of the clock in UTC (`formatLastPlayed`).
fn last_played(at: Option<&str>, now: i64) -> Option<String> {
    let t = use_t("games-hub");
    let then = at.and_then(Moment::read)?;
    let days = now.div_euclid(86_400_000) - then.ms().div_euclid(86_400_000);
    Some(match days {
        ..=0 => t.s("steam-last-today", "last played today").to_owned(),
        1 => t.s("steam-last-yesterday", "last played yesterday").to_owned(),
        _ => t
            .count("steam-last-days", "last played {{n}} day ago", "last played {{n}} days ago", days as usize)
            .replace("{{n}}", &days.to_string()),
    })
}

fn activity(p: &Profile, signed_in: bool) -> AnyView {
    let t = use_t("games-hub");
    let fortnight = p.games.as_ref().map(|g| {
        let time = member::playtime_words(g.last_2_weeks_seconds);
        t.with("steam-hours-two-weeks", "{{time}} past two weeks", &[("time", &time)]).into_owned()
    });
    let body = match &p.games {
        None => {
            let words = if signed_in {
                t.s("steam-playtime-hidden", "This player keeps their playtime private.")
            } else {
                t.s("steam-playtime-signin", "Sign in to see playtime.")
            };
            view! { <p class="hp-first">{words}</p> }.into_any()
        }
        Some(g) if g.recent.is_empty() => {
            view! { <p class="hp-first">{t.s("steam-no-games", "No games played yet.")}</p> }.into_any()
        }
        Some(g) => {
            let now = super::wallet::now_ms();
            let rows = g
                .recent
                .iter()
                .map(|game| {
                    let time = member::playtime_words(game.total_seconds);
                    let mut line = t.with("steam-on-record", "{{time}} on record", &[("time", &time)]).into_owned();
                    if let Some(last) = last_played(game.last_played_at.as_deref(), now) {
                        line.push_str(" · ");
                        line.push_str(&last);
                    }
                    let art = games::capsule_of(&game.id);
                    view! {
                        <li>
                            <a class="hp-played" href=localized(&["/games/", &segment(&game.id)].concat())>
                                <span class="hp-art" aria-hidden="true" inner_html=art></span>
                                <span class="hp-words">
                                    <b dir="auto">{game.title.clone()}</b>
                                    <span class="hp-sub">{line}</span>
                                </span>
                            </a>
                        </li>
                    }
                })
                .collect_view();
            view! { <ul>{rows}</ul> }.into_any()
        }
    };
    card("stm-pf-activity", t.s("steam-recent-activity", "Recent Activity"), fortnight, body)
}

fn achievements(p: &Profile, medals: &HashMap<String, String>) -> AnyView {
    let t = use_t("games-hub");
    let of = t
        .with(
            "steam-ach-of",
            "{{done}} of {{total}}",
            &[("done", &p.achievements_unlocked), ("total", &p.achievements_total)],
        )
        .into_owned();
    let editor = p.showcase_editor.as_ref().map(showcase_editor);
    let shown = if p.recent_achievements.is_empty() {
        view! { <p class="hp-first">{t.s("steam-no-achievements", "No achievements unlocked yet.")}</p> }.into_any()
    } else {
        let items = p
            .recent_achievements
            .iter()
            .map(|a| {
                let medal = medals.get(&a.id).cloned();
                view! {
                    <li title=format!("{}. {}", a.name, a.description)>
                        <span aria-hidden="true" inner_html=medal></span>
                        <span>{a.name.clone()}</span>
                        <span class="mq-sr">{a.description.clone()}</span>
                    </li>
                }
            })
            .collect_view();
        view! { <ul class="hp-medals">{items}</ul> }.into_any()
    };
    card(
        "stm-pf-ach",
        t.s("steam-achievement-showcase", "Achievement Showcase"),
        Some(of),
        view! { {editor} {shown} }.into_any(),
    )
}

fn beside(p: &Profile) -> AnyView {
    let t = use_t("games-hub");
    let dash = || "–".to_owned();
    let stats = [
        (t.s("steam-stat-games", "Games"), p.games.as_ref().map_or_else(dash, |g| g.played.to_string())),
        (
            t.s("steam-stat-hours", "Time played"),
            p.games.as_ref().map_or_else(dash, |g| member::playtime_words(g.total_seconds)),
        ),
        (t.s("steam-stat-reviews", "Reviews"), p.review_count.to_string()),
        (t.s("steam-stat-followers", "Followers"), p.follower_count.to_string()),
    ]
    .map(|(name, value)| view! { <div><dt>{name}</dt><dd>{value}</dd></div> })
    .collect_view();
    let stats = card(
        "stm-pf-stats",
        t.s("steam-profile-stats", "Stats"),
        None,
        view! { <dl class="hp-stats">{stats}</dl> }.into_any(),
    );
    let none = |words: &str| view! { <p class="hp-pad hp-sub">{words.to_owned()}</p> }.into_any();
    let badges = if p.badges.is_empty() {
        none(t.s("steam-no-badges", "No badges crafted yet."))
    } else {
        let rows = p
            .badges
            .iter()
            .map(|b| {
                let line = if b.foil {
                    t.s("steam-badge-foil", "Foil badge").to_owned()
                } else {
                    t.with("steam-badge-level-n", "Level {{n}}", &[("n", &b.level)]).into_owned()
                };
                view! {
                    <li>
                        <a class="hp-row" href=localized(&["/games/", &segment(&b.id)].concat())>
                            <span class="hp-chip" data-foil=b.foil.then_some("") aria-hidden="true"
                                style=format!("--h:{}", post_text::hue(&b.id))>
                                {b.level}
                            </span>
                            <span class="hp-words">
                                <b dir="auto">{b.title.clone()}</b>
                                <span class="hp-sub">{line}</span>
                            </span>
                        </a>
                    </li>
                }
            })
            .collect_view();
        view! { <ul>{rows}</ul> }.into_any()
    };
    let badges = card("stm-pf-badges", t.s("steam-badges", "Badges"), Some(p.badges.len().to_string()), badges);
    let groups = if p.groups.is_empty() {
        none(t.s("steam-no-groups", "Not in any public group."))
    } else {
        let rows = p.groups.iter().map(group_row).collect_view();
        view! { <ul>{rows}</ul> }.into_any()
    };
    let groups = card("stm-pf-groups", t.s("steam-groups", "Groups"), Some(p.groups.len().to_string()), groups);
    let friends = if p.friends.is_empty() {
        none(t.s("steam-no-friends", "Not following anyone yet."))
    } else {
        let rows = p
            .friends
            .iter()
            .map(|f| {
                let to = segment(f.handle.as_deref().unwrap_or(&f.user_id));
                view! {
                    <li>
                        <a class="hp-row" href=localized(&["/games/profile/", &to].concat())>
                            {face(f.image.as_deref(), &f.name)}
                            <b dir="auto">{f.name.clone()}</b>
                        </a>
                    </li>
                }
            })
            .collect_view();
        view! { <ul>{rows}</ul> }.into_any()
    };
    let friends = card("stm-pf-friends", t.s("steam-friends", "Friends"), Some(p.following_count.to_string()), friends);
    view! { {stats} {badges} {groups} {friends} }.into_any()
}

fn header(p: &Profile, signed_in: bool) -> AnyView {
    let t = use_t("games-hub");
    let joined = Moment::read(&p.joined_at).map(|at| {
        let date = at.day(Day::Long);
        t.with("steam-member-since", "Member since {{date}}", &[("date", &date)]).into_owned()
    });
    let handle = p.handle.as_ref().map(|h| format!("@{h}"));
    let line = [handle, p.pronouns.clone(), p.location.clone()]
        .into_iter()
        .flatten()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" · ");
    let status = match &p.now_playing {
        Some(playing) => view! {
            {t.s("steam-status-playing", "Currently In-Game")}
            ": "
            <a class="hp-link" href=localized(&["/games/", &segment(&playing.game_id)].concat())>{playing.title.clone()}</a>
        }
        .into_any(),
        None if p.is_online => view! { {t.s("steam-status-online", "Currently Online")} }.into_any(),
        None => view! { {t.s("steam-status-offline", "Currently Offline")} }.into_any(),
    };
    let presence = match (&p.now_playing, p.is_online) {
        (Some(_), _) => "playing",
        (None, true) => "online",
        _ => "offline",
    };
    let progress = (p.level_progress.clamp(0.0, 1.0) * 100.0).round() as u32;
    let initial: String = p.name.chars().next().map(|c| c.to_uppercase().collect()).unwrap_or_default();
    let picture = match p.image.clone().filter(|src| !src.is_empty()) {
        Some(src) => view! { <img src=src alt="" width="240" height="240" /> }.into_any(),
        None => view! { <span aria-hidden="true">{initial}</span> }.into_any(),
    };
    let frame_level = p.look.frame.as_ref().map(|f| f.level.to_string());
    let frame_hue = p.look.frame.as_ref().map(|f| format!("--frame:{}", f.hue));
    let trade = (!p.is_own_profile && signed_in).then(|| {
        view! {
            <a data-slot="button" data-variant="default" class=button(Variant::Default)
                href=localized(&["/games/trades/new/", &segment(&p.id)].concat())>
                {t.s("steam-trade", "Trade")}
            </a>
        }
    });
    let main = if p.is_own_profile {
        (localized("/settings/profile"), t.s("steam-edit-profile", "Edit profile"))
    } else {
        let to = segment(p.handle.as_deref().unwrap_or(&p.id));
        let words = if p.is_following {
            t.s("steam-friends-already", "Friends")
        } else {
            t.s("steam-friends-add", "Add friend")
        };
        (localized(&["/u/", &to].concat()), words)
    };
    view! {
        <header class="hp-mast hp-player">
            <div class="hp-portrait" data-presence=presence data-frame=frame_level style=frame_hue>{picture}</div>
            <div class="hp-name">
                <h1 dir="auto" style=crate::layout::poster(&p.name)>{p.name.clone()}</h1>
                {(!line.is_empty()).then(|| view! { <p class="hp-sub" dir="auto">{line.clone()}</p> })}
                {p.bio.clone().filter(|b| !b.is_empty()).map(|bio| view! { <p class="hp-bio" dir="auto">{bio}</p> })}
                <p class="hp-status" data-presence=presence>
                    {status}
                    {joined.map(|joined| view! { " · " {joined} })}
                </p>
            </div>
            <div class="hp-level">
                <p>
                    <span>{t.s("steam-level", "Level")}</span>
                    <b>{p.level}</b>
                </p>
                <div class="hp-bar" role="progressbar" aria-label=t.s("steam-level-progress", "Progress to the next level")
                    aria-valuemin="0" aria-valuemax="100" aria-valuenow=progress.to_string()>
                    <span style=format!("inline-size:{progress}%")></span>
                </div>
            </div>
            <div class="hp-actions hp-doings">
                {p.look_editor.as_ref().map(look_editor)}
                {trade}
                <a data-slot="button" data-variant="primary" class=button(Variant::Primary) href=main.0>{main.1}</a>
            </div>
        </header>
    }
    .into_any()
}

pub fn asks(address: &Address) -> Vec<String> {
    vec![["/api/games/profile-page/", &segment(address.param("id"))].concat()]
}

pub fn profile(address: &Address, answers: &Answers) -> Option<Drawn> {
    let here = ["/games/profile/", &segment(address.param("id"))].concat();
    // A visitor's answers are the profile and the medals; a member's have the frame's count between them.
    let last = answers.0.len().checked_sub(1)?;
    let shell = if last > 1 { pending(answers, 1) } else { 0 };
    let found: Answer = match answers.said(0)? {
        Said::Found(found) => found,
        Said::Missing => return gone(&here, "Profile", shell),
    };
    let medals: HashMap<String, String> = answers.found(last)?;
    let p = &found.profile;
    let worn = p.look.background.as_ref();
    let body = view! {
        <div data-hubpage="profile" data-look-bg=worn.map(|b| if b.foil { "foil" } else { "title" })
            style=worn.map(|b| format!("--h:{}", b.hue))>
            {header(p, found.signed_in)}
            <div class="hp-cols">
                <div>{activity(p, found.signed_in)} {achievements(p, &medals)}</div>
                <aside>{beside(p)}</aside>
            </div>
        </div>
    };
    let view = frame(Frame { path: &here, title: None, sub: Sub::Community, pending: shell, class: "hp-page" }, body);
    let head = Head {
        title: format!("{}'s profile | RMH Studios", p.name),
        description: format!("{}'s games, badges and achievements on RMH Studios.", p.name),
        path: here.clone(),
        hidden: true,
        no_canonical: true,
        ground: worn.map(|b| (f64::from(b.hue), 0.12)),
        ..Head::default()
    };
    Some(Drawn { view, head: Some(head), status: 200 })
}
