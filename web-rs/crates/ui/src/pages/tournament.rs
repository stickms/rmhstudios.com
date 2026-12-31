//! /tournaments/:id (`app/routes/_site/tournaments.$id.tsx` and `components/tournaments/`): the fight bill. The purse
//! stands as large as the window allows, the bracket is drawn across its whole width, and every act of a player or the
//! host is where the thing it changes is. `browser/tournament.rs` sends them and reads this page's body again.

use std::collections::HashMap;

use leptos::prelude::*;
use serde::Deserialize;

use super::{Answers, Drawn, Head, Said, drawn};
use crate::address::Address;
use crate::avatar::UserAvatar;
use crate::dates::{Day, Moment};
use crate::i18n::{T, use_t};
use crate::icons::{Icon, icon};
use crate::link::Link;
use crate::ui::button::{Size, Variant};
use crate::viewer::Viewer;

#[derive(Deserialize)]
struct One {
    tournament: Tournament,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Tournament {
    id: String,
    name: String,
    game_id: String,
    game_title: Option<String>,
    format: String,
    status: String,
    entry_fee_coins: i64,
    prize_pool_coins: i64,
    seed_pool_coins: i64,
    max_players: i64,
    swiss_rounds: Option<i64>,
    player_count: i64,
    created_by_id: Option<String>,
    starts_at: Option<String>,
    check_in_minutes: Option<i64>,
    check_in_opens_at: Option<String>,
    seeding: String,
    match_deadline_hours: Option<i64>,
    #[serde(default)]
    entrants: Vec<Entrant>,
    #[serde(default)]
    matches: Vec<Match>,
    #[serde(default)]
    payouts: Vec<Payout>,
    #[serde(default)]
    rake_bps: i64,
    #[serde(default)]
    viewer_entered: bool,
    #[serde(default)]
    viewer_checked_in: bool,
    visibility: Option<String>,
    #[serde(default)]
    rating_seeding: bool,
    #[serde(default)]
    swiss: Vec<Standing>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Entrant {
    id: String,
    checked_in: bool,
    seed: Option<i64>,
    placement: Option<i64>,
    wins: i64,
    losses: i64,
    user: Option<Person>,
}

#[derive(Deserialize)]
struct Person {
    id: String,
    name: Option<String>,
    image: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Match {
    id: String,
    round: i64,
    slot: i64,
    #[serde(rename = "entrantAId")]
    a: Option<String>,
    #[serde(rename = "entrantBId")]
    b: Option<String>,
    winner_entrant_id: Option<String>,
    state: String,
    bracket: String,
    result_source: Option<String>,
    disputed: bool,
    claimed_winner_id: Option<String>,
    claimed_by_user_id: Option<String>,
    claimed_at: Option<String>,
    disputed_by_user_id: Option<String>,
    dispute_note: Option<String>,
    deadline_at: Option<String>,
    scheduled_at: Option<String>,
    proposed_at: Option<String>,
    proposed_by_user_id: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Payout {
    user_id: String,
    amount_coins: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Standing {
    id: String,
    points: f64,
    buchholz: f64,
    had_bye: bool,
}

#[derive(Deserialize)]
struct Seeding {
    entrants: Vec<Seeded>,
}

#[derive(Deserialize)]
struct Seeded {
    id: String,
    rating: Option<f64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Pickem {
    open: bool,
    complete: bool,
    picker_count: i64,
    mine: Vec<Pick>,
    leaderboard: Vec<Ranked>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Pick {
    role: String,
    entrant_id: String,
}

#[derive(Deserialize)]
struct Ranked {
    user: Option<Named>,
    points: i64,
}

#[derive(Deserialize)]
struct Named {
    name: Option<String>,
}

/// The tournament, its seeds and its pick'em, asked together.
pub(super) fn asks(address: &Address) -> Vec<String> {
    let one = ["/api/tournaments/", &crate::address::segment(address.param("id"))].concat();
    vec![one.clone(), [&one, "/seeding"].concat(), [&one, "/pickem"].concat()]
}

/// What the parts of the page share.
struct Sheet<'a> {
    t: &'a Tournament,
    viewer: Option<String>,
    /// The host or an admin.
    manage: bool,
    /// The host or an admin, while matches are played.
    report: bool,
    now: i64,
}

impl Sheet<'_> {
    fn entrant(&self, id: Option<&str>) -> Option<&Entrant> {
        let id = id?;
        self.t.entrants.iter().find(|e| e.id == id)
    }

    fn name(&self, id: Option<&str>) -> Option<&str> {
        self.entrant(id)?.user.as_ref()?.name.as_deref()
    }

    fn name_or(&self, id: Option<&str>, other: &'static str) -> String {
        self.name(id).unwrap_or(other).to_owned()
    }

    fn name_of_user(&self, user: Option<&str>, other: &'static str) -> String {
        let found = user.and_then(|user| {
            self.t.entrants.iter().filter_map(|e| e.user.as_ref()).find(|u| u.id == user)?.name.clone()
        });
        found.unwrap_or_else(|| other.to_owned())
    }

    /// The entrant the viewer plays as.
    fn mine(&self) -> Option<&str> {
        let viewer = self.viewer.as_deref()?;
        let found = self.t.entrants.iter().find(|e| e.user.as_ref().is_some_and(|u| u.id == viewer))?;
        Some(found.id.as_str())
    }

    fn seeded(&self) -> bool {
        matches!(self.t.format.as_str(), "SINGLE_ELIM" | "DOUBLE_ELIM")
    }

    /// When check-in is: `None` off, `Some(false)` not yet, `Some(true)` open.
    fn check_in(&self) -> Option<bool> {
        let opens = self.t.check_in_opens_at.as_deref().and_then(Moment::read)?;
        self.t.check_in_minutes?;
        Some(self.now >= opens.ms())
    }
}

fn viewer() -> Viewer {
    use_context::<StoredValue<Viewer>>().map(|v| v.get_value()).unwrap_or_default()
}

/// A moment the browser writes again where the reader is (`time[data-at]`). Until then it is UTC's.
fn when(at: &str) -> AnyView {
    let Some(moment) = Moment::read(at) else { return at.to_owned().into_any() };
    let minutes = moment.ms().div_euclid(60_000).rem_euclid(1440);
    let shown = format!("{}, {:02}:{:02} UTC", moment.day(Day::Medium), minutes / 60, minutes % 60);
    view! { <time datetime=moment.iso() data-at="">{shown}</time> }.into_any()
}

/// A sentence with a moment in it: `{{when}}` of `english` is a [`when`].
fn with_when(sentence: &str, at: &str) -> AnyView {
    match sentence.split_once('\u{1}') {
        Some((before, after)) => view! { {before.to_owned()} <bdi>{when(at)}</bdi> {after.to_owned()} }.into_any(),
        None => sentence.to_owned().into_any(),
    }
}

const AT: &str = "\u{1}";

fn button(variant: Variant, size: Size, act: &'static str, label: impl IntoView + 'static) -> impl IntoView {
    view! {
        <button
            type="button"
            data-slot="button"
            data-variant=variant.name()
            data-size=size.name()
            class=variant.class(size)
            data-act=act
        >
            <span data-slot="button-label" class="contents">{label}</span>
        </button>
    }
}

fn coins_words(t: T, n: i64) -> String {
    let said = t.count("n-coins", "{{n}} coin", "{{n}} coins", usize::try_from(n).unwrap_or(0));
    said.replace("{{n}}", &n.to_string())
}

fn status_word(t: T, status: &str) -> &'static str {
    match status {
        "REGISTRATION" => t.s("registering", "Registering"),
        "LIVE" => t.s("live", "Live"),
        "CANCELLED" => t.s("status-cancelled", "Cancelled"),
        _ => t.s("done-tournaments-id", "Finished"),
    }
}

fn head_of(t: &Tournament) -> Head {
    let path = ["/tournaments/", &t.id].concat();
    if t.visibility.as_deref() != Some("public") {
        return Head {
            title: [&t.name, " | RMH Studios"].concat(),
            path,
            hidden: true,
            no_canonical: true,
            ..Head::default()
        };
    }
    let game = t.game_title.clone().unwrap_or_else(|| "RMH Studios".to_owned());
    let players = if t.max_players == 1 { "player" } else { "players" };
    let coins = if t.prize_pool_coins == 1 { "coin" } else { "coins" };
    Head {
        title: format!("{} — {game} tournament | RMH Studios", t.name),
        description: format!(
            "A {game} tournament on RMH Studios: {} of {} {players}, {} {coins} in the prize pool.",
            t.player_count, t.max_players, t.prize_pool_coins
        ),
        path,
        ..Head::default()
    }
}

fn shell(id: &str, view: Option<&str>, body: AnyView) -> impl IntoView + use<> {
    let (id, view) = (id.to_owned(), view.map(str::to_owned));
    view! {
        <div
            data-slot="site-main-column"
            class="tn-page w-full min-w-0 pb-dock"
            data-id=id
            data-view=view
        >
            <span hidden data-shell-margin="off" data-shell-wide=""></span>
            <div class="tn-body">{body}</div>
        </div>
    }
}

fn gone() -> Option<Drawn> {
    let t = use_t("c-tournaments");
    let view = view! {
        <div data-slot="site-main-column" class="tn-page w-full min-w-0 pb-dock">
            <header data-slot="page-header" class="page-heading">
                <div class="page-heading__meta">
                    <Link to="/compete?tab=tournaments" class="page-heading__back">
                        {icon(Icon::ArrowLeft, "")}
                        <span>{t.s("back", "Back to tournaments")}</span>
                    </Link>
                </div>
                <h1 class="t-title">{t.s("title-tournaments-id", "Tournament")}</h1>
            </header>
            <p class="tn-gone">
                {icon(Icon::Trophy, "size-8")}
                <span>{t.s("not-found", "This tournament no longer exists.")}</span>
            </p>
        </div>
    };
    let head = Head {
        title: "Tournament | RMH Studios".to_owned(),
        path: "/tournaments".to_owned(),
        hidden: true,
        no_canonical: true,
        ..Head::default()
    };
    drawn(view).map(|d| d.with_head(head).with_status(404))
}

fn read(answers: &Answers) -> Option<Said<Tournament>> {
    Some(match answers.said::<One>(0)? {
        Said::Found(one) => Said::Found(one.tournament),
        Said::Missing => Said::Missing,
    })
}

pub(super) fn page(address: &Address, answers: &Answers) -> Option<Drawn> {
    let Said::Found(t) = read(answers)? else { return gone() };
    let head = head_of(&t);
    let chosen = match address.query("view") {
        Some("rounds") => Some("rounds"),
        Some("bracket") => Some("bracket"),
        _ => None,
    };
    let id = t.id.clone();
    let body = body(&t, answers);
    drawn(shell(&id, chosen, body)).map(|d| d.with_head(head))
}

/// The body alone, as the browser asks for it after an act.
pub(super) fn part(_: &Address, answers: &Answers) -> Option<Drawn> {
    let Said::Found(t) = read(answers)? else { return None };
    drawn(body(&t, answers))
}

fn body(t: &Tournament, answers: &Answers) -> AnyView {
    let viewer = viewer();
    let id = viewer.user.as_ref().map(|u| u.id.clone());
    let admin = viewer.user.as_ref().is_some_and(|u| u.is_admin);
    let manage = id.is_some() && (id == t.created_by_id || admin);
    let sheet = Sheet { t, viewer: id, manage, report: manage && t.status == "LIVE", now: super::create::now_ms() };
    let seeding = answers.0.get(1).and_then(|_| match answers.said::<Seeding>(1) {
        Some(Said::Found(seeding)) => Some(seeding),
        _ => None,
    });
    let pickem = (t.format == "SINGLE_ELIM" && t.status != "CANCELLED")
        .then(|| match answers.said::<Pickem>(2) {
            Some(Said::Found(pickem)) => Some(pickem),
            _ => None,
        })
        .flatten();
    let cancelled = t.status == "CANCELLED";
    let drawn_bracket = t.status == "LIVE" || t.status == "COMPLETE" || (cancelled && !t.matches.is_empty());

    view! {
        {bill(&sheet)}
        {host_desk(&sheet, seeding.as_ref())}
        {drawn_bracket.then(|| bracket(&sheet))}
        {(t.format == "SWISS" && t.status != "REGISTRATION").then(|| swiss(&sheet))}
        {pickem.map(|p| picks(&sheet, &p))}
        {cancelled
            .then(|| {
                let said = use_t("tournament-prizes")
                    .s("cancelled-refunded", "Cancelled — entry fees were refunded");
                view! { <p class="tn-note">{said}</p> }
            })}
        {entrants(&sheet)}
    }
    .into_any()
}

/// The name, the purse and what there is to do.
fn bill(s: &Sheet<'_>) -> impl IntoView {
    let t = s.t;
    let words = use_t("c-tournaments");
    let purse = if t.prize_pool_coins > 0 { t.prize_pool_coins } else { t.seed_pool_coins };
    let full = t.player_count >= t.max_players;
    let registration = t.status == "REGISTRATION";
    let winner = s.t.entrants.iter().find(|e| e.placement == Some(1));
    let fee =
        if t.entry_fee_coins > 0 { coins_words(words, t.entry_fee_coins) } else { words.s("free", "Free").to_owned() };
    let game = t.game_title.clone().unwrap_or_else(|| t.game_id.clone());
    let format = match t.format.as_str() {
        "DOUBLE_ELIM" => use_t("double-elimination").s("double-elim", "Double elimination"),
        "ROUND_ROBIN" => words.s("round-robin", "Round robin"),
        "SWISS" => use_t("f-competitive").s("swiss-short", "Swiss"),
        _ => words.s("single-elim", "Single elimination"),
    };
    let register = if t.entry_fee_coins > 0 {
        words.with("register-fee", "Register · {{n}} 🪙", &[("n", &t.entry_fee_coins)]).into_owned()
    } else {
        words.s("register", "Register").to_owned()
    };
    // With nothing to win, the field is the headline.
    let (headline, big, coin) = if purse > 0 {
        (words.s("prize-pool", "Prize pool"), purse.to_string(), true)
    } else {
        (words.s("players", "Players"), format!("{}/{}", t.player_count, t.max_players), false)
    };
    let digits = big.len();
    view! {
        <header data-slot="page-header" class="tn-bill">
            <div class="tn-bill__top">
                <Link to="/compete?tab=tournaments" class="page-heading__back">
                    {icon(Icon::ArrowLeft, "")}
                    <span>{words.s("back", "Back to tournaments")}</span>
                </Link>
                <span class="tn-status" data-status=t.status.clone()>{status_word(words, &t.status)}</span>
            </div>
            <h1 class="t-title tn-title" dir="auto" style=crate::layout::poster(&t.name)>{t.name.clone()}</h1>
            <div class="tn-card">
                <dl class="tn-purse" style=format!("--digits:{digits}")>
                    <dt>{headline}</dt>
                    <dd>
                        <bdi>{big}</bdi>
                        {coin.then(|| icon(Icon::Coins, "tn-purse__coin"))}
                    </dd>
                </dl>
                <dl class="tn-facts">
                    <div>
                        <dt>{words.s("game", "Game")}</dt>
                        <dd><bdi>{game}</bdi></dd>
                    </div>
                    <div>
                        <dt>{words.s("format", "Format")}</dt>
                        <dd>{format}</dd>
                    </div>
                    {coin
                        .then(|| {
                            view! {
                                <div>
                                    <dt>{words.s("players", "Players")}</dt>
                                    <dd><bdi>{format!("{}/{}", t.player_count, t.max_players)}</bdi></dd>
                                </div>
                            }
                        })}
                    <div>
                        <dt>{words.s("entry-fee", "Entry fee")}</dt>
                        <dd><bdi>{fee}</bdi></dd>
                    </div>
                </dl>
            </div>
            {(t.status == "COMPLETE")
                .then_some(winner)
                .flatten()
                .map(|w| {
                    view! {
                        <p class="tn-champion">
                            {icon(Icon::Trophy, "size-10")}
                            <span>
                                <span class="t-label">{words.s("champion", "Champion")}</span>
                                <strong dir="auto">
                                    {w.user.as_ref().and_then(|u| u.name.clone()).unwrap_or_default()}
                                </strong>
                            </span>
                        </p>
                    }
                })}
            <div class="tn-acts">
                {(registration && s.viewer.is_some() && !t.viewer_entered && !full)
                    .then(|| button(Variant::Primary, Size::Default, "register", register))}
                {(registration && t.viewer_entered)
                    .then(|| {
                        button(Variant::Default, Size::Default, "withdraw", words.s("withdraw", "Withdraw"))
                    })}
                {(registration && s.manage)
                    .then(|| {
                        view! {
                            <button
                                type="button"
                                data-slot="button"
                                data-variant=Variant::Default.name()
                                data-size="default"
                                class=Variant::Default.class(Size::Default)
                                data-act="start"
                                disabled=t.player_count < 2
                            >
                                {icon(Icon::Play, "size-4")}
                                <span data-slot="button-label" class="contents">
                                    {words.s("start", "Start")}
                                </span>
                            </button>
                        }
                    })}
                {((registration || t.status == "LIVE") && s.manage)
                    .then(|| {
                        button(
                            Variant::Danger,
                            Size::Default,
                            "cancel",
                            words.s("cancel-tournaments-id", "Cancel & refund"),
                        )
                    })}
            </div>
        </header>
    }
}

/// Check-in, seeding and the match deadline.
fn host_desk(s: &Sheet<'_>, seeding: Option<&Seeding>) -> impl IntoView {
    let t = s.t;
    let registration = t.status == "REGISTRATION";
    let check_in = (registration && (t.check_in_minutes.is_some() || s.manage)).then(|| check_in(s));
    let seeding = registration.then(|| seeding_panel(s, seeding));
    let deadline = (s.manage && (registration || t.status == "LIVE")).then(|| deadline(s));
    (registration || deadline.is_some()).then(|| view! { <div class="tn-desk">{check_in}{seeding}{deadline}</div> })
}

fn select(
    id: &'static str,
    act: &'static str,
    disabled: bool,
    options: Vec<(String, String, bool)>,
    value: &str,
) -> AnyView {
    let options = options
        .into_iter()
        .map(|(key, label, off)| {
            let chosen = key == value;
            view! { <option value=key selected=chosen disabled=off>{label}</option> }
        })
        .collect_view();
    view! {
        <select id=id class="tn-input" data-change=act disabled=disabled aria-describedby=[id, "-help"].concat()>
            {options}
        </select>
    }
    .into_any()
}

fn check_in(s: &Sheet<'_>) -> impl IntoView {
    let t = s.t;
    let words = use_t("tournament-checkin");
    let phase = s.check_in();
    let checked = t.entrants.iter().filter(|e| e.checked_in).count();
    let entered = s.viewer.is_some() && t.viewer_entered;
    let has_start = t.starts_at.is_some();
    let value = t.check_in_minutes.map(|m| m.to_string()).unwrap_or_default();
    let mut options = vec![(String::new(), words.s("window-off", "Off").to_owned(), false)];
    for minutes in [10, 15, 30, 60] {
        let label = words.count(
            "window-minutes",
            "{{count}} minute before the start",
            "{{count}} minutes before the start",
            minutes,
        );
        options.push((minutes.to_string(), label.into_owned(), false));
    }
    let shown = if has_start { value.clone() } else { String::new() };
    let off = !has_start && value.is_empty();
    view! {
        <section class="tn-panel" aria-labelledby="checkin-heading">
            <h2 id="checkin-heading" class="t-heading">{words.s("heading", "Check-in")}</h2>
            {phase
                .map(|open| {
                    let line = if open {
                        words
                            .s(
                                "is-open",
                                "Check-in is open. Players who have not checked in are removed and refunded when the host starts.",
                            )
                            .into_any()
                    } else {
                        let at = t.check_in_opens_at.clone().unwrap_or_default();
                        let said = words
                            .with(
                                "opens-at",
                                "Check-in opens {{when}} ({{relative}}).",
                                &[("when", &AT), ("relative", &"\u{4}")],
                            );
                        let (before, after) = said.split_once('\u{4}').unwrap_or((said.as_ref(), ""));
                        view! {
                            {with_when(before, &at)}
                            <span data-rel=at.clone()></span>
                            {after.to_owned()}
                        }
                        .into_any()
                    };
                    let opens = (!open).then(|| t.check_in_opens_at.clone()).flatten();
                    view! {
                        <p data-opens=opens>{line}</p>
                        <p class="t-meta" aria-live="polite">
                            {words
                                .with(
                                    "count",
                                    "{{checkedIn}} of {{total}} checked in",
                                    &[("checkedIn", &checked), ("total", &t.entrants.len())],
                                )
                                .into_owned()}
                        </p>
                        {(entered && open)
                            .then(|| {
                                if t.viewer_checked_in {
                                    view! {
                                        <p class="t-label tn-done">
                                            {icon(Icon::Check, "size-4")}
                                            {words.s("you-checked-in", "Checked in")}
                                        </p>
                                    }
                                        .into_any()
                                } else {
                                    button(
                                        Variant::Primary,
                                        Size::Default,
                                        "checkin",
                                        words.s("check-in", "Check in"),
                                    )
                                        .into_any()
                                }
                            })}
                    }
                })}
            {s
                .manage
                .then(|| {
                    view! {
                        <div class="tn-field">
                            <label class="t-label" for="checkin-window">
                                {words.s("window-label", "Check-in window")}
                            </label>
                            {select("checkin-window", "window", off, options, &shown)}
                            {(!has_start)
                                .then(|| {
                                    view! {
                                        <p class="t-meta">
                                            {words.s("needs-start", "Set a start time to use check-in.")}
                                        </p>
                                    }
                                })}
                        </div>
                    }
                })}
        </section>
    }
}

fn method_words(words: T, method: &str) -> (&'static str, &'static str) {
    match method {
        "rating" => (
            words.s("method-rating", "By rating"),
            words.s(
                "help-rating",
                "The highest rating for this game is seed 1. Players without a rating count as 1000.",
            ),
        ),
        "random" => (
            words.s("method-random", "Random"),
            words.s("help-random", "Seeds are drawn at random when the tournament starts."),
        ),
        "manual" => (
            words.s("method-manual", "Set by hand"),
            words.s(
                "help-manual",
                "The host orders the players before the start. Anyone left out follows in sign-up order.",
            ),
        ),
        _ => (
            words.s("method-join", "By sign-up order"),
            words.s("help-join", "Players are seeded in the order they joined."),
        ),
    }
}

fn seeding_panel(s: &Sheet<'_>, view_of: Option<&Seeding>) -> impl IntoView {
    let t = s.t;
    let words = use_t("tournament-seeding");
    let method = match t.seeding.as_str() {
        m @ ("join" | "rating" | "random" | "manual") => m,
        _ => "join",
    };
    let listed = method == "rating" || (method == "manual" && s.manage);
    let editable = method == "manual" && s.manage;
    let (label, help) = method_words(words, method);
    let options = ["join", "rating", "random", "manual"]
        .into_iter()
        .map(|m| (m.to_owned(), method_words(words, m).0.to_owned(), m == "rating" && !t.rating_seeding))
        .collect();
    let choose = if s.manage {
        view! {
            <div class="tn-field">
                <label class="t-label" for="seeding-method">{words.s("field-label", "Seeding")}</label>
                {select("seeding-method", "method", false, options, method)}
                <p id="seeding-method-help" class="t-meta">{help}</p>
                {(!t.rating_seeding)
                    .then(|| {
                        view! {
                            <p class="t-meta">
                                {words.s("rating-unavailable", "Rating seeding is only available for ranked games.")}
                            </p>
                        }
                    })}
            </div>
        }
        .into_any()
    } else {
        view! { <p><strong>{label}"."</strong> " " {help}</p> }.into_any()
    };
    let table = listed.then(|| match view_of {
        None => view! {
            <div class="tn-field">
                <p class="tn-danger">{words.s("load-failed", "The seeds could not be loaded.")}</p>
                {button(Variant::Default, Size::Sm, "reread", words.s("retry", "Try again"))}
            </div>
        }
        .into_any(),
        Some(seeds) if seeds.entrants.is_empty() => {
            view! { <p class="t-meta">{words.s("no-entrants", "No one has joined yet.")}</p> }.into_any()
        }
        Some(seeds) => {
            let count = seeds.entrants.len();
            let rows = seeds
                .entrants
                .iter()
                .enumerate()
                .map(|(n, seed)| {
                    let name = s.name_or(Some(&seed.id), words.s("unknown-player", "Player"));
                    let up = words.with("move-up", "Move {{name}} up", &[("name", &name)]).into_owned();
                    let down = words.with("move-down", "Move {{name}} down", &[("name", &name)]).into_owned();
                    let rating = (method == "rating").then(|| {
                        let said = seed
                            .rating
                            .map(|r| r.to_string())
                            .unwrap_or_else(|| words.s("unrated", "Unrated").to_owned());
                        view! { <td class="tn-num">{said}</td> }
                    });
                    let moves = editable.then(|| {
                        let arrow = |act: &'static str, glyph: Icon, label: String, off: bool| {
                            view! {
                                <button
                                    type="button"
                                    data-slot="button"
                                    data-variant="ghost"
                                    data-size="icon-sm"
                                    class=Variant::Ghost.class(Size::IconSm)
                                    data-act=act
                                    aria-label=label
                                    disabled=off
                                >
                                    {icon(glyph, "size-4")}
                                </button>
                            }
                        };
                        view! {
                            <td class="tn-moves">
                                {arrow("up", Icon::ArrowUp, up, n == 0)}
                                {arrow("down", Icon::ArrowDown, down, n + 1 == count)}
                            </td>
                        }
                    });
                    view! {
                        <tr data-entrant=seed.id.clone()>
                            <td class="tn-num tn-seedno">{n + 1}</td>
                            <td class="tn-name" dir="auto">{name}</td>
                            {rating}
                            {moves}
                        </tr>
                    }
                })
                .collect_view();
            view! {
                <table class="tn-table">
                    <thead>
                        <tr>
                            <th scope="col" class="tn-num">{words.s("col-seed", "Seed")}</th>
                            <th scope="col">{words.s("col-player", "Player")}</th>
                            {(method == "rating")
                                .then(|| view! { <th scope="col" class="tn-num">{words.s("col-rating", "Rating")}</th> })}
                            {editable
                                .then(|| {
                                    view! {
                                        <th scope="col">
                                            <span class="sr-only">{words.s("col-move", "Move")}</span>
                                        </th>
                                    }
                                })}
                        </tr>
                    </thead>
                    <tbody class="tn-seeds">{rows}</tbody>
                </table>
                {editable
                    .then(|| {
                        view! {
                            <div class="tn-row">
                                <button
                                    type="button"
                                    data-slot="button"
                                    data-variant="default"
                                    data-size="default"
                                    class=Variant::Default.class(Size::Default)
                                    data-act="save-order"
                                    disabled=true
                                >
                                    <span data-slot="button-label" class="contents">
                                        {words.s("save-order", "Save order")}
                                    </span>
                                </button>
                                <p class="t-meta">
                                    {words.s("manual-note", "Only you see this order until the tournament starts.")}
                                </p>
                            </div>
                        }
                    })}
            }
            .into_any()
        }
    });
    view! {
        <section class="tn-panel" aria-labelledby="seeding-heading">
            <h2 id="seeding-heading" class="t-heading">{words.s("heading", "Seeding")}</h2>
            {choose}
            {table}
            <p class="sr-only tn-said" role="status" aria-live="polite"></p>
        </section>
    }
}

fn deadline(s: &Sheet<'_>) -> impl IntoView {
    let words = use_t("match-scheduling");
    let value = s.t.match_deadline_hours.map(|h| h.to_string()).unwrap_or_default();
    let options = [
        ("", words.s("deadline-none", "No deadline")),
        ("24", words.s("deadline-24", "24 hours")),
        ("48", words.s("deadline-48", "48 hours")),
        ("72", words.s("deadline-72", "72 hours")),
        ("168", words.s("deadline-168", "7 days")),
    ]
    .into_iter()
    .map(|(k, l)| (k.to_owned(), l.to_owned(), false))
    .collect();
    view! {
        <section class="tn-panel" aria-labelledby="deadline-heading">
            <h2 id="deadline-heading" class="t-heading">{words.s("deadline-heading", "Match deadline")}</h2>
            <div class="tn-field">
                <label class="t-label" for="match-deadline">
                    {words.s("deadline-label", "Each match must be played within")}
                </label>
                {select("match-deadline", "deadline", false, options, &value)}
                <p class="t-meta">
                    {words.s("deadline-hint", "A change applies to matches that become ready afterwards.")}
                </p>
            </div>
        </section>
    }
}

fn bracket(s: &Sheet<'_>) -> impl IntoView {
    let words = use_t("c-tournaments");
    let switchable = s.seeded() && !s.t.matches.is_empty();
    let list = use_t("bracket-list");
    let tab = |key: &'static str, label: &'static str| {
        view! {
            <button type="button" role="tab" data-act="view" data-view=key id=["bracket-view-tab-", key].concat()
                aria-controls=["bracket-view-panel-", key].concat()>
                {label}
            </button>
        }
    };
    let panels = if s.t.matches.is_empty() {
        view! {
            <p class="tn-note">
                {words.s("bracket-pending", "The bracket appears here once the host starts.")}
            </p>
        }
        .into_any()
    } else if switchable {
        view! {
            <div class="tn-view" role="tablist" aria-label=list.s("view-label", "Bracket view")>
                {tab("rounds", list.s("view-rounds", "Rounds"))}
                {tab("bracket", list.s("view-bracket", "Bracket"))}
            </div>
            <div role="tabpanel" id="bracket-view-panel-rounds" aria-labelledby="bracket-view-tab-rounds" class="tn-rounds">
                {rounds(s)}
            </div>
            <div role="tabpanel" id="bracket-view-panel-bracket" aria-labelledby="bracket-view-tab-bracket" class="tn-trees">
                {tree(s)}
            </div>
        }
        .into_any()
    } else {
        tree(s).into_any()
    };
    view! {
        <section class="tn-bracket" aria-labelledby="bracket-heading">
            <h2 id="bracket-heading" class="tn-h2">{words.s("bracket-tournaments-id", "Bracket")}</h2>
            {next_match(s)}
            {s.report.then(|| disputes(s))}
            {panels}
            {s
                .report
                .then(|| {
                    view! {
                        <p class="t-meta">
                            {words.s("report-hint", "Tap the winner of each match to advance the bracket.")}
                        </p>
                    }
                })}
        </section>
    }
}

fn schedulable(m: &Match) -> bool {
    matches!(m.state.as_str(), "READY" | "LIVE") && m.a.is_some() && m.b.is_some()
}

/// The viewer's next open match, with an agreed time first and then the nearest deadline (`nextMatchFor`).
fn next_match(s: &Sheet<'_>) -> Option<impl IntoView + use<>> {
    if s.t.status != "LIVE" {
        return None;
    }
    let mine = s.mine()?;
    let at = |v: &Option<String>| v.as_deref().and_then(Moment::read).map(Moment::ms);
    let next =
        s.t.matches
            .iter()
            .filter(|m| schedulable(m) && (m.a.as_deref() == Some(mine) || m.b.as_deref() == Some(mine)))
            .min_by_key(|m| {
                let when = at(&m.scheduled_at);
                (when.is_none(), when.or_else(|| at(&m.deadline_at)).unwrap_or(i64::MAX), m.round, m.slot)
            })?;
    let words = use_t("match-scheduling");
    let other = if next.a.as_deref() == Some(mine) { next.b.as_deref() } else { next.a.as_deref() };
    let name = s.name_or(other, words.s("someone", "Someone"));
    let line = if let Some(time) = &next.scheduled_at {
        let said = words.with("next-match-at", "vs {{name}}, {{when}}", &[("name", &name), ("when", &AT)]);
        with_when(&said, time)
    } else if let Some(time) = &next.deadline_at {
        let said = words.with("next-match-by", "vs {{name}}, play by {{when}}", &[("name", &name), ("when", &AT)]);
        with_when(&said, time)
    } else {
        words.with("next-match-open", "vs {{name}}", &[("name", &name)]).into_owned().into_any()
    };
    Some(
        view! { <p class="tn-next"><span class="t-label">{words.s("next-match", "Your next match")}</span> " · " {line}</p> },
    )
}

/// The minutes a claim has left to be answered, said.
fn claim_when(s: &Sheet<'_>, at: &str) -> String {
    let words = use_t("match-results");
    let left = Moment::read(at).map(|m| m.ms() + 15 * 60_000 - s.now).unwrap_or(0);
    if left > 0 {
        let minutes = usize::try_from((left + 59_999) / 60_000).unwrap_or(0);
        words.count("about-minutes", "about {{count}} minute", "about {{count}} minutes", minutes).into_owned()
    } else {
        words.s("waiting-for-confirmation", "waiting for confirmation").to_owned()
    }
}

fn disputes(s: &Sheet<'_>) -> Option<impl IntoView + use<>> {
    let words = use_t("match-results");
    let someone = words.s("someone", "Someone");
    let expired = |m: &Match| {
        m.claimed_winner_id.is_some()
            && m.claimed_at.as_deref().and_then(Moment::read).is_some_and(|at| s.now - at.ms() >= 15 * 60_000)
    };
    let rows: Vec<&Match> =
        s.t.matches
            .iter()
            .filter(|m| matches!(m.state.as_str(), "READY" | "LIVE") && (m.disputed || expired(m)))
            .collect();
    if rows.is_empty() {
        return None;
    }
    let rows = rows
        .into_iter()
        .map(|m| {
            let a = s.name_or(m.a.as_deref(), someone);
            let b = s.name_or(m.b.as_deref(), someone);
            let claim = match (&m.claimed_winner_id, &m.claimed_at) {
                (Some(winner), Some(at)) => Some(
                    words
                        .with(
                            "claim-detail",
                            "{{reporter}} reported {{winner}} won ({{when}})",
                            &[
                                ("reporter", &s.name_of_user(m.claimed_by_user_id.as_deref(), someone)),
                                ("winner", &s.name_or(Some(winner), someone)),
                                ("when", &claim_when(s, at)),
                            ],
                        )
                        .into_owned(),
                ),
                _ => None,
            };
            let state = if m.disputed {
                let who = s.name_of_user(m.disputed_by_user_id.as_deref(), someone);
                match &m.dispute_note {
                    Some(note) if !note.is_empty() => words
                        .with("dispute-detail-note", "{{name}} disputed: {{note}}", &[("name", &who), ("note", note)])
                        .into_owned(),
                    _ => words.with("dispute-detail", "{{name}} disputed", &[("name", &who)]).into_owned(),
                }
            } else {
                words.s("waiting-for-confirmation-label", "Waiting for confirmation").to_owned()
            };
            let decide = [m.a.clone(), m.b.clone()]
                .into_iter()
                .flatten()
                .map(|winner| {
                    let name = s.name_or(Some(&winner), someone);
                    let label = words.with("decide-won", "Decide: {{name}} won", &[("name", &name)]).into_owned();
                    view! {
                        <button type="button" data-slot="button" data-variant="default" data-size="sm"
                            class=Variant::Default.class(Size::Sm) data-act="decide" data-winner=winner data-name=name>
                            <span data-slot="button-label" class="contents">{label}</span>
                        </button>
                    }
                })
                .collect_view();
            let versus = words.with("versus", "{{a}} vs {{b}}", &[("a", &a), ("b", &b)]).into_owned();
            view! {
                <li data-match=m.id.clone()>
                    <p><bdi>{versus}</bdi></p>
                    {claim.map(|c| view! { <p class="t-meta">{c}</p> })}
                    <p class="t-meta">{state}</p>
                    <div class="tn-row">{decide}</div>
                </li>
            }
        })
        .collect_view();
    Some(view! {
        <section class="tn-disputes" aria-labelledby="disputes-heading">
            <h3 id="disputes-heading" class="t-heading">{words.s("disputes", "Disputes")}</h3>
            <ul>{rows}</ul>
        </section>
    })
}

/// A match's deadline and agreed time, and what the players and the host may do about them.
fn times(s: &Sheet<'_>, m: &Match, scope: &str) -> Option<AnyView> {
    if s.t.status != "LIVE" || !schedulable(m) {
        return None;
    }
    let words = use_t("match-scheduling");
    let someone = words.s("someone", "Someone");
    let deadline = m.deadline_at.as_deref().and_then(Moment::read);
    let overdue = deadline.is_some_and(|d| s.now > d.ms());
    let mine = s.mine().filter(|id| m.a.as_deref() == Some(*id) || m.b.as_deref() == Some(*id));
    let player = mine.is_some();
    let other = if mine == m.a.as_deref() { m.b.as_deref() } else { m.a.as_deref() };
    let proposal = m.proposed_at.as_deref().filter(|_| m.proposed_by_user_id.is_some());
    let mine_proposed = proposal.is_some() && m.proposed_by_user_id == s.viewer;
    if m.deadline_at.is_none() && m.scheduled_at.is_none() && proposal.is_none() && !player && !s.report {
        return None;
    }
    let play_by = m.deadline_at.clone().map(|at| {
        let said = words.with("play-by", "Play by {{when}}", &[("when", &AT)]);
        view! {
            <p class="t-meta">
                {overdue.then(|| view! { <span class="t-label tn-danger">{words.s("overdue", "Overdue")}</span> " · " })}
                {with_when(&said, &at)}
            </p>
        }
    });
    let agreed = m.scheduled_at.clone().map(|at| {
        let said = words.with("agreed-time", "Agreed time: {{when}}", &[("when", &AT)]);
        view! { <p class="t-meta">{with_when(&said, &at)}</p> }
    });
    let proposed = proposal.map(str::to_owned).map(|at| {
        let line = if mine_proposed {
            let said = words.with(
                "proposal-yours",
                "You proposed {{when}}. Waiting for {{name}}.",
                &[("when", &AT), ("name", &s.name_or(other, someone))],
            );
            with_when(&said, &at)
        } else {
            let by = m
                .proposed_by_user_id
                .as_deref()
                .and_then(|u| s.t.entrants.iter().find_map(|e| e.user.as_ref().filter(|p| p.id == u)))
                .and_then(|p| p.name.clone())
                .unwrap_or_else(|| s.name_or(other, someone));
            let said = words.with("proposal-from", "{{name}} proposed {{when}}", &[("name", &by), ("when", &AT)]);
            with_when(&said, &at)
        };
        view! {
            <p class="t-meta">{line}</p>
            {player
                .then(|| {
                    view! {
                        <div class="tn-row tn-idle">
                            {(!mine_proposed)
                                .then(|| {
                                    view! {
                                        <button type="button" data-slot="button" data-variant="default" data-size="sm"
                                            class=Variant::Default.class(Size::Sm) data-act="accept" data-when=at.clone()>
                                            <span data-slot="button-label" class="contents">
                                                {words.s("accept", "Accept")}
                                            </span>
                                        </button>
                                    }
                                })}
                            <button type="button" data-slot="button" data-variant="default" data-size="sm"
                                class=Variant::Default.class(Size::Sm) data-act="compose" data-kind="propose">
                                <span data-slot="button-label" class="contents">
                                    {words.s("propose-another", "Propose another")}
                                </span>
                            </button>
                        </div>
                    }
                })}
        }
    });
    let propose = (player && proposal.is_none()).then(|| {
        view! {
            <button type="button" data-slot="button" data-variant="default" data-size="sm"
                class=Variant::Default.class(Size::Sm) data-act="compose" data-kind="propose">
                <span data-slot="button-label" class="contents">{words.s("propose-time", "Propose a time")}</span>
            </button>
        }
    });
    let set = s.report.then(|| {
        view! {
            <button type="button" data-slot="button" data-variant="default" data-size="sm"
                class=Variant::Default.class(Size::Sm) data-act="compose" data-kind="host">
                <span data-slot="button-label" class="contents">{words.s("set-time", "Set time")}</span>
            </button>
        }
    });
    let clear = (s.report && m.scheduled_at.is_some())
        .then(|| button(Variant::Ghost, Size::Sm, "clear", words.s("clear-time", "Clear time")));
    let award = (s.report && overdue && m.claimed_at.is_none()).then(|| {
        let a = s.name_or(m.a.as_deref(), someone);
        let b = s.name_or(m.b.as_deref(), someone);
        view! {
            <button type="button" data-slot="button" data-variant="default" data-size="sm"
                class=Variant::Default.class(Size::Sm) data-act="award" data-a=m.a.clone() data-b=m.b.clone()
                data-an=a data-bn=b>
                <span data-slot="button-label" class="contents">{words.s("award-match", "Award match")}</span>
            </button>
        }
    });
    let field = [scope, "match-time-", &m.id].concat();
    let composer = (player || s.report).then(|| {
        view! {
            <form class="tn-compose" novalidate hidden data-deadline=m.deadline_at.clone()>
                <label class="t-label" for=field.clone() data-for="propose">
                    {words.s("propose-label", "Proposed time")}
                </label>
                <label class="t-label" for=field.clone() data-for="host" hidden>
                    {words.s("set-time-label", "Match time")}
                </label>
                <input id=field.clone() class="tn-input" type="datetime-local" />
                <p class="t-meta" data-zone hidden></p>
                <p class="t-meta tn-danger" data-problem="past" hidden>
                    {words.s("problem-past", "Pick a time in the future.")}
                </p>
                <p class="t-meta tn-danger" data-problem="deadline" hidden>
                    {words.s("problem-after-deadline", "Pick a time before the deadline.")}
                </p>
                <p class="t-meta tn-danger" data-problem="far" hidden>
                    {words.s("problem-too-far", "Pick a time within the next year.")}
                </p>
                <div class="tn-row">
                    <button type="submit" data-slot="button" data-variant="primary" data-size="sm"
                        class=Variant::Primary.class(Size::Sm) disabled=true>
                        <span data-slot="button-label" class="contents" data-for="propose">
                            {words.s("send-proposal", "Send")}
                        </span>
                        <span data-slot="button-label" class="contents" data-for="host" hidden>
                            {words.s("save-time", "Save time")}
                        </span>
                    </button>
                    {button(Variant::Ghost, Size::Sm, "compose-cancel", words.s("cancel", "Cancel"))}
                </div>
            </form>
        }
    });
    Some(
        view! {
            <div class="tn-when">
                {play_by}
                {agreed}
                {proposed}
                {composer}
                <div class="tn-row tn-idle">{propose}{set}{clear}{award}</div>
            </div>
        }
        .into_any(),
    )
}

/// What a match says and offers about its result.
fn result(s: &Sheet<'_>, m: &Match) -> Option<AnyView> {
    let words = use_t("match-results");
    let someone = words.s("someone", "Someone");
    if m.state == "COMPLETE" {
        let said = match m.result_source.as_deref()? {
            "agreement" => words.s("source-agreement", "Settled by agreement"),
            "admin" => words.s("source-host", "Settled by the host"),
            "authoritative" => words.s("source-game", "Settled by the game"),
            "walkover" => use_t("match-scheduling").s("source-walkover", "Awarded by the host: not played in time"),
            "unanswered" => words.s("source-unanswered", "Settled: not answered in time"),
            _ => return None,
        };
        return Some(view! { <p class="t-meta">{said}</p> }.into_any());
    }
    if !schedulable(m) {
        return None;
    }
    let mine = s.mine().filter(|id| m.a.as_deref() == Some(*id) || m.b.as_deref() == Some(*id));
    let player = mine.is_some();
    if m.disputed {
        return Some(
            view! {
                <p class="t-label tn-danger">{words.s("disputed", "Disputed")}</p>
                {(player || s.report)
                    .then(|| view! { <p class="t-meta">{words.s("waiting-for-host", "Waiting for the host to decide")}</p> })}
            }
            .into_any(),
        );
    }
    if let (Some(at), Some(winner)) = (&m.claimed_at, &m.claimed_winner_id) {
        let claimant = m
            .claimed_by_user_id
            .as_deref()
            .and_then(|u| s.t.entrants.iter().find(|e| e.user.as_ref().is_some_and(|p| p.id == u)));
        let mine_claim = s.viewer.is_some() && m.claimed_by_user_id == s.viewer;
        let waiting = match claimant {
            Some(c) if m.a.as_deref() == Some(c.id.as_str()) => m.b.as_deref(),
            Some(_) => m.a.as_deref(),
            None if mine == m.a.as_deref() => m.b.as_deref(),
            None => m.a.as_deref(),
        };
        let line = words
            .with(
                "claim-line",
                "{{reporter}} reported {{winner}} won · waiting for {{opponent}} ({{when}})",
                &[
                    ("reporter", &s.name_or(claimant.map(|c| c.id.as_str()), someone)),
                    ("winner", &s.name_or(Some(winner), someone)),
                    ("opponent", &s.name_or(waiting, someone)),
                    ("when", &claim_when(s, at)),
                ],
            )
            .into_owned();
        return Some(
            view! {
                <p class="t-meta">{line}</p>
                <div class="tn-row">
                    {(player && !mine_claim)
                        .then(|| {
                            view! {
                                {button(Variant::Primary, Size::Sm, "confirm", words.s("confirm", "Confirm"))}
                                {button(Variant::Default, Size::Sm, "dispute", words.s("dispute", "Dispute…"))}
                            }
                        })}
                    {mine_claim
                        .then(|| button(Variant::Default, Size::Sm, "unclaim", words.s("withdraw", "Withdraw")))}
                </div>
            }
            .into_any(),
        );
    }
    // Open, no claim: a player's report becomes a claim for the opponent to answer.
    if player && !s.report {
        let sides = [m.a.clone(), m.b.clone()]
            .into_iter()
            .flatten()
            .map(|id| {
                let name = s.name_or(Some(&id), someone);
                let label = words.with("won", "{{name}} won", &[("name", &name)]).into_owned();
                view! {
                    <button type="button" data-slot="button" data-variant="default" data-size="sm"
                        class=Variant::Default.class(Size::Sm) data-act="claim-won" data-winner=id>
                        <span data-slot="button-label" class="contents">{label}</span>
                    </button>
                }
            })
            .collect_view();
        return Some(
            view! {
                <p class="t-label">{words.s("report-result", "Report result")}</p>
                <div class="tn-row">{sides}</div>
            }
            .into_any(),
        );
    }
    None
}

/// The host's buttons that settle a match.
fn host_report(s: &Sheet<'_>, m: &Match, label: impl Fn(&str) -> String) -> Option<AnyView> {
    if !s.report || !schedulable(m) {
        return None;
    }
    let tbd = use_t("c-tournaments").s("unknown", "TBD");
    let sides = [m.a.clone(), m.b.clone()]
        .into_iter()
        .flatten()
        .map(|id| {
            let name = s.name_or(Some(&id), tbd);
            let said = label(&name);
            view! {
                <button type="button" data-slot="button" data-variant="default" data-size="sm"
                    class=Variant::Default.class(Size::Sm) data-act="report" data-winner=id aria-label=said>
                    <span data-slot="button-label" class="contents">{name}</span>
                </button>
            }
        })
        .collect_view();
    Some(view! { <div class="tn-row tn-report">{sides}</div> }.into_any())
}

fn side(s: &Sheet<'_>, m: &Match, id: Option<&str>) -> impl IntoView + use<> {
    let words = use_t("c-tournaments");
    let won = id.is_some() && m.winner_entrant_id.as_deref() == id;
    let seed = s.seeded().then(|| s.entrant(id).and_then(|e| e.seed)).flatten();
    let name = id.map(|id| s.name_or(Some(id), words.s("unknown", "TBD")));
    let empty = name.is_none();
    view! {
        <p class="tn-side" data-won=won.then_some("") data-empty=empty.then_some("")>
            {seed
                .map(|seed| {
                    let said = use_t("tournament-seeding").with("seed-label", "Seed {{seed}}", &[("seed", &seed)]);
                    view! {
                        <span class="tn-seed" aria-hidden="true">{seed}</span>
                        <span class="sr-only">{said.into_owned()}</span>
                    }
                })}
            <span class="tn-name" dir="auto">{name.unwrap_or_else(|| words.s("bye", "bye").to_owned())}</span>
            {won.then(|| icon(Icon::Trophy, "size-4"))}
        </p>
    }
}

type Column<'a> = (i64, Vec<&'a Match>);

fn columns<'a>(matches: impl Iterator<Item = &'a Match>) -> Vec<Column<'a>> {
    let mut rounds: Vec<Column<'a>> = Vec::new();
    for m in matches {
        match rounds.iter_mut().find(|(round, _)| *round == m.round) {
            Some((_, list)) => list.push(m),
            None => rounds.push((m.round, vec![m])),
        }
    }
    rounds.sort_by_key(|(round, _)| *round);
    for (_, list) in &mut rounds {
        list.sort_by_key(|m| m.slot);
    }
    rounds
}

/// The bracket's sections: winners, losers and final for double elimination, one otherwise.
fn sections<'a>(s: &Sheet<'a>) -> Vec<(&'static str, Vec<Column<'a>>)> {
    let t: &'a Tournament = s.t;
    if t.format != "DOUBLE_ELIM" {
        return vec![("all", columns(t.matches.iter()))];
    }
    [("W", &["W"][..]), ("L", &["L"][..]), ("F", &["GF", "GR"][..])]
        .into_iter()
        .map(|(id, brackets)| (id, columns(t.matches.iter().filter(|m| brackets.contains(&m.bracket.as_str())))))
        .filter(|(_, rounds)| !rounds.is_empty())
        .collect()
}

fn section_title(id: &str) -> Option<&'static str> {
    let words = use_t("double-elimination");
    match id {
        "W" => Some(words.s("winners", "Winners")),
        "L" => Some(words.s("losers", "Losers")),
        "F" => Some(words.s("final", "Final")),
        _ => None,
    }
}

fn round_label(s: &Sheet<'_>, section: &str, column: &Column<'_>, index: usize, total: usize) -> String {
    let words = use_t("c-tournaments");
    let double = use_t("double-elimination");
    let numbered = |n: i64| words.with("round-n", "Round {{n}}", &[("n", &n)]).into_owned();
    if s.t.format == "DOUBLE_ELIM" {
        return match section {
            "F" if column.1.first().is_some_and(|m| m.bracket == "GR") => {
                double.s("bracket-reset", "Bracket reset").to_owned()
            }
            "F" => double.s("grand-final", "Grand final").to_owned(),
            "W" if index + 1 == total => double.s("winners-final", "Winners final").to_owned(),
            "W" => numbered(column.0),
            _ => double.with("losers-round", "Losers round {{n}}", &[("n", &(index + 1))]).into_owned(),
        };
    }
    match s.t.format.as_str() {
        "ROUND_ROBIN" => words.s("matches", "Matches").to_owned(),
        "SWISS" => numbered(column.0),
        _ => match total as i64 - column.0 {
            0 => words.s("final", "Final").to_owned(),
            1 => words.s("semis", "Semifinals").to_owned(),
            2 => words.s("quarters", "Quarterfinals").to_owned(),
            _ => numbered(column.0),
        },
    }
}

/// The bracket drawn as a tree: a column a round.
fn tree(s: &Sheet<'_>) -> impl IntoView + use<> {
    let words = use_t("c-tournaments");
    let report = use_t("bracket-list");
    let all = sections(s);
    let joined = matches!(s.t.format.as_str(), "SINGLE_ELIM" | "DOUBLE_ELIM");
    all.into_iter()
        .map(|(id, rounds)| {
            let total = rounds.len();
            let title = section_title(id);
            let cols = rounds
                .iter()
                .enumerate()
                .map(|(index, column)| {
                    let label = round_label(s, id, column, index, total);
                    let matches = column
                        .1
                        .iter()
                        .map(|m| {
                            let cancelled = m.state == "CANCELLED";
                            view! {
                                <li>
                                    <div class="tn-match" data-match=m.id.clone() data-state=m.state.clone()>
                                        {cancelled
                                            .then(|| view! { <p class="t-meta">{words.s("match-cancelled", "Cancelled")}</p> })}
                                        {side(s, m, m.a.as_deref())}
                                        {side(s, m, m.b.as_deref())}
                                        {host_report(s, m, |name| {
                                            report
                                                .with("report-winner", "Report {{name}} won", &[("name", &name)])
                                                .into_owned()
                                        })}
                                        {times(s, m, "tree-")}
                                        {result(s, m)}
                                    </div>
                                </li>
                            }
                        })
                        .collect_view();
                    view! {
                        <div class="tn-col">
                            <h3 class="t-label">{label}</h3>
                            <ol>{matches}</ol>
                        </div>
                    }
                })
                .collect_view();
            let name = title.unwrap_or_else(|| words.s("bracket", "Tournament bracket"));
            view! {
                <div class="tn-sec">
                    {title.map(|title| view! { <h3 class="t-heading">{title}</h3> })}
                    <div class="tn-tree" role="region" aria-label=name tabindex="0" data-joined=joined.then_some(id)>
                        {cols}
                    </div>
                </div>
            }
        })
        .collect_view()
}

fn match_status(m: &Match) -> &'static str {
    let words = use_t("bracket-list");
    match m.state.as_str() {
        "BYE" => words.s("status-bye", "Bye"),
        "CANCELLED" => words.s("status-cancelled", "Cancelled"),
        "COMPLETE" => words.s("status-done", "Done"),
        _ if m.disputed => words.s("status-disputed", "Disputed"),
        _ if m.claimed_winner_id.is_some() => words.s("status-waiting-result", "Waiting for result"),
        "LIVE" => words.s("status-live", "Live"),
        "READY" => words.s("status-ready", "Ready"),
        _ => words.s("status-waiting", "Waiting for players"),
    }
}

fn result_words(s: &Sheet<'_>, m: &Match) -> String {
    let words = use_t("bracket-list");
    if let Some(winner) = &m.winner_entrant_id
        && matches!(m.state.as_str(), "COMPLETE" | "BYE")
    {
        let name = s.name_or(Some(winner), words.s("unknown", "TBD"));
        return words.with("result-won", "{{name}} won", &[("name", &name)]).into_owned();
    }
    if m.state == "CANCELLED" {
        words.s("result-not-played", "Not played").to_owned()
    } else {
        words.s("result-none", "Not played yet").to_owned()
    }
}

/// The bracket as a list: the viewer's own matches first, then every round.
fn rounds(s: &Sheet<'_>) -> impl IntoView + use<> {
    let words = use_t("bracket-list");
    let all = sections(s);
    let mut places: HashMap<&str, (usize, usize)> = HashMap::new();
    for (_, rounds) in &all {
        for (index, (_, list)) in rounds.iter().enumerate() {
            for (n, m) in list.iter().enumerate() {
                places.insert(m.id.as_str(), (index + 1, n + 1));
            }
        }
    }
    let row = |m: &Match, scope: &str| {
        let (round, place) = places.get(m.id.as_str()).copied().unwrap_or_default();
        let bye = words.s("bye", "bye");
        let a = m.a.as_deref().map_or_else(|| bye.to_owned(), |id| s.name_or(Some(id), words.s("unknown", "TBD")));
        let b = m.b.as_deref().map_or_else(|| bye.to_owned(), |id| s.name_or(Some(id), words.s("unknown", "TBD")));
        let result_said = result_words(s, m);
        let sentence = words
            .with(
                "match-sentence",
                "Round {{round}}, match {{match}}: {{a}} against {{b}}, {{result}}",
                &[("round", &round), ("match", &place), ("a", &a), ("b", &b), ("result", &result_said)],
            )
            .into_owned();
        let status = match_status(m);
        view! {
            <li class="tn-line" data-match=m.id.clone()>
                <span class="sr-only">{sentence}</span>
                <div aria-hidden="true">
                    {side(s, m, m.a.as_deref())}
                    {side(s, m, m.b.as_deref())}
                </div>
                <p class="t-meta" aria-hidden="true">{status} " · " {result_said}</p>
                {host_report(s, m, |name| {
                    words
                        .with(
                            "report-winner-round",
                            "Report {{name}} won, round {{round}}, match {{match}}",
                            &[("name", &name), ("round", &round), ("match", &place)],
                        )
                        .into_owned()
                })}
                {times(s, m, scope)}
                {result(s, m)}
            </li>
        }
    };

    // The viewer's own matches, the most pressing first (`roundsView`).
    let mine = s.mine();
    let urgency = |m: &Match| match m.state.as_str() {
        "LIVE" | "READY" => 0,
        "PENDING" => 1,
        "COMPLETE" | "BYE" => 2,
        _ => 3,
    };
    let mut yours: Vec<&Match> =
        s.t.matches
            .iter()
            .filter(|m| {
                mine.is_some_and(|id| m.a.as_deref() == Some(id) || m.b.as_deref() == Some(id))
                    && !matches!(m.state.as_str(), "BYE" | "CANCELLED")
            })
            .collect();
    yours.sort_by_key(|m| (urgency(m), m.round, m.slot));
    let yours = (!yours.is_empty()).then(|| {
        view! {
            <section class="tn-group tn-yours" aria-labelledby="rounds-yours">
                <h3 id="rounds-yours" class="t-heading">{words.s("your-matches", "Your matches")}</h3>
                <ul>{yours.iter().map(|m| row(m, "rounds-yours-")).collect_view()}</ul>
            </section>
        }
    });

    let lists = all
        .iter()
        .map(|(id, rounds)| {
            let total = rounds.len();
            let groups = rounds
                .iter()
                .enumerate()
                .map(|(index, column)| {
                    let label = round_label(s, id, column, index, total);
                    // Single elimination names its rounds "Round 2 · Quarterfinals".
                    let plain = use_t("c-tournaments").with("round-n", "Round {{n}}", &[("n", &column.0)]);
                    let heading = if s.t.format == "SINGLE_ELIM" && label != plain {
                        words
                            .with("round-heading", "Round {{n}} · {{label}}", &[("n", &(index + 1)), ("label", &label)])
                            .into_owned()
                    } else {
                        label
                    };
                    view! {
                        <section class="tn-group">
                            <h4 class="t-label">{heading}</h4>
                            <ul>{column.1.iter().map(|m| row(m, "rounds-")).collect_view()}</ul>
                        </section>
                    }
                })
                .collect_view();
            view! {
                {section_title(id).map(|title| view! { <h3 class="t-heading">{title}</h3> })}
                {groups}
            }
        })
        .collect_view();
    view! { {yours}{lists} }
}

fn swiss(s: &Sheet<'_>) -> Option<impl IntoView + use<>> {
    let t = s.t;
    if t.swiss.is_empty() {
        return None;
    }
    let words = use_t("f-competitive");
    let done = t.matches.iter().map(|m| m.round).max().unwrap_or(0).max(0);
    let heading = match t.swiss_rounds {
        Some(total) if total > 0 => format!("{} · {done}/{total}", words.s("swiss-standings", "Standings")),
        _ => words.s("swiss-standings", "Standings").to_owned(),
    };
    let rows = t
        .swiss
        .iter()
        .enumerate()
        .map(|(n, row)| {
            view! {
                <tr>
                    <td class="tn-num">{n + 1}</td>
                    <td class="tn-name">
                        <bdi>{s.name_or(Some(&row.id), "?")}</bdi>
                        {row.had_bye.then(|| view! { " " <span class="t-meta">{words.s("swiss-had-bye", "had a bye")}</span> })}
                    </td>
                    <td class="tn-num"><strong>{row.points.to_string()}</strong></td>
                    <td class="tn-num">{row.buchholz.to_string()}</td>
                </tr>
            }
        })
        .collect_view();
    Some(view! {
        <section class="tn-swiss" aria-labelledby="swiss-heading">
            <h2 id="swiss-heading" class="tn-h2">{heading}</h2>
            <table class="tn-table">
                <thead>
                    <tr>
                        <th scope="col" class="tn-num">"#"</th>
                        <th scope="col">{words.s("swiss-player", "Player")}</th>
                        <th scope="col" class="tn-num">{words.s("swiss-points", "Pts")}</th>
                        <th scope="col" class="tn-num"
                            title=words.s("swiss-buchholz-hint", "Sum of your opponents’ points — the first tiebreak")>
                            {words.s("swiss-buchholz", "Buchholz")}
                        </th>
                    </tr>
                </thead>
                <tbody>{rows}</tbody>
            </table>
        </section>
    })
}

fn picks(s: &Sheet<'_>, p: &Pickem) -> impl IntoView + use<> {
    let words = use_t("f-competitive");
    let champion = words.s("pk-champion", "Champion");
    let finalist = words.s("pk-finalist", "Finalist");
    let semi = words.s("pk-semi", "Semifinalist");
    let label = |role: &str, second: bool| match role {
        "CHAMPION" => champion.to_owned(),
        "FINALIST" => finalist.to_owned(),
        _ => format!("{semi}{}", if second { " 2" } else { " 1" }),
    };
    let blurb = words.s(
        "pk-blurb",
        "Predict how this bracket ends before it starts. Champion 8 pts, finalist 4, each semifinalist 2. No coins at stake.",
    );
    let pickers = words.with("pk-pickers", "{{n}} picking", &[("n", &p.picker_count)]).into_owned();
    let card = if p.open && s.viewer.is_some() {
        let mut semis = p.mine.iter().filter(|m| m.role == "SEMI");
        let slots = [("CHAMPION", 8, false), ("FINALIST", 4, false), ("SEMI", 2, false), ("SEMI", 2, true)]
            .into_iter()
            .map(|(role, points, second)| {
                let chosen = match role {
                    "SEMI" => semis.next().map(|m| m.entrant_id.as_str()),
                    _ => p.mine.iter().find(|m| m.role == role).map(|m| m.entrant_id.as_str()),
                };
                let options =
                    s.t.entrants
                        .iter()
                        .map(|e| {
                            let name = e.user.as_ref().and_then(|u| u.name.clone()).unwrap_or_default();
                            view! { <option value=e.id.clone() selected=chosen == Some(e.id.as_str())>{name}</option> }
                        })
                        .collect_view();
                view! {
                    <label class="tn-field">
                        <span class="t-label">{label(role, second)} " · " {points}</span>
                        <select class="tn-input" data-role=role>
                            <option value="">{words.s("pk-none", "— none —")}</option>
                            {options}
                        </select>
                    </label>
                }
            })
            .collect_view();
        view! {
            <form class="tn-picks__card" data-picks novalidate>
                <div class="tn-picks__slots">{slots}</div>
                <button type="submit" data-slot="button" data-variant="default" data-size="default"
                    class=Variant::Default.class(Size::Default)>
                    <span data-slot="button-label" class="contents">{words.s("pk-save", "Save picks")}</span>
                </button>
            </form>
        }
        .into_any()
    } else {
        let rows = p
            .mine
            .iter()
            .enumerate()
            .map(|(n, m)| {
                view! {
                    <li>
                        <span class="t-meta">{label(&m.role, n % 2 == 1)} ": "</span>
                        <bdi>{s.name_or(Some(&m.entrant_id), "?")}</bdi>
                    </li>
                }
            })
            .collect_view();
        (!p.mine.is_empty()).then(|| view! { <ul>{rows}</ul> }).into_any()
    };
    let board = (p.complete && !p.leaderboard.is_empty()).then(|| {
        let rows = p
            .leaderboard
            .iter()
            .map(|r| {
                let name = r.user.as_ref().and_then(|u| u.name.clone()).unwrap_or_else(|| "?".to_owned());
                view! { <li><bdi>{name}</bdi> <strong>{r.points}</strong></li> }
            })
            .collect_view();
        view! { <ol class="tn-ranked">{rows}</ol> }
    });
    view! {
        <section class="tn-picks" aria-labelledby="pickem-heading">
            <h2 id="pickem-heading" class="tn-h2">{words.s("pk-title", "Pick’em")}</h2>
            <p class="t-meta">{blurb} " · " {pickers}</p>
            {card}
            {board}
        </section>
    }
}

fn entrants(s: &Sheet<'_>) -> impl IntoView + use<> {
    let t = s.t;
    let words = use_t("c-tournaments");
    let prizes = use_t("tournament-prizes");
    let checks = use_t("tournament-checkin");
    let seeds = use_t("tournament-seeding");
    let registration = t.status == "REGISTRATION";
    let complete = t.status == "COMPLETE";
    let played = complete || t.status == "LIVE";
    let phase = s.check_in();
    let pool = (complete && t.prize_pool_coins > 0).then(|| {
        if t.rake_bps > 0 {
            let pct = t.rake_bps as f64 / 100.0;
            prizes
                .with(
                    "pool-rake",
                    "Prize pool: {{n}} coins, rake {{pct}}%",
                    &[("n", &t.prize_pool_coins), ("pct", &pct)],
                )
                .into_owned()
        } else {
            prizes.with("pool", "Prize pool: {{n}} coins", &[("n", &t.prize_pool_coins)]).into_owned()
        }
    });
    let rows = t
        .entrants
        .iter()
        .map(|e| {
            let name = e.user.as_ref().and_then(|u| u.name.clone()).unwrap_or_default();
            let user = e.user.as_ref().map(|u| u.id.clone());
            let image = e.user.as_ref().and_then(|u| u.image.clone());
            let rank = match e.placement {
                Some(1) => view! {
                    <span class="tn-rank" role="img" aria-label=words.s("champion", "Champion")>
                        {icon(Icon::Trophy, "size-5")}
                    </span>
                }
                .into_any(),
                Some(n @ 2..=3) => view! {
                    <span class="tn-rank">{icon(Icon::Medal, "size-5")}<span class="sr-only">"#"{n}</span></span>
                }
                .into_any(),
                Some(n) => view! { <span class="tn-rank">"#"{n}</span> }.into_any(),
                None => view! { <span class="tn-rank">{e.seed}</span> }.into_any(),
            };
            let seed = (e.placement.is_some() && s.seeded()).then_some(e.seed).flatten().map(|seed| {
                let said = seeds.with("seed-label", "Seed {{seed}}", &[("seed", &seed)]).into_owned();
                view! { <span class="t-meta">{said}</span> }
            });
            // Check-in: the mark, and the host's by-hand switch.
            let check =
                (registration && t.check_in_minutes.is_some() && (phase == Some(true) || e.checked_in || s.manage))
                    .then(|| {
                        let mark = (phase == Some(true) || e.checked_in).then(|| {
                            let said = if e.checked_in {
                                checks.s("row-checked-in", "Checked in")
                            } else {
                                checks.s("row-not-checked-in", "Not checked in")
                            };
                            view! {
                                <span class="t-meta tn-mark">
                                    {e.checked_in.then(|| icon(Icon::Check, "size-4"))}
                                    {said}
                                </span>
                            }
                        });
                        let toggle = user.clone().filter(|_| s.manage).map(|user| {
                            let (said, label) = if e.checked_in {
                                (
                                    checks.with("undo-for", "Undo check-in for {{name}}", &[("name", &name)]),
                                    checks.s("undo", "Undo"),
                                )
                            } else {
                                (
                                    checks.with("check-in-for", "Check in {{name}}", &[("name", &name)]),
                                    checks.s("check-in", "Check in"),
                                )
                            };
                            view! {
                                <button type="button" data-slot="button" data-variant="ghost" data-size="sm"
                                    class=Variant::Ghost.class(Size::Sm) data-act="mark" data-user=user
                                    data-to=(!e.checked_in).to_string() aria-label=said.into_owned()>
                                    <span data-slot="button-label" class="contents">{label}</span>
                                </button>
                            }
                        });
                        view! { <span class="tn-check">{mark}{toggle}</span> }
                    });
            let prize = complete.then(|| {
                let won = t.payouts.iter().find(|p| Some(&p.user_id) == user.as_ref()).map(|p| p.amount_coins);
                let said = match won {
                    Some(n) => prizes
                        .count("prize-won", "{{n}} coin", "{{n}} coins", usize::try_from(n).unwrap_or(0))
                        .replace("{{n}}", &n.to_string()),
                    None => prizes.s("prize-none", "—").to_owned(),
                };
                view! { <span class="tn-prize">{said}</span> }
            });
            let record = played.then(
                || view! { <span class="t-meta tn-record"><bdi>{format!("{}–{}", e.wins, e.losses)}</bdi></span> },
            );
            view! {
                <li data-won=(e.placement == Some(1)).then_some("")>
                    {rank}
                    <UserAvatar src=image alt="" size=32 fallback_name=name.clone() />
                    <span class="tn-name" dir="auto">{name.clone()}</span>
                    {seed}
                    <span class="tn-row__end">{check}{prize}{record}</span>
                </li>
            }
        })
        .collect_view();
    view! {
        <section class="tn-entrants" aria-labelledby="entrants-heading">
            <h2 id="entrants-heading" class="tn-h2">
                {words.s("entrants", "Entrants")} " (" {t.player_count} ")"
            </h2>
            {pool.map(|said| view! { <p class="t-meta">{said}</p> })}
            <ol>{rows}</ol>
        </section>
    }
}
