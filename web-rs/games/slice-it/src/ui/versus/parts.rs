//! Icons, button classes and small things the lobby, the watcher's screen and the match's cards share.

use std::borrow::Cow;

use kit::{Html, act, html, use_t};

use super::Msg;
use crate::engine::net::events::TeamId;
use crate::ui::Msg as Root;

/// What a press of `msg` sends.
pub fn on(msg: Msg) -> String {
    act(&Root::Versus(msg))
}

pub const BOMB: &str = r#"<circle cx="11" cy="13" r="9"></circle><path d="M14.35 4.65 16.3 2.7a2.41 2.41 0 0 1 3.4 0l1.6 1.6a2.4 2.4 0 0 1 0 3.4l-1.95 1.95"></path><path d="m22 2-1.5 1.5"></path>"#;
pub const CHECK: &str = r#"<path d="M20 6 9 17l-5-5"></path>"#;
pub const CHEVRON_DOWN: &str = r#"<path d="m6 9 6 6 6-6"></path>"#;
pub const CHEVRON_UP: &str = r#"<path d="m18 15-6-6-6 6"></path>"#;
pub const CROWN: &str = r#"<path d="M11.562 3.266a.5.5 0 0 1 .876 0L15.39 8.87a1 1 0 0 0 1.516.294L21.183 5.5a.5.5 0 0 1 .798.519l-2.834 10.246a1 1 0 0 1-.956.734H5.81a1 1 0 0 1-.957-.734L2.02 6.02a.5.5 0 0 1 .798-.519l4.276 3.664a1 1 0 0 0 1.516-.294z"></path><path d="M5 21h14"></path>"#;
pub const EYE: &str = r#"<path d="M2.062 12.348a1 1 0 0 1 0-.696 10.75 10.75 0 0 1 19.876 0 1 1 0 0 1 0 .696 10.75 10.75 0 0 1-19.876 0"></path><circle cx="12" cy="12" r="3"></circle>"#;
pub const EYE_OFF: &str = r#"<path d="M10.733 5.076a10.744 10.744 0 0 1 11.205 6.575 1 1 0 0 1 0 .696 10.8 10.8 0 0 1-1.444 2.49"></path><path d="M14.084 14.158a3 3 0 0 1-4.242-4.242"></path><path d="M17.479 17.499a10.75 10.75 0 0 1-15.417-5.151 1 1 0 0 1 0-.696 10.75 10.75 0 0 1 4.446-5.143"></path><path d="m2 2 20 20"></path>"#;
pub const GLOBE: &str = r#"<circle cx="12" cy="12" r="10"></circle><path d="M12 2a14.5 14.5 0 0 0 0 20 14.5 14.5 0 0 0 0-20"></path><path d="M2 12h20"></path>"#;
pub const INFO: &str =
    r#"<circle cx="12" cy="12" r="10"></circle><path d="M12 16v-4"></path><path d="M12 8h.01"></path>"#;
pub const LOADER: &str = r#"<path d="M21 12a9 9 0 1 1-6.219-8.56"></path>"#;
pub const LOCK: &str =
    r#"<rect width="18" height="11" x="3" y="11" rx="2" ry="2"></rect><path d="M7 11V7a5 5 0 0 1 10 0v4"></path>"#;
pub const MINUS: &str = r#"<path d="M5 12h14"></path>"#;
pub const ROTATE_CW: &str =
    r#"<path d="M21 12a9 9 0 1 1-9-9c2.52 0 4.93 1 6.74 2.74L21 8"></path><path d="M21 3v5h-5"></path>"#;
pub const SCALE: &str = r#"<path d="M12 3v18"></path><path d="m19 8 3 8a5 5 0 0 1-6 0zV7"></path><path d="M3 7h1a17 17 0 0 0 8-2 17 17 0 0 0 8 2h1"></path><path d="m5 8 3 8a5 5 0 0 1-6 0zV7"></path><path d="M7 21h10"></path>"#;
pub const SEND: &str = r#"<path d="M10.03 15.76a3 3 0 0 0-1.8-1.8l-5.71-2.08a1 1 0 0 1 .1-1.8l17-7a1 1 0 0 1 1.3 1.3l-7 17a1 1 0 0 1-1.86-.04z"></path><path d="M20.7 3.3 9.34 14.66"></path>"#;
pub const SETTINGS: &str = r#"<path d="M9.671 4.136a2.34 2.34 0 0 1 4.659 0 2.34 2.34 0 0 0 3.319 1.915 2.34 2.34 0 0 1 2.33 4.033 2.34 2.34 0 0 0 0 3.831 2.34 2.34 0 0 1-2.33 4.033 2.34 2.34 0 0 0-3.319 1.915 2.34 2.34 0 0 1-4.659 0 2.34 2.34 0 0 0-3.32-1.915 2.34 2.34 0 0 1-2.33-4.033 2.34 2.34 0 0 0 0-3.831A2.34 2.34 0 0 1 6.35 6.051a2.34 2.34 0 0 0 3.319-1.915"></path><circle cx="12" cy="12" r="3"></circle>"#;
pub const SHARE: &str = r#"<circle cx="18" cy="5" r="3"></circle><circle cx="6" cy="12" r="3"></circle><circle cx="18" cy="19" r="3"></circle><line x1="8.59" x2="15.42" y1="13.51" y2="17.49"></line><line x1="15.41" x2="8.59" y1="6.51" y2="10.49"></line>"#;
pub const SHUFFLE: &str = r#"<path d="m18 14 4 4-4 4"></path><path d="m18 2 4 4-4 4"></path><path d="M2 18h1.973a4 4 0 0 0 3.3-1.7l5.454-8.6a4 4 0 0 1 3.3-1.7H22"></path><path d="M2 6h1.972a4 4 0 0 1 3.6 2.2"></path><path d="M22 18h-6.041a4 4 0 0 1-3.3-1.8l-.359-.45"></path>"#;
pub const TARGET: &str = r#"<circle cx="12" cy="12" r="10"></circle><circle cx="12" cy="12" r="6"></circle><circle cx="12" cy="12" r="2"></circle>"#;
pub const USER_X: &str = r#"<path d="M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2"></path><circle cx="9" cy="7" r="4"></circle><line x1="17" x2="22" y1="8" y2="13"></line><line x1="22" x2="17" y1="8" y2="13"></line>"#;
pub const VOTE: &str = r#"<path d="m9 12 2 2 4-4"></path><path d="M5 7c0-1.1.9-2 2-2h10a2 2 0 0 1 2 2v12H5z"></path><path d="M22 19H2"></path>"#;
pub const USERS: &str = r#"<path d="M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2"></path><path d="M16 3.128a4 4 0 0 1 0 7.744"></path><path d="M22 21v-2a4 4 0 0 0-3-3.87"></path><circle cx="9" cy="7" r="4"></circle>"#;
pub const ZAP: &str = r#"<path d="M15.914 4a1.5 1.5 0 0 0-2.474-1.561l-9 9A1.5 1.5 0 0 0 5.5 14h4.002a.5.5 0 0 1 .471.666L8.086 20a1.5 1.5 0 0 0 2.475 1.56l9-9A1.5 1.5 0 0 0 18.5 10h-3.997a.5.5 0 0 1-.472-.667z"></path>"#;
pub const CIRCLE_CHECK: &str = r#"<circle cx="12" cy="12" r="10"></circle><path d="m16 9-5.5 5.5L8 12"></path>"#;

/// A lucide icon, hidden from who cannot see it.
pub fn icon(body: &'static str, class: &str) -> Html {
    html! {
        svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none"
            stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"
            class=(class) aria-hidden="true" { (Html::from_already_escaped_const(body)) }
    }
}

/// What every `Button` has (`button.tsx`), without its radius, border colour, variant and size.
macro_rules! button {
    ($own:literal) => {
        concat!(
            "relative inline-flex shrink-0 items-center justify-center gap-2 whitespace-nowrap border text-sm font-medium transition-[background-color,border-color,color,opacity] duration-(--m1) ease-[ease] disabled:pointer-events-none disabled:opacity-45 [&_svg]:pointer-events-none [&_svg:not([class*='size-'])]:size-4 [&_svg]:shrink-0 ",
            $own
        )
    };
}
pub(super) use button;

/// The variants' classes.
pub const DEFAULT: &str = button!(
    "rounded-site border-site-border bg-site-surface text-site-text hover:bg-site-bg-subtle h-9 px-4 pointer-coarse:h-11"
);
pub const GHOST: &str =
    button!("rounded-site border-transparent text-site-text hover:bg-site-bg-subtle h-9 px-4 pointer-coarse:h-11");

pub fn team_name(team: TeamId) -> &'static str {
    let t = use_t("r-slice-it");
    match team {
        TeamId::A => t.s("mp-team-a", "Team A"),
        TeamId::B => t.s("mp-team-b", "Team B"),
    }
}

pub const fn team_word(team: TeamId) -> &'static str {
    match team {
        TeamId::A => "a",
        TeamId::B => "b",
    }
}

/// `toFixed`, without the formatting of floats that weighs 20 KB.
pub fn fixed(x: f64, places: u32) -> String {
    let scale = 10_i64.pow(places);
    let all = (x.abs() * scale as f64 + 0.5) as i64;
    let sign = if x < 0.0 && all > 0 { "-" } else { "" };
    if places == 0 {
        return [sign, &all.to_string()].concat();
    }
    let decimals = (scale + all % scale).to_string();
    [sign, &(all / scale).to_string(), ".", &decimals[1..]].concat()
}

/// A racer's name, linked to their player page when they have an account.
pub fn player_link(user: Option<&str>, name: &str, class: &str) -> Html {
    match user.filter(|id| !id.is_empty()) {
        Some(id) => html! { a href={ "/slice-it/player/" (id) } class={ (class) " hover:underline" } { (name) } },
        None => html! { span class=(class) { (name) } },
    }
}

/// `formatClockSeconds`.
pub fn clock(seconds: f64) -> String {
    let s = (seconds + 0.5).floor().max(0.0) as u64;
    let rest = (100 + s % 60).to_string();
    [&(s / 60).to_string(), ":", &rest[1..]].concat()
}

/// What a lobby error's code says (`errorMessage`).
pub fn error_message(code: &str) -> Cow<'static, str> {
    let t = use_t("c-game");
    let ts = use_t("r-slice-it");
    Cow::Borrowed(match code {
        "not_found" => t.s("err-lobby-not-found", "No lobby with that code."),
        "full" => t.s("err-lobby-full", "That lobby is full."),
        "in_progress" => t.s("err-in-progress", "That match has already started."),
        "not_host" => t.s("err-not-host", "Only the host can do that."),
        "no_song" => t.s("err-no-song", "Pick a track first."),
        "too_few_players" => t.s("err-too-few", "Not everyone is ready yet."),
        "auth_required" => t.s("err-auth", "Sign in to play multiplayer."),
        "rate_limited" => t.s("err-rate-limited", "Slow down a moment."),
        "lobby_limit" => t.s("err-lobby-limit", "Too many lobbies right now. Try again shortly."),
        "song_unavailable" => t.s("err-song-gone", "That track is no longer available."),
        "vote_closed" => ts.s("mp-err-vote-closed", "That vote has already closed."),
        "teams_disabled" => ts.s("mp-err-teams-off", "This lobby is not in team mode."),
        _ => t.s("err-generic", "Something went wrong."),
    })
}
