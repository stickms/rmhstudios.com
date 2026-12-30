//! The title, the choice of dreamer and the lobbies (`ui/Menus.tsx`), in the markup and classes of the React page, so
//! that its sheet serves both.

use kit::{Html, act, html, use_t};

use super::boards::{Load, Member, Squad};
use super::net::Online;
use super::{Msg, Rift};
use crate::engine::data::{self, ART, CHAR_IDS, CharId, DIFFICULTIES, Difficulty};

pub const DIFF_COLOR: [&str; 4] = ["#5fe0b0", "#7fdcff", "#ffb14d", "#ff5ccd"];

pub fn color_of(level: Difficulty) -> &'static str {
    DIFF_COLOR[DIFFICULTIES.iter().position(|d| *d == level).unwrap_or(1)]
}

pub fn level_name(level: Difficulty) -> &'static str {
    let t = use_t("c-dream-rift");
    match level {
        Difficulty::Easy => t.s("menu-diff-easy", "easy"),
        Difficulty::Normal => t.s("menu-diff-normal", "normal"),
        Difficulty::Hard => t.s("menu-diff-hard", "hard"),
        Difficulty::Lunatic => t.s("menu-diff-lunatic", "lunatic"),
    }
}

pub fn backdrop(dim: bool) -> Html {
    // From the table, which has no player's words in it.
    let markup = ART.backdrop.0;
    match dim {
        true => Html::from_already_escaped(markup.replacen(
            "class=\"drm-backdrop \"",
            "class=\"drm-backdrop drm-backdrop--dim\"",
            1,
        )),
        false => Html::from_already_escaped_const(markup),
    }
}

/// One frame of a sheet of four in a row, as a picture of the size asked for.
pub fn portrait(url: &str, size: u32, class: &str) -> Html {
    let style = [
        "width:",
        &size.to_string(),
        "px;height:",
        &size.to_string(),
        "px;background-image:url(",
        url,
        ");background-repeat:no-repeat;background-size:",
        &(4 * size).to_string(),
        "px auto;background-position:-",
        &size.to_string(),
        "px 0px;image-rendering:pixelated",
    ]
    .concat();
    html! { div class=(class) style=(style) {} }
}

pub fn button(msg: &Msg, class: &str, ghost: bool, disabled: bool, label: &str) -> Html {
    let kind = if ghost { "drm-btn drm-btn--ghost " } else { "drm-btn drm-btn--primary " };
    html! {
        button type="button" class={ (kind) (class) } disabled[disabled] data-do=(act(msg)) {
            span class="drm-btn__label" { (label) }
        }
    }
}

fn diff_picker(value: Difficulty, msg: fn(Difficulty) -> Msg) -> Html {
    html! {
        div class="drm-diff" {
            @for level in DIFFICULTIES {
                button type="button" class="drm-chip" aria-pressed=(if level == value { "true" } else { "false" })
                    style={ "--drm-diff: " (color_of(level)) } data-do=(act(&msg(level))) { (level_name(level)) }
            }
        }
    }
}

fn delay(i: u8) -> &'static str {
    [
        "",
        "animation-delay: 0.17s",
        "animation-delay: 0.24s",
        "animation-delay: 0.31s",
        "animation-delay: 0.38s",
        "animation-delay: 0.45s",
        "animation-delay: 0.52s",
    ][usize::from(i)]
}

fn assist_line(class: &str) -> Html {
    let t = use_t("more-game-assists");
    html! {
        p role="status" aria-live="polite" class=(class) {
            (t.s("coop-line", "In co-op only Calm visuals and Colour-safe apply."))
        }
    }
}

fn dialog(close: &Msg, label: &str, body: Html) -> Html {
    html! {
        div class="dr-overlay" {
            div class="dr-shade" data-do=(act(close)) {}
            div class="drm-dialog dr-dialog" role="dialog" aria-modal="true" aria-label=(label) { (body) }
        }
    }
}

impl Rift {
    pub fn title(&self) -> Html {
        let t = use_t("c-dream-rift");
        let sprite = data::character(self.prefs.character);
        let action = use_t("f-action");
        html! {
            div class="drm-root drm-root--title" {
                (backdrop(false))
                div class="drm-sprite" aria-hidden="true" {
                    div class="drm-sprite__body" {
                        div class="drm-sprite__shot" { i {} i {} i {} }
                        (portrait(&sprite.sheet, 192, "drm-sprite__img"))
                    }
                    div class="drm-sprite__shadow" {}
                }
                div class="relative" {
                    div class="drm-logo-wrap" {
                        h1 class="drm-rise m-0" {
                            img class="drm-logo" src="/images/games/logos/dream-rift.svg"
                                alt=(t.s("title", "Dream Rift")) width="1120" height="556";
                        }
                    }
                    p class="drm-rise drm-tagline" style=(delay(1)) {
                        (t.s("menu-tagline", "A danmaku bullet hell · solo or up to 4-player co-op"))
                    }
                }
                div class="drm-menu" {
                    div class="drm-rise" style=(delay(2)) {
                        (button(&Msg::Single, "w-full", false, false, t.s("menu-single", "Single Player")))
                    }
                    div class="drm-rise" style=(delay(3)) {
                        (button(&Msg::Multi, "w-full", true, false, t.s("menu-multi", "Multiplayer Lobbies")))
                    }
                    div class="drm-rise" style=(delay(4)) {
                        (button(&Msg::Leaderboard, "w-full", true, false, t.s("menu-leaderboard", "Leaderboard")))
                    }
                    div class="drm-rise" style=(delay(4)) {
                        button type="button" class="dr-plaque rounded-sm px-5 py-3 text-sm font-semibold w-full"
                            data-do=(act(&Msg::PracticeMenu)) { (action.s("dr-practice-entry", "Spell Practice")) }
                    }
                    div class="drm-rise drm-menu__row" style=(delay(5)) {
                        (button(&Msg::Settings, "flex-1", true, false, t.s("menu-settings", "Settings")))
                        (button(&Msg::Help(true), "flex-1", true, false, t.s("menu-how-to-play", "How to Play")))
                    }
                    div class="drm-rise" style=(delay(6)) {
                        // A link, so that leaving works as every link does.
                        a class="drm-btn drm-btn--ghost w-full" href="/games" {
                            span class="drm-btn__label" { (t.s("menu-quit", "Quit")) }
                        }
                    }
                }
                p class="drm-rise drm-hint" style=(delay(6)) {
                    (t.s("menu-controls-hint", "Move: Arrows/WASD · Shoot: Z · Bomb: X · Focus: Shift · Pause: Esc · or play by touch"))
                }
                @if self.help { (self.help_dialog()) }
            }
        }
    }

    fn help_dialog(&self) -> Html {
        let t = use_t("c-dream-rift");
        let rules = [
            (t.s("menu-help-hitbox-term", "Hitbox"), t.s("menu-help-hitbox", "Your true hitbox is the tiny dot at your center. Hold Shift (Focus) to see it and move slowly for precise dodging.")),
            (t.s("menu-help-graze-term", "Graze"), t.s("menu-help-graze", "Pass close to bullets without dying to earn score.")),
            (t.s("menu-help-items-term", "Items"), t.s("menu-help-items", "Collect P power to strengthen your shots, and pt for points.")),
            (t.s("menu-help-bomb-term", "Bomb"), t.s("menu-help-bomb", "Press X to clear the screen and save you in a pinch. You even get a brief window to bomb right after being hit.")),
            (t.s("menu-help-spell-term", "Spell cards"), t.s("menu-help-spell", "Capture a boss spell card by defeating it before the timer runs out.")),
            (t.s("menu-help-coop-term", "Co-op"), t.s("menu-help-coop", "You only die from hits on your own screen, so lag never kills you. The boss fight stays in sync for everyone.")),
        ];
        let title = t.s("menu-help-title", "How to Play");
        let close = Msg::Help(false);
        dialog(
            &close,
            title,
            html! {
                h2 class="drm-h" { (title) }
                p class="sr-only" { (t.s("menu-help-desc", "Controls and rules for Dream Rift.")) }
                ul class="drm-help" {
                    @for (term, rule) in rules { li { strong { (term) } (rule) } }
                }
                (button(&close, "w-full", false, false, t.s("menu-help-ok", "Got it")))
            },
        )
    }

    pub fn char_select(&self) -> Html {
        let t = use_t("c-dream-rift");
        html! {
            div class="drm-root" {
                (backdrop(true))
                div class="drm-col" {
                    h2 class="drm-rise drm-h" { (t.s("menu-choose-title", "Choose Your Dreamer")) }
                    div class="drm-chars" {
                        @for id in CHAR_IDS {
                            @let c = data::character(id);
                            button type="button" class="drm-char" style={ "--drm-char: " (c.accent) }
                                aria-pressed=(if self.prefs.character == id { "true" } else { "false" })
                                data-do=(act(&Msg::Char(id))) {
                                div class="drm-char__frame" { (portrait(&c.sheet, 120, "")) }
                                div class="drm-char__name" { (c.name) }
                                div class="drm-char__title" { (c.title) }
                                div class="drm-char__shot" { (c.shot_type) }
                            }
                        }
                    }
                    div class="mx-auto mt-8 w-full max-w-md" {
                        div class="drm-label" { (t.s("menu-difficulty", "Difficulty")) }
                        (diff_picker(self.prefs.difficulty, Msg::Level))
                    }
                    div class="mx-auto mt-8 flex w-full max-w-md gap-4" {
                        (button(&Msg::Back, "flex-1", true, false, t.s("menu-back", "Back")))
                        (button(&Msg::Enter, "flex-[2]", false, false, t.s("menu-enter-rift", "Enter the Rift")))
                    }
                }
            }
        }
    }

    pub fn browser(&self) -> Html {
        let t = use_t("c-dream-rift");
        let online = self.net.online == Online::Connected;
        let status = match self.net.online {
            Online::Connected => t.s("menu-online", "online"),
            Online::Connecting => "connecting",
            Online::Idle => "idle",
        };
        let quick = t.s("menu-quickplay-title", "Quick Play");
        let coop = use_t("dream-rift-coop");
        html! {
            div class="drm-root" {
                (backdrop(true))
                div class="drm-col drm-col--narrow" {
                    div class="drm-head" {
                        h2 class="drm-h" { (t.s("menu-lobbies-title", "Multiplayer Lobbies")) }
                        span class="drm-status" data-on=(if online { "true" } else { "false" }) { (status) }
                    }
                    @if let Some(error) = &self.net.error { div class="drm-error" role="alert" { (error) } }
                    div class="drm-grid2" {
                        div class="drm-panel" {
                            div class="drm-panel-title" { (quick) }
                            p class="drm-muted mb-4 mt-0 text-[15px] leading-snug" {
                                (t.s("menu-quickplay-desc", "Jump into the first open public lobby, or start a new one."))
                            }
                            (button(&Msg::Quickplay, "w-full", false, !self.net.has_hub, quick))
                        }
                        div class="drm-panel" {
                            div class="drm-panel-title" { (t.s("menu-create-title", "Create Lobby")) }
                            div class="mb-4" { (diff_picker(self.prefs.difficulty, Msg::Level)) }
                            label class="drm-check" {
                                input type="checkbox" checked[self.net.public]
                                    data-change=(act(&Msg::Public("$value".into())));
                                (t.s("menu-public-check", "Public (listed & findable)"))
                            }
                            (button(&Msg::Create, "w-full", false, !self.net.has_hub, t.s("menu-create", "Create")))
                        }
                    }
                    div class="drm-panel drm-panel--flat mt-5" {
                        div class="drm-join" {
                            label class="sr-only" for="drm-lobby-code" { (t.s("menu-code-label", "Lobby code")) }
                            input id="drm-lobby-code" class="drm-field" value=(self.net.code) maxlength="6"
                                placeholder=(t.s("menu-code-placeholder", "ENTER CODE")) autocomplete="off"
                                spellcheck="false" data-input=(act(&Msg::Code("$value".into())));
                            (button(&Msg::JoinCode, "", false, self.net.code.chars().count() < 4 || !self.net.has_hub,
                                t.s("menu-join", "Join")))
                        }
                    }
                    div class="mt-7" {
                        div class="drm-label" { (t.s("menu-public-lobbies", "Public Lobbies")) }
                        @if self.net.browse.is_empty() {
                            div class="drm-empty" { (t.s("menu-no-lobbies", "No open lobbies — create one!")) }
                        } @else {
                            div class="drm-list" {
                                @for l in &self.net.browse {
                                    @let level = l.difficulty.unwrap_or(Difficulty::Normal);
                                    button type="button" class="drm-row" data-key=(l.code)
                                        data-do=(act(&Msg::Join(l.code.clone()))) {
                                        div class="min-w-0" {
                                            div class="drm-row__name" {
                                                (t.with("menu-lobby-rift", "{{name}}'s rift", &[("name", &l.host_name)]))
                                            }
                                            div class="drm-row__meta" {
                                                (l.code) " · " span style={ "color: " (color_of(level)) } { (level_name(level)) }
                                            }
                                        }
                                        div class="drm-count" {
                                            span { (l.player_count) "/" (l.max_players) }
                                            span class="drm-pip" aria-hidden="true" {}
                                            span class="sr-only" { (t.s("menu-players", "players")) }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    (button(&Msg::Mine(true), "mt-7", true, false, coop.s("your-runs", "Your co-op runs")))
                    (button(&Msg::Back, "mt-3", true, false, t.s("menu-back", "Back")))
                }
                @if self.mine.open { (self.mine_dialog()) }
            }
        }
    }

    fn mine_dialog(&self) -> Html {
        let t = use_t("dream-rift-coop");
        let title = t.s("your-runs", "Your co-op runs");
        let close = Msg::Mine(false);
        let refusal = self.mine.refusal.as_deref().unwrap_or("Something went wrong.");
        dialog(
            &close,
            title,
            html! {
                h2 class="drm-h" { (title) }
                p class="drm-muted" { (t.s("runs-honesty", "Scores are reported by the host's game")) }
                @match self.mine.load {
                    Load::Loading => div class="drm-empty" role="status" { (t.s("runs-loading", "Loading your runs")) },
                    Load::SignedOut => div class="drm-empty" { (t.s("runs-signed-out", "Sign in to see your co-op runs")) },
                    Load::Error => div class="drm-empty" {
                        p class="drm-error" role="alert" { (refusal) }
                        (button(&Msg::MineRetry, "", true, false, t.s("runs-retry", "Try again")))
                    },
                    Load::Ready => div {
                        @if self.mine.runs.is_empty() {
                            div class="drm-empty" { (t.s("runs-empty", "No co-op runs yet")) }
                        } @else {
                            ul class="drm-list" { @for run in &self.mine.runs { (squad_row(run)) } }
                        }
                        @if self.mine.more_failed { p class="drm-error" role="alert" { (refusal) } }
                        @if self.mine.cursor.is_some() {
                            (button(&Msg::MineMore, "w-full", true, self.mine.more_busy, t.s("runs-more", "Show more")))
                        }
                    },
                }
                (button(&close, "w-full", false, false, t.s("runs-close", "Close")))
            },
        )
    }

    pub fn room(&self) -> Html {
        let t = use_t("c-dream-rift");
        let Some(lobby) = &self.net.lobby else {
            return html! { div class="drm-root" { (backdrop(true)) } };
        };
        let me = self.me();
        let host = me.is_some_and(|m| m.is_host);
        let all_ready = lobby.players.iter().filter(|p| !p.is_host).all(|p| p.ready);
        let level = lobby.difficulty.unwrap_or(Difficulty::Normal);
        let copied = self.net.copied.is_some();
        html! {
            div class="drm-root" {
                (backdrop(true))
                div class="drm-col flex grow flex-col" {
                    div class="drm-head" {
                        div {
                            h2 class="drm-h" { (t.s("menu-room-title", "Lobby")) }
                            div class="drm-roomline" {
                                span { (t.s("menu-code", "Code")) }
                                span class="drm-code" { (lobby.code) }
                                span {
                                    "· "
                                    (if lobby.is_public { t.s("menu-public-state", "Public") } else { t.s("menu-private-state", "Private") })
                                }
                            }
                            (button(&Msg::CopyLink, "mt-4", true, false, if copied {
                                t.s("menu-link-copied", "Invite link copied")
                            } else {
                                t.s("menu-copy-link", "Copy invite link")
                            }))
                        }
                        div class="drm-head__end" {
                            div class="drm-label justify-end" { (t.s("menu-difficulty", "Difficulty")) }
                            div class="drm-row__name" style={ "color: " (color_of(level)) "; text-transform: uppercase" } {
                                (level_name(level))
                            }
                        }
                    }
                    div class="drm-slots" {
                        @for slot in 0..4usize {
                            @match lobby.players.iter().find(|p| p.slot == slot) {
                                None => div class="drm-slot drm-slot--open drm-empty" { (t.s("menu-open-slot", "Open Slot")) },
                                Some(p) => {
                                    @let c = data::character(p.char_id.unwrap_or(CharId::Bllm));
                                    @let edge = if p.ready || p.is_host { c.accent.0 } else { "#3a1a72" };
                                    div class="drm-slot drm-slot--taken" style={ "--drm-slot-edge: " (edge) } {
                                        div class="drm-char__frame" { (portrait(&c.sheet, 88, "")) }
                                        div class="drm-slot__name" title=(p.name) { (p.name) }
                                        div class="drm-slot__char" style={ "color: " (c.accent) } { (c.name) }
                                        div class="drm-slot__state" {
                                            @if p.is_host {
                                                span style="color: #ffe46b" { "★ " (t.s("menu-host", "Host")) }
                                            } @else if p.ready {
                                                span style="color: #7dffc0" { (t.s("menu-ready", "Ready")) }
                                            } @else {
                                                span class="drm-muted" { (t.s("menu-not-ready", "Not ready")) }
                                            }
                                        }
                                        @if host && !p.is_host {
                                            button type="button" class="drm-kick" data-do=(act(&Msg::Kick(slot)))
                                                aria-label=(t.with("menu-remove", "Remove {{name}}", &[("name", &p.name)])) {
                                                span aria-hidden="true" { "✕" }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    div class="drm-label" { (t.s("menu-your-char", "Your Character")) }
                    div class="drm-picks mb-5" {
                        @for id in CHAR_IDS {
                            @let c = data::character(id);
                            @let mine = me.is_some_and(|m| m.char_id == Some(id));
                            button type="button" class="drm-chip" aria-pressed=(if mine { "true" } else { "false" })
                                style={ "--drm-diff: " (c.accent) } data-do=(act(&Msg::Pick(id))) { (c.name) }
                        }
                    }
                    @if host {
                        div class="mb-5" {
                            div class="drm-label" { (t.s("menu-difficulty-host", "Difficulty (host)")) }
                            (diff_picker(level, Msg::HostLevel))
                        }
                    }
                    (assist_line("drm-muted mb-3 text-xs"))
                    div class="drm-actions" {
                        (button(&Msg::Leave, "flex-1", true, false, t.s("menu-leave", "Leave")))
                        @if host {
                            (button(&Msg::StartRun, "flex-[2]", false, !all_ready, if all_ready {
                                t.s("menu-start-run", "Start Run")
                            } else {
                                t.s("menu-waiting", "Waiting for players…")
                            }))
                        } @else {
                            (button(&Msg::Ready, "flex-[2]", false, false, if me.is_some_and(|m| m.ready) {
                                t.s("menu-cancel-ready", "Cancel Ready")
                            } else {
                                t.s("menu-ready-up", "Ready Up")
                            }))
                        }
                    }
                }
            }
        }
    }
}

pub fn clock(seconds: f64) -> String {
    let s = seconds.max(0.0).floor() as i64;
    let rest = (100 + s % 60).to_string();
    [&(s / 60).to_string(), ":", &rest[1..]].concat()
}

fn other(player: &Member) -> Html {
    let t = use_t("dream-rift-coop");
    html! {
        @if player.kind == "deleted" {
            (t.s("deleted-user", "Deleted user"))
        } @else if let Some(name) = player.name.as_deref().filter(|n| !n.is_empty()) {
            bdi dir="auto" { (name) }
        } @else {
            (t.s("a-player", "A player"))
        }
    }
}

fn squad_row(run: &Squad) -> Html {
    let t = use_t("dream-rift-coop");
    let score = kit::number(run.combined_score);
    let stage = run.stage_reached.to_string();
    let time = clock(run.time_survived);
    html! {
        li class="drm-row" data-key=(run.id) {
            div class="min-w-0" {
                div class="drm-row__name" { (t.with("run-score", "Score {{score}}", &[("score", &score)])) }
                div class="drm-row__meta" {
                    (t.with("run-meta", "{{difficulty}} · stage {{stage}} · {{time}}",
                        &[("difficulty", &run.difficulty), ("stage", &stage), ("time", &time)]))
                    @if run.cleared { " · " (t.s("run-cleared", "cleared")) }
                }
                div class="drm-row__meta" { (super::web::date_time(&run.ended_at)) }
                @if !run.players.is_empty() {
                    div class="drm-row__meta" {
                        (t.s("run-with", "With")) " "
                        @for (i, p) in run.players.iter().enumerate() {
                            span { @if i > 0 { ", " } (other(p)) }
                        }
                    }
                }
            }
        }
    }
}
