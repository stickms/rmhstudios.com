//! `/rmhmusic` (`LearnHome.tsx` with `HomeHero`, `ToolCards`, `StreakChip`, `PathUnit` and `HomeFriends`): the tools,
//! the instrument, the input in use and the learning path.

use kit::Html as Markup;
use kit::cx::Answer;
use kit::{Cx, Html, T, act, html, use_t};
use serde::Deserialize;

use super::cards::{self, Cards, path_of, sign_in};
use super::today::{TEXT, practice_open};
use super::{Tab, format, tabs};
use crate::engine::content::path::path_for;
use crate::engine::content::tables::Unit;
use crate::engine::content::today::build_today;
use crate::engine::sprint::social::Friends;
use crate::engine::srs::practice_settings::DEFAULT_NEW_PER_DAY;
use crate::ui::learner::{Change, Field, Input, Instrument, Load, ProgressRow};
use crate::ui::shell::{self, Icon, PRIMARY, t};
use crate::ui::social::parts::avatar;
use crate::ui::social::text::{friend_short_line, learner_name};
use crate::ui::{Msg as App, Screen, Shared, input};

/// Where today's check-in is remembered, as its day in UTC (`hooks/useStreak.ts`).
pub const STREAK_KEY: &str = "rmh-streak-last-checkin";
const STREAK_URL: &str = "/api/streak";
/// After this long without a streak its slot stops pulsing.
const GIVE_UP_MS: f64 = 8000.0;
pub const FRIENDS_URL: &str = "/api/rmhmusic/friends?limit=3";
const BOX: &str = "inline-flex h-11 w-16 shrink-0 items-center justify-center gap-1.5";
const INPUT_TEXT: &str = "flex min-h-10 min-w-0 items-end";
const INPUT_ROW: &str = "flex min-h-11 min-w-0 items-center gap-4";

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Streak {
    current: i64,
    #[serde(default)]
    reward: i64,
    #[serde(default)]
    freeze_used: i64,
}

#[derive(Default)]
pub struct Landing {
    cards: Cards,
    streak: Option<Streak>,
    gave_up: bool,
    friends: Option<Friends>,
    /// Today's key, when the request under way is the check-in.
    checking: Option<String>,
}

#[cfg(target_arch = "wasm32")]
fn kept(key: &str) -> Option<String> {
    kit::browser::kept(key)
}
#[cfg(not(target_arch = "wasm32"))]
fn kept(_: &str) -> Option<String> {
    None
}

fn msg(m: super::Msg) -> App {
    App::Home(m)
}

/// A clef-and-note glyph: filled once a star is earned, open while it can be played, dashed while it cannot yet.
pub(crate) fn notehead(kind: &str, class: &str) -> Markup {
    html! {
        svg viewBox="0 0 16 12" aria-hidden="true" focusable="false" class={ "h-3 w-4 shrink-0 overflow-visible " (class) } {
            ellipse cx="8" cy="6" rx="6.5" ry="4.4" transform="rotate(-20 8 6)"
                fill=(if kind == "filled" { "currentColor" } else { "none" }) stroke="currentColor" stroke-width="1.6"
                stroke-dasharray=[(kind == "dashed").then_some("2.4 2")] {}
        }
    }
}

fn lucide(body: &'static str, class: &str) -> Markup {
    html! {
        svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none"
            stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" class=(class)
            aria-hidden="true" { (Markup::from_already_escaped_const(body)) }
    }
}

const EYE: &str = r#"<path d="M2.062 12.348a1 1 0 0 1 0-.696 10.75 10.75 0 0 1 19.876 0 1 1 0 0 1 0 .696 10.75 10.75 0 0 1-19.876 0"/><circle cx="12" cy="12" r="3"/>"#;
const GAUGE: &str = r#"<path d="m12 14 4-4"/><path d="M3.34 19a10 10 0 1 1 17.32 0"/>"#;
const LIST_MUSIC: &str =
    r#"<path d="M16 5H3"/><path d="M11 12H3"/><path d="M11 19H3"/><path d="M21 16V5"/><circle cx="18" cy="16" r="3"/>"#;
const HISTORY: &str =
    r#"<path d="M3 12a9 9 0 1 0 9-9 9.75 9.75 0 0 0-6.74 2.74L3 8"/><path d="M3 3v5h5"/><path d="M12 7v5l4 2"/>"#;
const FLAME: &str =
    r#"<path d="M12 3q1 4 4 6.5t3 5.5a1 1 0 0 1-14 0 5 5 0 0 1 1-3 1 1 0 0 0 5 0c0-2-1.5-3-1.5-5q0-2 2.5-4"/>"#;

fn tools(t: T) -> Markup {
    let history = use_t("music-history");
    let all = [
        (
            "/rmhmusic/sprint",
            EYE,
            t.s("sprint-home-link", "Sight reading"),
            t.s("sprint-home-card", "Read notes against the clock."),
        ),
        (
            "/rmhmusic/tuner",
            GAUGE,
            t.s("tuner-home-link", "Tuner"),
            t.s("tuner-home-card", "Tune up, or see the note you play."),
        ),
        (
            "/rmhmusic/songs",
            LIST_MUSIC,
            t.s("songs-home-link", "Songs"),
            t.s("songs-home-card", "Play along with a score."),
        ),
        (
            "/rmhmusic/history",
            HISTORY,
            history.s("home-link", "Practice history"),
            history.s("home-card", "Minutes, goal days and every song attempt."),
        ),
    ];
    html! {
        nav aria-label=(t.s("tools-label", "Practice tools")) {
            ul class="grid grid-cols-1 gap-3 sm:grid-cols-2" {
                @for (to, icon, title, about) in all {
                    li class="min-w-0" {
                        a href=(to) class="rmm-sheet rmm-tool flex h-full min-h-11 min-w-0 items-start gap-3 p-4 sm:flex-col sm:gap-2" {
                            (lucide(icon, "h-5 w-5 shrink-0 text-app-accent"))
                            span class="min-w-0" {
                                span class="block text-sm font-semibold break-words text-app-text" { (title) }
                                span class="mt-0.5 block text-sm break-words text-app-text-muted" { (about) }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// One unit of the path, on a sheet of manuscript paper.
fn unit(t: T, unit: &Unit, progress: &[ProgressRow], pending: bool) -> Markup {
    let heading = ["rmm-unit-", &unit.id].concat();
    html! {
        section aria-labelledby=(heading) class="rmm-unit" data-key=(unit.id.0) {
            div class="rmm-unit__head" {
                h2 id=(heading) class="rmm-display flex min-h-18 items-end text-[1.75rem] leading-9 text-app-text sm:min-h-20 sm:text-[2rem] sm:leading-10" {
                    (unit.title.0)
                }
                div aria-hidden="true" class="rmm-unit__staff" {}
            }
            ul class="rmm-ruled" {
                @for lesson in unit.lessons.iter() {
                    @let row = if pending { None } else { progress.iter().find(|p| p.lesson_id == lesson.id.0) };
                    @let stars = row.map_or(0, |r| r.stars).clamp(0, 3);
                    @let kind = if !lesson.available { "dashed" } else if stars > 0 { "filled" } else { "open" };
                    @let state = if !lesson.available {
                        t.s("lesson-coming-soon", "Coming soon").to_owned()
                    } else if stars > 0 {
                        t.count("lesson-stars", "{{count}} star", "{{count}} stars", stars).into_owned()
                    } else if row.is_some() {
                        t.s("lesson-started", "Started").to_owned()
                    } else {
                        t.s("lesson-not-started", "Not started").to_owned()
                    };
                    li class="relative flex items-center gap-3 px-4 py-3 sm:gap-4 sm:px-8" data-key=(lesson.id.0) {
                        (notehead(kind, if lesson.available { "self-start mt-1.5 text-app-accent" } else { "self-start mt-1.5 text-app-text-dim" }))
                        div class="min-w-0 flex-1" {
                            p class=(if lesson.available { "font-medium text-app-text" } else { "text-app-text-muted" }) {
                                (lesson.title.0)
                                @if lesson.available {
                                    span aria-hidden="true" class="ms-2 inline-flex gap-0.5 align-[-1px]" {
                                        @for i in 0..3 {
                                            (notehead("filled", if i < stars { "h-2.5 w-3 text-app-accent" } else { "h-2.5 w-3 text-app-accent invisible" }))
                                        }
                                    }
                                }
                                @if !pending { span class="sr-only" { ", " (state) } }
                            }
                            p class=(if lesson.available { "text-sm text-app-text-muted" } else { "text-sm text-app-text-dim" }) {
                                (lesson.summary.0)
                            }
                        }
                        @if lesson.available {
                            button type="button" data-do=(act(&msg(super::Msg::Lesson(lesson.id.0.to_owned()))))
                                aria-label=(t.with("lesson-start-named", "Start {{title}}", &[("title", &lesson.title.0)]))
                                class={ (PRIMARY) " min-w-20 shrink-0" } {
                                (t.s("lesson-start", "Start"))
                            }
                        }
                    }
                }
            }
        }
    }
}

fn friends(t: T, found: Option<&Friends>) -> Markup {
    let Some(found) = found.filter(|f| f.opted_in && !f.friends.is_empty()) else { return html! {} };
    html! {
        section aria-labelledby="rmm-home-friends" class="space-y-2" data-key="friends" {
            h2 id="rmm-home-friends" class="text-sm leading-5 font-semibold text-app-text-muted" {
                (t.s("friends-home-heading", "Friends"))
            }
            ul class="rmm-sheet divide-y divide-app-border" {
                @for friend in &found.friends {
                    li class="flex min-h-14 items-center gap-3 px-4 py-2" {
                        (avatar(friend.user.image.as_deref(), 32))
                        span class="min-w-0 flex-1" {
                            span class="block truncate text-base leading-6 text-app-text" { (learner_name(friend.user.name.as_deref())) }
                            span class="block text-sm leading-5 text-app-text-muted" { (friend_short_line(friend)) }
                        }
                    }
                }
            }
            a href="/rmhmusic/friends" class=(TEXT) { (t.s("friends-all", "All friends")) }
        }
    }
}

impl Landing {
    fn streak(&self, t: T) -> Markup {
        if self.streak.is_none() && !self.gave_up {
            return html! { span class={ (BOX) " app-skeleton" } aria-hidden="true" {} };
        }
        let days = self.streak.map_or(0, |s| s.current);
        if days <= 0 {
            return html! { span class=(BOX) aria-hidden="true" {} };
        }
        let sentence = t.count("streak-days", "{{count}} day streak", "{{count}} day streak", days);
        html! {
            p class={ (BOX) " text-sm font-semibold text-app-text" } title=(sentence) {
                (lucide(FLAME, "h-4 w-4 shrink-0 text-app-warning"))
                span aria-hidden="true" class="tabular-nums" { (days) }
                span class="sr-only" { (sentence) }
            }
        }
    }

    /// What the reward and the freeze say, as the site's toast does.
    fn toast(&self) -> Markup {
        let Some(s) = self.streak.filter(|s| s.reward > 0 || s.freeze_used > 0) else { return html! {} };
        html! {
            p role="status" class="sr-only" data-key="streak-toast" {
                @if s.freeze_used > 0 { "🧊 Streak freeze used — your " (s.current) "-day streak survived!" }
                @if s.reward > 0 { "🔥 " (s.current) "-day streak! +" (s.reward) " coins" }
            }
        }
    }

    fn body(&self, shared: &Shared, instrument: Instrument) -> Markup {
        let t = t();
        let state = shared.learner.state();
        if let Load::Failed { unauthorized } = state {
            return html! {
                div role="alert" class="rmm-sheet space-y-3 p-4" {
                    p class="text-app-text" {
                        @if unauthorized {
                            (t.s("error-signed-out", "Your session ended. Sign in again to continue."))
                        } @else {
                            (t.s("error-load", "Couldn't load your lessons."))
                        }
                    }
                    @if unauthorized {
                        a href=(sign_in("/rmhmusic")) class=(PRIMARY) { (t.s("sign-in", "Sign in")) }
                    } @else {
                        button type="button" data-do=(act(&msg(super::Msg::Reload))) class=(PRIMARY) { (t.s("retry", "Try again")) }
                    }
                }
            };
        }
        let profile = shared.learner.profile();
        let ready = profile.is_some() && state == Load::Ready;
        let press = |to: Instrument| ready.then(|| act(&msg(super::Msg::Instrument(to))));
        let choices = [
            Tab {
                id: "piano",
                label: t.s("instrument-piano", "Piano"),
                icon: Some(Icon::Piano),
                press: press(Instrument::Piano),
            },
            Tab {
                id: "guitar",
                label: t.s("instrument-guitar", "Guitar"),
                icon: Some(Icon::Guitar),
                press: press(Instrument::Guitar),
            },
            Tab {
                id: "voice",
                label: t.s("instrument-voice", "Voice"),
                icon: Some(Icon::MicVocal),
                press: press(Instrument::Voice),
            },
        ];
        let chosen = match instrument {
            Instrument::Piano => "piano",
            Instrument::Guitar => "guitar",
            Instrument::Voice => "voice",
        };
        let played = profile.as_ref().map_or(Input::Screen, |p| p.input);
        let name = match played {
            Input::Screen => t.s("input-screen", "On-screen keys"),
            Input::Keys => t.s("input-keys", "Computer keyboard"),
            Input::Midi => t.s("input-midi", "MIDI controller"),
            Input::Mic => t.s("input-mic", "Microphone"),
        };
        // What the Today link says: whether Practice would deal anything, and how many items are due.
        let due = profile.as_ref().map(|p| {
            let new_per_day = p.new_per_day.map_or(DEFAULT_NEW_PER_DAY, |n| n as f64);
            build_today(&self.cards.rows, self.cards.at, new_per_day, path_of(p.instrument)).total_due
        });
        let open = practice_open(shared, profile.as_ref(), &self.cards);
        let needs_range = instrument == Instrument::Voice
            && profile.as_ref().is_none_or(|p| p.voice_range.as_ref().is_none_or(Option::is_none));
        let setup = act(&App::Input(input::Msg::Open));
        let button = [TEXT, " max-w-full min-w-0 py-2 text-start"].concat();
        html! {
            div class="space-y-4" {
                (tabs(t.s("instrument-label", "Instrument"), None, chosen, &choices))
                div {
                    div class=(INPUT_TEXT) {
                        @if ready {
                            p class="min-w-0 text-sm leading-5 break-words text-app-text-muted" {
                                (t.with("input-playing-with", "Playing with: {{input}}", &[("input", &name)]))
                            }
                        } @else {
                            span aria-hidden="true" class="app-skeleton h-5 w-48 max-w-full" {}
                        }
                    }
                    div class=(INPUT_ROW) {
                        button type="button" data-setup-button data-do=(setup) class=(button) {
                            span { (t.s("setup-input", "Set up input")) }
                        }
                        (crate::ui::sound::button(shared, &button))
                        @if ready && needs_range {
                            button type="button" data-do=(setup) class=(button) {
                                span { (t.s("voice-choose-link", "Choose your voice")) }
                            }
                        }
                        @if ready && (open || due.is_some_and(|d| d > 0)) {
                            a href="/rmhmusic/today" class={ (TEXT) " ms-auto shrink-0" } {
                                @if let Some(n) = due.filter(|n| *n > 0) {
                                    (t.with("today-link-due", "Today ({{n}} due)", &[("n", &format::num(n as i64))]))
                                } @else {
                                    (t.s("today-title", "Today"))
                                }
                            }
                        }
                    }
                }
                @if shared.learner.failed.contains(&Field::Instrument) {
                    p role="status" class="text-sm text-app-danger" { (t.s("error-save", "Couldn't save that change. Try again.")) }
                }
                div class="rmm-sheet" {
                    @for u in path_for(path_of(instrument)) {
                        (unit(t, u, &shared.learner.progress, !ready))
                    }
                }
                div class={ (INPUT_ROW) " flex-wrap" } {
                    a href="/rmhmusic/friends" class=(TEXT) { (t.s("friends-home-link", "Friends")) }
                }
                @if ready { (friends(t, self.friends.as_ref())) }
            }
        }
    }
}

impl Screen for Landing {
    fn enter(&mut self, _shared: &mut Shared, cx: &mut Cx<App>) {
        cards::load(cx);
        cx.get(FRIENDS_URL, |answer| msg(super::Msg::Friends(answer)));
        // One check-in a day: a `POST` the first time, a `GET` after it.
        let today = crate::engine::history::key_of((cx.clock / 86_400_000.0).floor() as i64);
        if kept(STREAK_KEY).as_deref() == Some(today.as_str()) {
            cx.get(STREAK_URL, |answer| msg(super::Msg::Streak(answer)));
        } else {
            self.checking = Some(today);
            cx.send("POST", STREAK_URL, None::<&()>, |answer| msg(super::Msg::Streak(answer)));
        }
        cx.later(GIVE_UP_MS, msg(super::Msg::StreakGaveUp));
    }

    fn update(&mut self, message: App, shared: &mut Shared, cx: &mut Cx<App>) {
        let App::Home(message) = message else { return };
        match message {
            super::Msg::Cards(answer) => self.cards.heard(answer, cx.clock),
            super::Msg::Reload => self.cards.reload(shared, cx),
            super::Msg::Instrument(to) => {
                if shared.learner.profile().is_some_and(|p| p.instrument != to) {
                    shared.learner.change(Change::Instrument(to), cx, App::Learner);
                }
            }
            super::Msg::Lesson(id) => cx.go(&["/rmhmusic/lesson/", &id].concat()),
            super::Msg::Streak(answer) => self.streak_heard(answer, cx),
            super::Msg::StreakGaveUp => self.gave_up = true,
            super::Msg::Friends(answer) => self.friends = answer.found(),
            _ => {}
        }
    }

    fn view(&self, shared: &Shared) -> Html {
        let t = t();
        let state = shared.learner.state();
        let loading = state == Load::Loading;
        let instrument = shared.learner.profile().map(|p| p.instrument).unwrap_or_default();
        let heading = match instrument {
            Instrument::Voice => t.s("heading-voice", "Learn to sing"),
            Instrument::Guitar => t.s("heading-guitar", "Learn guitar"),
            Instrument::Piano => t.s("heading-piano", "Learn piano"),
        };
        html! {
            div class="app-theme rmhmusic-theme" {
                div class="rmm-backdrop" aria-hidden="true" {}
                div class="app-page" data-key="page" {
                    div class="rmm-column mx-auto flex w-full max-w-3xl flex-1 flex-col pr-[max(1.25rem,var(--safe-right))] pl-[max(1.25rem,var(--safe-left))] min-[1800px]:max-w-4xl" {
                        header class="flex flex-wrap items-center justify-between gap-2 pt-[calc(0.5rem+var(--safe-top))]" {
                            a href="/games?kind=app"
                                class="-ms-3 flex min-h-11 min-w-0 items-center gap-1.5 rounded-app-sm px-3 py-2 text-sm font-medium text-app-text-muted transition-colors hover:text-app-text" {
                                (shell::icon(Icon::ArrowLeft, "h-4 w-4 shrink-0 rtl-flip"))
                                span { (t.s("back-to-builds", "Back to Builds")) }
                            }
                            div class="ms-auto flex shrink-0 items-center gap-2" {
                                (self.streak(t))
                                (shell::mode_toggle(shared.dark))
                            }
                        }
                        main aria-busy=[loading.then_some("true")] class="flex-1 space-y-4 pt-3 pb-8" {
                            @if loading {
                                p role="status" class="sr-only" { (t.s("loading-lessons", "Loading your lessons…")) }
                            }
                            div class="rmm-hero" {
                                div class="rmm-hero__frame" {
                                    img src="/images/games/banners/rmhmusic.webp" alt="" width="896" height="299" fetchpriority="high";
                                }
                                div class="rmm-hero__logo" {
                                    img src="/images/games/logos/rmhmusic.webp" alt=(t.s("hero-logo-alt", "RMH Music")) width="320" height="84";
                                }
                            }
                            h1 class="rmm-display text-[2.5rem] leading-[3rem] text-app-text sm:text-5xl sm:leading-[3.5rem]" { (heading) }
                            (tools(t))
                            (self.body(shared, instrument))
                        }
                        (self.toast())
                    }
                }
                (input::setup(shared))
                (crate::ui::sound::dialog(shared))
            }
        }
    }
}

impl Landing {
    fn streak_heard(&mut self, answer: Answer, cx: &mut Cx<App>) {
        let checked_in = self.checking.take();
        let Some(streak) = answer.found::<Streak>() else { return };
        if let Some(today) = checked_in {
            cx.store(STREAK_KEY, &today);
        }
        self.streak = Some(streak);
    }
}
