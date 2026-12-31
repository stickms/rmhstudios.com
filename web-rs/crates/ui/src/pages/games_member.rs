//! What the games page draws for a member only: their name, the playtime notice and their friends
//! (`SteamShell.tsx`, `PlaytimeNotice.tsx`, `FriendActivity.tsx`). Their shelves and collections are in `games.rs`.

use leptos::prelude::*;
use serde::Deserialize;
use serde_json::Value;

use crate::i18n::{T, use_t};
use crate::icons::{Icon, icon};
use crate::link::localized;
use crate::viewer::User;

/// GET /api/games/library.
#[derive(Deserialize)]
pub struct Library {
    pub member: Option<Member>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Member {
    pub recent_ids: Vec<String>,
    /// Favorites first, then theirs in the order React lists them.
    pub collections: Vec<Collection>,
    /// Absent when it could not be read; the notice then waits for another visit.
    playtime: Option<Playtime>,
    /// Absent when it could not be read.
    pub friends: Option<Friends>,
    pub pending_trades: u32,
}

#[derive(Deserialize)]
pub struct Collection {
    pub name: String,
    pub ids: Vec<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Playtime {
    notice_dismissed: bool,
    playtime_privacy: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Friends {
    pub followed: u32,
    in_game: Vec<Playing>,
    events: Vec<Event>,
}

#[derive(Deserialize)]
struct Playing {
    user: Person,
    game: Game,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Game {
    game_id: String,
    title: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Person {
    user_id: String,
    name: String,
    image: Option<String>,
    handle: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Event {
    kind: String,
    at: String,
    user: Person,
    game_id: String,
    game_title: String,
    detail: Value,
    thread_id: Option<String>,
}

fn initial(name: &str) -> String {
    name.chars().next().map(|c| c.to_uppercase().collect()).unwrap_or_default()
}

fn avatar(image: Option<String>, name: &str, lazy: bool) -> AnyView {
    match image.filter(|image| !image.is_empty()) {
        Some(src) => view! {
            <img class="mq-face" src=src alt="" width="32" height="32" loading=lazy.then_some("lazy") />
        }
        .into_any(),
        None => view! {
            <span class="mq-face mq-face-none" aria-hidden="true">
                {initial(name)}
            </span>
        }
        .into_any(),
    }
}

/// Their avatar and name, to their profile.
pub fn user_link(user: &User) -> AnyView {
    let name = user.name.clone().or_else(|| user.handle.clone()).unwrap_or_default();
    let to = ["/games/profile/", user.handle.as_deref().unwrap_or(&user.id)].concat();
    view! {
        <a class="mq-me" href=localized(&to)>
            {avatar(user.image.clone(), &name, false)}
            <span>{name}</span>
        </a>
    }
    .into_any()
}

/// The count of trade offers waiting, beside Community.
pub fn pending_badge(n: u32) -> impl IntoView {
    let t = use_t("games-hub");
    let label = t.with("steam-pending-trades", "Pending trade offers: {{n}}", &[("n", &n)]);
    view! {
        <span class="mq-badge" role="status" aria-label=label>
            {if n > 9 { "9+".to_owned() } else { n.to_string() }}
        </span>
    }
}

/// Said once: that others can see their playtime.
/// Whether the notice that playtime is visible is still to be read.
pub fn owes_notice(member: &Member) -> bool {
    member.playtime.as_ref().is_some_and(|p| !p.notice_dismissed && p.playtime_privacy == "public")
}

pub fn notice(member: &Member) -> Option<AnyView> {
    let t = use_t("games-hub");
    let playtime = member.playtime.as_ref()?;
    if playtime.notice_dismissed || playtime.playtime_privacy != "public" {
        return None;
    }
    let view = view! {
        <aside class="mq-notice" aria-label=t.s("playtime-notice-label", "Playtime visibility")>
            {icon(Icon::Eye, "")}
            <p>
                {t
                    .s(
                        "playtime-notice-body",
                        "Your playtime is now visible to other signed-in members. You can change who sees it.",
                    )}
            </p>
            <a class="mq-text-btn" href=localized("/settings/privacy")>
                {t.s("playtime-notice-change", "Change")}
            </a>
            <button type="button" class="mq-text-btn">
                {t.s("playtime-notice-dismiss", "Got it")}
            </button>
        </aside>
    };
    Some(view.into_any())
}

/// "42 min" under an hour, "10.5 h" above (`formatPlaytime`).
fn playtime_words(seconds: f64) -> String {
    if !seconds.is_finite() || seconds <= 0.0 {
        return "0 min".to_owned();
    }
    if seconds < 3600.0 {
        return format!("{} min", (seconds / 60.0).floor());
    }
    let mut hours = seconds / 3600.0;
    // A quarter is exact in binary; `toFixed` rounds it up where Rust rounds it to even.
    if seconds % 1800.0 == 900.0 {
        hours += 0.01;
    }
    format!("{hours:.1} h")
}

/// The Friends section. A member who follows nobody gets none. Each entry carries its time: the days they are listed
/// under are the reader's own, so `browser/games.rs` groups them.
pub fn friends(friends: Option<&Friends>) -> Option<AnyView> {
    if friends.is_some_and(|friends| friends.followed == 0) {
        return None;
    }
    let t = use_t("games-friends");
    let note = |key, english| view! { <p class="mq-note">{t.s(key, english)}</p> }.into_any();
    let body = match friends {
        None => note("friends-error", "Could not load what the people you follow are playing."),
        Some(friends) if friends.in_game.is_empty() && friends.events.is_empty() => {
            note("friends-empty", "Nobody you follow has played lately.")
        }
        Some(friends) => {
            let playing = (!friends.in_game.is_empty()).then(|| {
                let people = friends.in_game.iter().map(|p| playing_row(t, p)).collect_view();
                view! {
                    <h3 class="mq-note">{t.s("friends-playing-now", "Playing now")}</h3>
                    <ul class="mq-people">{people}</ul>
                }
            });
            let events = friends.events.iter().map(|event| event_row(t, event)).collect_view();
            view! {
                <div>
                    {playing}
                    <ul class="mq-people" data-days>
                        {events}
                    </ul>
                </div>
            }
            .into_any()
        }
    };
    let view = view! {
        <section id="friends" aria-labelledby="mq-friends-h">
            <h2 id="mq-friends-h" class="mq-shelf">
                {t.s("friends-title", "Friends")}
            </h2>
            {body}
        </section>
    };
    Some(view.into_any())
}

fn person(to: String, image: Option<String>, name: &str, line: AnyView) -> AnyView {
    view! {
        <a class="mq-person" href=localized(&to)>
            {avatar(image, name, true)}
            <span class="mq-person-body">{line}</span>
        </a>
    }
    .into_any()
}

fn playing_row(t: T, playing: &Playing) -> AnyView {
    let name = playing.user.name.clone();
    let line = view! {
        <span class="mq-person-name">
            <bdi>{name.clone()}</bdi>
        </span>
        <span class="mq-person-sub">
            {t.with("friends-playing-game", "is playing {{game}}", &[("game", &playing.game.title)])}
        </span>
    };
    let to = ["/games/", &playing.game.game_id].concat();
    view! { <li>{person(to, playing.user.image.clone(), &name, line.into_any())}</li> }.into_any()
}

fn event_row(t: T, event: &Event) -> AnyView {
    let detail = event.detail.as_str().map_or_else(|| event.detail.to_string(), str::to_owned);
    let number = event.detail.as_f64().unwrap_or(0.0);
    let game = &event.game_title;
    let sentence = match event.kind.as_str() {
        "achievement" => {
            let name = if event.detail.is_null() { "" } else { &detail };
            t.with("friends-event-achievement", "unlocked {{name}}", &[("name", &name)])
        }
        "badge" => t.with(
            "friends-event-badge",
            "crafted a level {{level}} badge for {{game}}",
            &[("level", &number), ("game", game)],
        ),
        "review" => {
            t.with("friends-event-review", "rated {{game}} {{stars}} out of 5", &[("game", game), ("stars", &number)])
        }
        "thread" => t.with("friends-event-thread", "started a thread in {{game}}", &[("game", game)]),
        _ => t.with(
            "friends-event-played",
            "played {{game}} for {{time}}",
            &[("game", game), ("time", &playtime_words(number))],
        ),
    };
    let thread = event.thread_id.as_deref().filter(|_| event.kind == "thread");
    // An achievement belongs to no title, so it goes to the member's profile.
    let to = match thread {
        Some(id) => ["/games/hub/", &event.game_id, "/t/", id].concat(),
        None if !event.game_id.is_empty() => ["/games/", &event.game_id].concat(),
        None => ["/games/profile/", event.user.handle.as_deref().unwrap_or(&event.user.user_id)].concat(),
    };
    let topic = (event.kind == "thread").then(|| event.detail.as_str().map(str::to_owned)).flatten();
    let line = view! {
        <span class="mq-person-name">
            <bdi>{event.user.name.clone()}</bdi>
            " "
            {sentence}
        </span>
        {topic
            .map(|topic| {
                view! {
                    <span class="mq-person-sub" dir="auto">
                        {topic}
                    </span>
                }
            })}
    };
    view! { <li data-at=event.at.clone()>{person(to, event.user.image.clone(), &event.user.name, line.into_any())}</li> }
        .into_any()
}

#[cfg(test)]
mod tests {
    use super::playtime_words;

    #[test]
    fn playtime_reads_as_reacts_does() {
        for (seconds, words) in
            [(0.0, "0 min"), (2519.0, "41 min"), (3600.0, "1.0 h"), (4500.0, "1.3 h"), (8100.0, "2.3 h")]
        {
            assert_eq!(playtime_words(seconds), words);
        }
    }
}
