//! `/arcade`: the Arcade Pass in the Steam-style frame (`components/steam/ArcadePage.tsx`, `SteamShell.tsx`). The
//! frame is its own, so the page is `bare`; its styles are React's (`components/steam/steam.css`). The drawer, the
//! clock, claiming and the party are `browser/arcade.rs`.

use std::collections::HashMap;

use leptos::prelude::*;
use serde::Deserialize;

use super::{Answers, Drawn, drawn};
use crate::address::Address;
use crate::calc::store::{coin, coins};
use crate::i18n::{Locale, use_t};
use crate::icons::{Icon, icon};
use crate::shell::cookie::CookieNotice;
use crate::viewer::{User, use_user};

pub(super) fn asks(_: &Address) -> Vec<String> {
    vec!["/api/arcade/page".to_owned()]
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Page {
    signed_in: bool,
    board: Board,
    ranked: Ranked,
    pending_trades: usize,
}

#[derive(Deserialize)]
struct Board {
    challenges: Vec<Challenge>,
    streak: Option<Streak>,
}

#[derive(Deserialize)]
struct Challenge {
    id: String,
    game: String,
    title: String,
    target: f64,
    progress: f64,
    xp: i64,
    coins: i64,
    completed: bool,
    claimed: bool,
}

#[derive(Deserialize)]
struct Streak {
    current: usize,
    best: i64,
}

#[derive(Deserialize)]
struct Ranked {
    games: Vec<Ladder>,
    ratings: Vec<Rating>,
    incoming: usize,
}

#[derive(Deserialize)]
struct Ladder {
    id: String,
    name: String,
}

#[derive(Deserialize)]
struct Rating {
    game: String,
    rating: f64,
    wins: i64,
    losses: i64,
}

/// A challenge's game as the build drew it (`arcade()` in `scripts/web-rs/data.ts`).
#[derive(Deserialize)]
struct Art {
    title: String,
    href: String,
    app: bool,
    card: String,
    back: String,
}

/// `Intl.NumberFormat` for the figures here: whole numbers, and an accuracy of up to three decimals.
fn figure(value: f64) -> String {
    let code = Locale::current().code;
    let thousandths = (value * 1000.0).round() as i64;
    let whole = coins(code, thousandths / 1000);
    let rest = (thousandths % 1000).abs();
    if rest == 0 {
        return whole;
    }
    let mark = if matches!(code, "es" | "pt" | "fr" | "ru") { "," } else { "." };
    let digits = format!("{rest:03}");
    [&whole, mark, digits.trim_end_matches('0')].concat()
}

pub(super) fn draw(address: &Address, answers: &Answers) -> Option<Drawn> {
    // React's route sends this one to /compete.
    if address.query("sub") == Some("leaderboard") {
        return None;
    }
    let page: Page = answers.found(0)?;
    let art: HashMap<String, Art> = answers.found(1)?;
    let user = use_user();
    // A session the page did not get the reader of: React sorts it out.
    if page.signed_in != user.is_some() {
        return None;
    }
    let pending = page.pending_trades;
    drawn(view! {
        <div class="steam" data-arcade data-member=user.as_ref().map(|user| user.id.clone())>
            {top_bar(user.clone(), pending)}
            <div class="stm-body">{body(&page, &art)}</div>
            {bottom_bar()}
        </div>
        <CookieNotice />
    })
}

fn badge(n: usize) -> impl IntoView + use<> {
    let label = use_t("games-hub").with("steam-pending-trades", "Pending trade offers: {{n}}", &[("n", &n)]);
    view! {
        <span class="stm-nav-badge" role="status" aria-label=label.into_owned()>
            {if n > 9 { "9+".to_owned() } else { n.to_string() }}
        </span>
    }
}

fn avatar(user: &User) -> impl IntoView + use<> {
    let name = user.name.as_deref().or(user.handle.as_deref()).unwrap_or_default();
    match user.image.clone().filter(|image| !image.is_empty()) {
        Some(src) => view! { <img class="stm-avatar" src=src alt="" width="32" height="32" /> }.into_any(),
        None => view! {
            <span class="stm-avatar stm-avatar-fallback" aria-hidden="true">
                {name.chars().next().map(|c| c.to_uppercase().to_string())}
            </span>
        }
        .into_any(),
    }
}

/// The top row's four places, the Arcade being this one.
fn tabs(pending: usize) -> impl IntoView + use<> {
    let t = use_t("games-hub");
    [
        ("/games/store", t.s("steam-nav-store", "Store")),
        ("/games", t.s("steam-nav-library", "Library")),
        ("/games/market", t.s("steam-nav-community", "Community")),
        ("/arcade", t.s("steam-nav-arcade", "Arcade")),
    ]
    .into_iter()
    .map(|(to, label)| {
        let here = to == "/arcade";
        view! {
            <a href=to data-tab-current=here.then_some("true") aria-current=here.then_some("page")>
                {label}
                {(to == "/games/market" && pending > 0).then(|| badge(pending))}
            </a>
        }
    })
    .collect_view()
}

fn logo() -> impl IntoView {
    view! {
        <img src="/favicon.svg" alt="" width="36" height="36" />
        <span>"RMH Studios"</span>
    }
}

/// The reader's own link, or the way to sign in.
fn who(user: Option<&User>, class: Option<&'static str>) -> impl IntoView + use<> {
    let t = use_t("games-hub");
    match user {
        Some(user) => {
            let name = user.name.clone().or_else(|| user.handle.clone()).unwrap_or_default();
            let id = user.handle.clone().unwrap_or_else(|| user.id.clone());
            view! {
                <a href=["/games/profile/", &id].concat() class=class>
                    {avatar(user)}
                    <span>{name}</span>
                </a>
            }
            .into_any()
        }
        None => view! { <a href="/login?callbackURL=%2Farcade">{t.s("steam-sign-in", "Sign in")}</a> }.into_any(),
    }
}

fn top_bar(user: Option<User>, pending: usize) -> impl IntoView {
    let t = use_t("games-hub");
    let close = t.s("steam-menu-close", "Close menu");
    view! {
        <header class="stm-topbar">
            <button
                type="button"
                class="stm-burger"
                data-act="menu"
                aria-expanded="false"
                aria-controls="stm-drawer"
                aria-label=t.s("steam-menu", "Menu")
            >
                {icon(Icon::Menu, "")}
            </button>
            <a href="/" class="stm-logo" aria-label=t.s("steam-home", "RMH Studios home")>{logo()}</a>
            <nav class="stm-nav" aria-label=t.s("steam-nav", "Main")>{tabs(pending)}</nav>
            <div class="stm-user">{who(user.as_ref(), None)}</div>
            <div id="stm-drawer" class="stm-drawer" data-open="false" inert="">
                <button type="button" class="stm-drawer-backdrop" tabindex="-1" data-act="shut" aria-label=close></button>
                <nav class="stm-drawer-panel" aria-label=t.s("steam-nav", "Main")>
                    <div class="stm-drawer-head">
                        <a href="/" class="stm-logo">{logo()}</a>
                        <button type="button" class="stm-burger" data-act="close" aria-label=close>
                            {icon(Icon::X, "")}
                        </button>
                    </div>
                    {tabs(pending)}
                    <hr />
                    {who(user.as_ref(), Some("stm-drawer-user"))}
                    <a href="/settings/privacy">{t.s("steam-playtime-settings", "Playtime settings")}</a>
                    <a href="/messages">{t.s("steam-friends-chat", "Friends & Chat")}</a>
                </nav>
            </div>
        </header>
    }
}

fn bottom_bar() -> impl IntoView {
    let t = use_t("games-hub");
    view! {
        <footer class="stm-bottombar">
            <a href="/create/builds">{icon(Icon::Plus, "")} {t.s("steam-add-game", "Add a Game")}</a>
            <a href="/settings/privacy">
                {icon(Icon::Settings, "")} {t.s("steam-playtime-settings", "Playtime settings")}
            </a>
            <a href="/messages">{icon(Icon::MessageSquare, "")} {t.s("steam-friends-chat", "Friends & Chat")}</a>
        </footer>
    }
}

fn body(page: &Page, art: &HashMap<String, Art>) -> impl IntoView + use<> {
    let t = use_t("site");
    let board = &page.board;
    let done = board.challenges.iter().filter(|c| c.completed).count();
    let total = board.challenges.len();
    let today = if page.signed_in {
        t.with("arcade-today-done", "Done today: {{done}} of {{total}}", &[("done", &done), ("total", &total)])
            .into_owned()
    } else {
        t.s("arcade-today-out", "Sign in to have your runs counted.").to_owned()
    };
    // The art is a span of the build's own drawing, so it stands in the frame itself and not in a wrapper.
    let backdrop: String = board.challenges.iter().filter_map(|c| art.get(&c.game)).map(|a| a.back.as_str()).collect();
    view! {
        <div class="stm-web stm-arcade">
            <main>
                <header class="stm-arc-hero">
                    <div class="stm-arc-backdrop" aria-hidden="true" inner_html=backdrop></div>
                    <div class="stm-col">
                        <h1>
                            <span>{t.s("arcade-page-title", "Arcade")}</span>
                            {t.s("arcade-title", "Arcade Pass")}
                        </h1>
                        <p>
                            {t.s(
                                "arcade-hero-body",
                                "Three challenges a day, each in a different game. Finish one to keep your streak.",
                            )}
                        </p>
                        <div class="stm-arc-hero-row">
                            <a href="/compete" class="stm-btn stm-btn-blue">
                                {icon(Icon::Swords, "")}
                                {t.s("arcade-open-compete", "Compete")}
                            </a>
                            <p class="stm-arc-clock">
                                {t.s("arcade-resets-in", "Resets in")} " "
                                <span data-clock>"--:--:--"</span>
                            </p>
                        </div>
                    </div>
                </header>
                <div class="stm-col stm-arc-cols">
                    <section aria-labelledby="stm-arc-today">
                        <div class="stm-shelf-top">
                            <div>
                                <h2 id="stm-arc-today">{t.s("arcade-today", "Today’s challenges")}</h2>
                                <p data-done>{today}</p>
                            </div>
                        </div>
                        <ul class="stm-arc-list">
                            {board
                                .challenges
                                .iter()
                                .map(|c| view! { <li data-challenge=c.id.clone()>{challenge(c, art.get(&c.game))}</li> })
                                .collect_view()}
                        </ul>
                    </section>
                    <aside>
                        {if page.signed_in {
                            signed_in_boxes(board.streak.as_ref()).into_any()
                        } else {
                            sign_in_box().into_any()
                        }}
                        {ranked(&page.ranked, page.signed_in)}
                        <section class="stm-box" aria-labelledby="stm-arc-how">
                            <h2 id="stm-arc-how">{t.s("arcade-how-title", "How it works")}</h2>
                            <p>
                                {t.s(
                                    "arcade-how-body-v2",
                                    "Hit the target in the listed game, then come back here to claim the XP and coins. New challenges arrive at midnight UTC, and a day with none finished ends the streak.",
                                )}
                            </p>
                        </section>
                    </aside>
                </div>
            </main>
        </div>
    }
}

fn challenge(c: &Challenge, art: Option<&Art>) -> impl IntoView + use<> {
    let t = use_t("site");
    let hub = use_t("games-hub");
    let pct = (c.progress / c.target * 100.0).round().clamp(0.0, 100.0) as i64;
    let act = if c.claimed {
        view! {
            <span class="stm-arc-done">{icon(Icon::Check, "")} {t.s("arcade-claimed-label", "Claimed")}</span>
        }
        .into_any()
    } else if c.completed {
        view! {
            <button type="button" class="stm-btn stm-btn-play" data-act="claim" data-id=c.id.clone()>
                {icon(Icon::Gift, "")}
                {t.s("arcade-claim", "Claim")}
            </button>
        }
        .into_any()
    } else {
        art.map(|art| {
            let label = if art.app { hub.s("steam-launch", "Launch") } else { hub.s("play", "Play") };
            view! { <a href=art.href.clone() class="stm-btn stm-btn-play">{icon(Icon::Play, "")} {label}</a> }
        })
        .into_any()
    };
    view! {
        <article class="stm-arc-card" data-claimed=c.claimed.then_some("true")>
            {art.map(|art| {
                view! {
                    <a
                        href=["/games/", &c.game].concat()
                        class="stm-arc-art"
                        aria-label=art.title.clone()
                        inner_html=art.card.clone()
                    ></a>
                }
            })}
            <div class="stm-arc-body">
                <h3>{c.title.clone()}</h3>
                <p class="stm-arc-reward">
                    <span>
                        {icon(Icon::Zap, "")}
                        {t.with("arcade-reward-xp", "{{n}} XP", &[("n", &c.xp)]).into_owned()}
                    </span>
                    {(c.coins > 0)
                        .then(|| {
                            let coins = usize::try_from(c.coins).unwrap_or_default();
                            let words = t
                                .count("arcade-reward-coins", "{{count}} coin", "{{count}} coins", coins)
                                .into_owned();
                            view! { <span inner_html=coin("stm-arc-coin") + &crate::calc::html::esc(&words)></span> }
                        })}
                </p>
                <div class="stm-ach-progress">
                    <div class="stm-bar stm-bar-thin" aria-hidden="true">
                        <div class="stm-bar-fill" style=format!("width:{pct}%")></div>
                    </div>
                    // Kept left to right: in Arabic the two numbers would swap sides around the slash.
                    <span dir="ltr">{figure(c.progress)} " / " {figure(c.target)}</span>
                </div>
            </div>
            <div class="stm-arc-act">{act}</div>
        </article>
    }
}

fn signed_in_boxes(streak: Option<&Streak>) -> impl IntoView + use<> {
    let t = use_t("site");
    let current = streak.map_or(0, |s| s.current);
    let best = streak.map_or(0, |s| s.best);
    let start = use_t("site").s("party-start", "Start a party");
    view! {
        <section class="stm-box" aria-labelledby="stm-arc-streak" data-streak>
            <h2 id="stm-arc-streak">{t.s("arcade-streak-title", "Your streak")}</h2>
            <p class="stm-arc-streak">
                {icon(Icon::Flame, "")}
                {t.count("arcade-streak-days", "{{count}} day", "{{count}} days", current).into_owned()}
            </p>
            <p class="stm-muted">{t.with("arcade-best-streak", "Best: {{best}}", &[("best", &best)]).into_owned()}</p>
        </section>
        <div class="stm-box stm-legacy">
            <section class="relative py-3">
                <div class="mb-3 flex flex-wrap items-center gap-x-2 gap-y-2">
                    {icon(Icon::Users, "h-4 w-4 shrink-0 text-site-accent")}
                    <h2 class="site-section-label">{t.s("party-heading", "Party up")}</h2>
                </div>
                <div class="flex flex-wrap items-center gap-2" data-party>
                    <button
                        type="button"
                        data-slot="button"
                        data-variant="default"
                        data-size="sm"
                        class=crate::ui::button::DEFAULT_SM
                        data-act="party-start"
                    >
                        {icon(Icon::UserPlus, "h-4 w-4")}
                        {start}
                    </button>
                </div>
            </section>
        </div>
    }
}

fn sign_in_box() -> impl IntoView {
    let t = use_t("site");
    view! {
        <section class="stm-box" aria-labelledby="stm-arc-signin">
            <h2 id="stm-arc-signin">{t.s("arcade-signin-title", "Keep your progress")}</h2>
            <p>{t.s("arcade-signin-body", "Sign in to claim XP and coins, build a streak and play with a party.")}</p>
            <a href="/login?callbackURL=%2Farcade" class="stm-btn stm-btn-blue">{t.s("sign-in", "Sign in")}</a>
        </section>
    }
}

/// The ratings, or the games that have a ladder. The ladders themselves are on `/compete`.
fn ranked(ranked: &Ranked, signed_in: bool) -> impl IntoView + use<> {
    let t = use_t("feed");
    let name = |id: &str| ranked.games.iter().find(|g| g.id == id).map_or(id, |g| &g.name).to_owned();
    let new = (ranked.incoming > 0).then(|| {
        let n = ranked.incoming;
        let words = t.count("ranked-summary-challenges", "{{count}} new", "{{count}} new", n).into_owned();
        view! { <span class="stm-nav-badge">{words}</span> }
    });
    let body = if signed_in && !ranked.ratings.is_empty() {
        view! {
            <ul class="stm-arc-ratings">
                {ranked
                    .ratings
                    .iter()
                    .map(|r| {
                        let record = t
                            .with(
                                "ranked-summary-record",
                                "{{wins}}W · {{losses}}L",
                                &[("wins", &r.wins), ("losses", &r.losses)],
                            )
                            .into_owned();
                        view! {
                            <li>
                                <span>{name(&r.game)}</span>
                                <strong>{figure(r.rating)}</strong>
                                <span class="stm-muted">{record}</span>
                            </li>
                        }
                    })
                    .collect_view()}
            </ul>
        }
        .into_any()
    } else {
        let words = if signed_in {
            t.s("ranked-summary-none", "Challenge other players to climb the leaderboards.")
        } else {
            t.s("ranked-summary-signed-out", "Sign in to compete in ranked matches.")
        };
        view! {
            <p>{words}</p>
            <ul class="stm-tags">{ranked.games.iter().map(|g| view! { <li>{g.name.clone()}</li> }).collect_view()}</ul>
        }
        .into_any()
    };
    view! {
        <section class="stm-box" aria-labelledby="stm-arc-ranked">
            <h2 id="stm-arc-ranked">{t.s("ranked", "Ranked")} {new}</h2>
            {body}
            <a href="/compete?tab=ranked" class="stm-btn">{t.s("ranked-summary-open", "View ladders")}</a>
        </section>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn figures_are_written_as_intl_writes_them() {
        Owner::new().with(|| {
            provide_context(Locale::ENGLISH);
            assert_eq!(figure(25000.0), "25,000");
            assert_eq!(figure(0.95), "0.95");
            assert_eq!(figure(0.9512), "0.951");
            assert_eq!(figure(0.0), "0");
        });
    }
}
