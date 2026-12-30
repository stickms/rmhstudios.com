//! The menus: the game's own (`MainMenu.tsx`), the callsign and lobby screens (`MultiplayerMenu.tsx`, `Lobby.tsx`), and
//! the global leaderboard (`GlobalLeaderboard.tsx`).

use kit::{Html, act, html, number, use_t};

use super::{Msg, NS, Storm, art, hub::Conn};
use crate::engine::generator::ALL;
use crate::engine::types::Category;

const LOGO: &str = "/images/games/logos/synapse-storm.svg";
const PLAYERS: usize = 8;

/// A menu screen over the backdrop.
pub fn screen(inside: Html) -> Html {
    html! {
        div class="ssm-screen" {
            (art::backdrop())
            div class="ssm-scroll" { (inside) }
        }
    }
}

fn logo(class: &str) -> Html {
    let title = use_t(NS).s("game-title", "Synapse Storm");
    html! { img class=(class) src=(LOGO) alt=(title) width="1120" height="502" decoding="async"; }
}

pub const CUSTOM: [Category; 10] = ALL;

fn category(c: Category) -> &'static str {
    let t = use_t("f-async-games");
    match c {
        Category::Math => t.s("storm-cat-math", "Math"),
        Category::Pattern => t.s("storm-cat-pattern", "Pattern"),
        Category::Language => t.s("storm-cat-language", "Language"),
        Category::Spatial => t.s("storm-cat-spatial", "Spatial"),
        Category::Memory => t.s("storm-cat-memory", "Memory"),
        Category::Reaction => t.s("storm-cat-reaction", "Reaction"),
        Category::Minigame => t.s("storm-cat-minigame", "Mini-games"),
        Category::Fling => t.s("storm-cat-fling", "Fling"),
        Category::Powerup => t.s("storm-cat-powerup", "Power-ups"),
        Category::Meta => t.s("storm-cat-meta", "Meta"),
    }
}

impl Storm {
    fn custom_picker(&self) -> Html {
        let t = use_t("f-async-games");
        // Power-ups alone would leave nothing to solve.
        let can = self.picked.iter().any(|&c| c != Category::Powerup);
        html! {
            button type="button" class="ssm-btn ssm-btn--ghost" data-do=(act(&Msg::ToggleCustom)) aria-expanded=(if self.custom_open { "true" } else { "false" }) {
                (art::icon("sliders", 18, "ssm-btn__icon"))
                (t.s("storm-custom-open", "CUSTOM STORM (TRAINING)"))
            }
            @if self.custom_open {
                div class="ssm-panel ssm-panel--pink ssm-custom" {
                    fieldset class="ssm-fieldset" {
                        legend class="ssm-legend" { (t.s("storm-custom-legend", "Challenges in your storm")) }
                        div class="ssm-checks" {
                            @for c in CUSTOM {
                                label class="ssm-check" {
                                    input type="checkbox" checked[self.picked.contains(&c)] data-change=(act(&Msg::Pick(c)));
                                    (category(c))
                                }
                            }
                        }
                    }
                    p class="ssm-note" { (t.s("storm-custom-note", "Training mode: unranked, and your score is never submitted.")) }
                    button type="button" class="ssm-btn ssm-btn--primary" data-do=(act(&Msg::Custom)) disabled[!can] {
                        (t.s("storm-custom-start", "START TRAINING STORM"))
                    }
                }
            }
        }
    }

    fn settings(&self) -> Html {
        let t = use_t(NS);
        let row = |id: &str, label: &str, value: f64, msg: Msg| {
            let percent = ((value * 100.0).round() as i64).to_string();
            html! {
                div class="ssm-row" {
                    label for=(id) { (label) }
                    input id=(id) class="ssm-range" type="range" min="0" max="100" value=(percent)
                        style={ "--val:" (percent) "%" } data-input=(act(&msg));
                    output for=(id) { (percent) "%" }
                }
            }
        };
        html! {
            div class="ssm-settings" {
                button type="button" class="ssm-toggle" data-do=(act(&Msg::ToggleSettings)) aria-expanded=(if self.settings_open { "true" } else { "false" }) {
                    (art::icon("settings", 18, "")) (t.s("settings", "Settings"))
                }
                @if self.settings_open {
                    div class="ssm-panel ssm-panel--cyan" {
                        (row("ssm-music", t.s("music", "Music"), self.sound.music_volume, Msg::Music("$value".into())))
                        (row("ssm-sfx", t.s("sound-effects", "Sound effects"), self.sound.sfx_volume, Msg::Sfx("$value".into())))
                    }
                }
            }
        }
    }

    pub fn main_menu(&self) -> Html {
        let t = use_t(NS);
        // By `of`: React has these by a computed key, so no catalog has them yet.
        let chips = [
            ("zap", "feature-reaction", "Reaction"),
            ("brain", "feature-memory", "Memory"),
            ("layers", "feature-patterns", "Patterns"),
            ("target", "feature-spatial", "Spatial"),
            ("activity", "feature-math", "Math"),
            ("timer", "feature-fast-paced", "Fast-paced"),
        ];
        let rules = [
            t.s("instruction-solve-cards", "Solve cards before they expire to maintain system stability."),
            t.s("instruction-combos", "Maintain combos to exponentially increase your score."),
            t.s("instruction-integrity", "Integrity failure occurs after 5 data casualties (Misses)."),
            t.s("instruction-difficulty", "Difficulty scales dynamically with your neural efficiency."),
        ];
        screen(html! {
            div class="ssm-main" {
                div class="ssm-play" {
                    h1 class="ssm-title" { (logo("ssm-logo")) }
                    p class="ssm-tagline" { (t.s("tagline", "Juggle a storm of micro-challenges. Stay sharp. See how long your mind can keep up before the load becomes too great.")) }
                    ul class="ssm-chips" {
                        @for (icon, key, english) in chips {
                            li class="ssm-chip" { span class="ssm-chip__icon" aria-hidden="true" { (art::icon(icon, 16, "")) } (t.of(key, english)) }
                        }
                    }
                    div class="ssm-actions" {
                        button type="button" class="ssm-btn ssm-btn--primary" data-do=(act(&Msg::Start)) {
                            (art::icon("zap", 20, "ssm-btn__icon")) (t.s("solo-neural-link", "SOLO NEURAL LINK"))
                        }
                        @if self.has_hub {
                            button type="button" class="ssm-btn ssm-btn--secondary" data-do=(act(&Msg::Multi)) {
                                (art::icon("users", 20, "ssm-btn__icon")) (t.s("multiplayer-storm", "MULTIPLAYER STORM"))
                            }
                        }
                        (self.custom_picker())
                        a class="ssm-btn ssm-btn--ghost" href="/games" {
                            (art::icon("logOut", 20, "ssm-btn__icon")) (t.s("quit", "Quit"))
                        }
                    }
                    (self.settings())
                }
                div class="ssm-side" {
                    section class="ssm-panel ssm-panel--pink" {
                        h2 class="ssm-panel-title" { (art::icon("brain", 18, "")) (t.s("transmission-protocol", "Transmission Protocol:")) }
                        ul class="ssm-protocol" { @for rule in rules { li { (rule) } } }
                    }
                    (self.leaderboard(None))
                }
            }
        })
    }

    /// `score` is the run just ended, which may beat the row that is there.
    pub fn leaderboard(&self, score: Option<i64>) -> Html {
        let t = use_t(NS);
        let me = self.user_id.as_deref();
        let entries = self.scores.as_deref();
        let listed = entries.is_some_and(|all| all.iter().any(|e| me == Some(e.user_id.as_str())));
        html! {
            div class="ss-glb" {
                div class="ss-glb-header" {
                    div class="ss-glb-header-left" {
                        (art::icon("trophy", 14, "ss-glb-trophy"))
                        span { (t.s("global-leaderboard", "GLOBAL LEADERBOARD")) }
                    }
                }
                @match entries {
                    None => div class="ss-glb-loading" { (t.s("loading", "Loading...")) },
                    Some([]) => div class="ss-glb-empty" { (t.s("no-scores-yet", "No scores yet. Be the first!")) },
                    Some(entries) => div class="ss-glb-list" {
                        @for entry in entries {
                            @let own = me == Some(entry.user_id.as_str());
                            @let beaten = own && score.is_some_and(|s| s as f64 > entry.high_score);
                            @let level = super::tenth(entry.peak_difficulty);
                            div class={ "ss-glb-row" @if own { " ss-glb-row-self" } } data-key=(entry.user_id) {
                                span class="ss-glb-rank" {
                                    @match entry.rank { 1 => "🥇", 2 => "🥈", 3 => "🥉", n => { "#" (n) } }
                                }
                                div class="ss-glb-player" {
                                    span class="ss-glb-name" {
                                        (entry.display_name)
                                        @if own { span class="ss-glb-you" { (t.s("you", "YOU")) } }
                                    }
                                    span class="ss-glb-meta" {
                                        (t.with("combo-lv", "Combo x{{combo}} · Lv.{{lv}}", &[("combo", &entry.max_combo), ("lv", &level)]))
                                    }
                                }
                                span class={ "ss-glb-score" @if beaten { " ss-glb-score-new" } } { (number(entry.high_score)) }
                            }
                        }
                    },
                }
                @if me.is_some() && !listed && entries.is_some_and(|all| !all.is_empty()) {
                    div class="ss-glb-not-ranked" { (t.s("not-ranked", "You haven't placed yet. Play a round!")) }
                }
            }
        }
    }

    pub fn multiplayer_menu(&self) -> Html {
        let t = use_t(NS);
        let open = use_t("synapse-matches").s("open", "YOUR MATCHES");
        let matches = html! {
            button type="button" class="ssm-btn ssm-btn--ghost ssm-btn--wide" data-do=(act(&Msg::OpenMatches)) { (open) }
        };
        let back = t.s("back", "BACK");
        let heading = |sub: Html| {
            html! {
                (logo("ssm-mp-logo"))
                h1 class="ss-mp-title" { (t.s("multiplayer", "MULTIPLAYER")) }
                (sub)
            }
        };
        let mp = &self.mp;
        if !mp.choosing {
            return screen(html! {
                div class="ss-mp-menu-content" {
                    (heading(html! { p class="ss-mp-subtitle" { (t.s("enter-callsign", "Enter your callsign for the neural network.")) } }))
                    div class="ssm-panel ssm-panel--cyan ssm-card" {
                        form data-submit=(act(&Msg::Connect)) {
                            div class="ss-mp-input-group" {
                                label class="ss-mp-label" for="ss-mp-display-name" { (t.s("display-name", "DISPLAY NAME")) }
                                input id="ss-mp-display-name" type="text" value=(mp.name) data-controlled data-input=(act(&Msg::Name("$value".into())))
                                    placeholder=(t.s("enter-name-placeholder", "Enter name...")) class="ss-mp-input" maxlength="20";
                            }
                            div class="ss-mp-btn-row" {
                                button type="submit" class="ssm-btn ssm-btn--primary" disabled[mp.name.trim().is_empty()] { (t.s("connect", "CONNECT")) }
                                button type="button" class="ssm-btn ssm-btn--ghost" data-do=(act(&Msg::Back)) { (back) }
                            }
                        }
                        (matches)
                    }
                }
            });
        }
        let status = match mp.conn {
            Conn::Connecting => t.s("establishing-link", "Establishing neural link...").into(),
            Conn::Connected => t.with("connected-as", "Connected as {{name}}", &[("name", &mp.name)]),
            Conn::Reconnecting => t.s("reconnecting", "Reconnecting...").into(),
            Conn::Disconnected => t.s("disconnected", "Disconnected").into(),
        };
        screen(html! {
            div class="ss-mp-menu-content" {
                (heading(html! { p class="ss-mp-subtitle" role="status" { (status) } }))
                div class="ssm-panel ssm-panel--cyan ssm-card" {
                    @if mp.conn == Conn::Connecting {
                        div class="ss-mp-loading" { span class="ssm-spinner" aria-hidden="true" {} }
                    }
                    @if mp.conn == Conn::Connected {
                        button type="button" class="ssm-btn ssm-btn--primary ssm-btn--wide" data-do=(act(&Msg::Create)) { (t.s("create-lobby", "CREATE LOBBY")) }
                        div class="ss-mp-divider" { span { (t.s("or", "OR")) } }
                        form class="ss-mp-input-group" data-submit=(act(&Msg::Join)) {
                            label class="ss-mp-label" for="ss-mp-join-code" { (t.s("join-by-code", "JOIN BY CODE")) }
                            div class="ss-mp-join-row" {
                                input id="ss-mp-join-code" type="text" value=(mp.join_code) data-controlled data-input=(act(&Msg::Code("$value".into())))
                                    placeholder="XXXXX" class="ss-mp-input ss-mp-code-input" maxlength="5" autocomplete="off" autocapitalize="characters";
                                button type="submit" class="ssm-btn ssm-btn--secondary" disabled[mp.join_code.len() < 5] { (t.s("join", "JOIN")) }
                            }
                        }
                    }
                    @if let Some(error) = &mp.error { div class="ss-mp-error" role="alert" { (error) } }
                    (matches)
                    button type="button" class="ssm-btn ssm-btn--ghost ssm-leave" data-do=(act(&Msg::Back)) { (back) }
                }
            }
        })
    }

    pub fn lobby(&self) -> Html {
        let t = use_t(NS);
        let Some(lobby) = &self.mp.lobby else { return html! {} };
        let me = self.mp.me.as_str();
        let host = lobby.host_user_id == me;
        let ready = lobby.players.iter().find(|p| p.user_id == me).is_some_and(|p| p.is_ready);
        let count = lobby.players.len();
        let all_ready = lobby.players.iter().all(|p| p.is_ready || p.user_id == lobby.host_user_id);
        let can = host && count >= 1 && (count == 1 || all_ready);
        let copy_code = t.s("copy-code", "Copy code");
        let copy_link = t.s("copy-invite-link", "Copy invite link");
        let title = t
            .count(
                "neural-operatives",
                "NEURAL OPERATIVES ({{count}}/{{max}})",
                "NEURAL OPERATIVES ({{count}}/{{max}})",
                count as i64,
            )
            .replace("{{max}}", &PLAYERS.to_string());
        screen(html! {
            div class="ss-lobby-content" {
                (logo("ssm-mp-logo"))
                div class="ssm-panel ssm-panel--cyan ssm-card" {
                    h1 class="ss-mp-title" { (t.s("neural-lobby", "NEURAL LOBBY")) }
                    div class="ss-lobby-code-section" {
                        span class="ss-lobby-code-label" { (t.s("lobby-code", "LOBBY CODE")) }
                        div class="ss-lobby-code-row" {
                            span class="ss-lobby-code" { (lobby.code) }
                            button type="button" class="ss-lobby-copy-btn" data-do=(act(&Msg::CopyCode)) title=(copy_code) aria-label=(copy_code) {
                                (art::icon(if self.copied_code > 0 { "check" } else { "copy" }, 16, ""))
                            }
                            button type="button" class="ss-lobby-copy-btn" data-do=(act(&Msg::CopyLink)) title=(copy_link) aria-label=(copy_link) {
                                (art::icon(if self.copied_link > 0 { "check" } else { "link" }, 16, ""))
                            }
                        }
                    }
                    div class="ss-lobby-players" {
                        h2 class="ss-lobby-players-title" { (title) }
                        div class="ss-lobby-player-list" {
                            @for player in &lobby.players {
                                div class={ "ss-lobby-player" @if player.user_id == me { " ss-lobby-player-self" } } data-key=(player.user_id) {
                                    div class="ss-lobby-player-info" {
                                        @if player.is_host { (art::icon("crown", 14, "ss-lobby-host-icon")) }
                                        span class="ss-lobby-player-name" { (player.display_name) }
                                        @if player.user_id == me { span class="ss-lobby-you-badge" { (t.s("you-badge", "YOU")) } }
                                    }
                                    div class="ss-lobby-player-status" {
                                        @if player.is_host {
                                            span class="ss-lobby-status-host" { (t.s("host-status", "HOST")) }
                                        } @else if player.is_ready {
                                            span class="ss-lobby-status-ready" { (art::icon("checkCircle", 14, "")) " " (t.s("ready-status", "READY")) }
                                        } @else {
                                            span class="ss-lobby-status-waiting" { (art::icon("circle", 14, "")) " " (t.s("waiting-status", "WAITING")) }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    @if let Some(seconds) = self.countdown_seconds() {
                        div class="ss-lobby-countdown" role="status" {
                            span class="ss-lobby-countdown-num" { (seconds) }
                            span class="ss-lobby-countdown-label" { (t.s("initializing-storm", "INITIALIZING STORM")) }
                        }
                    }
                    @if let Some(error) = &self.mp.error { div class="ss-mp-error" role="alert" { (error) } }
                    div class="ss-lobby-actions" {
                        @if !host {
                            button type="button" class={ "ssm-btn ssm-btn--wide " (if ready { "ssm-btn--ready" } else { "ssm-btn--primary" }) } data-do=(act(&Msg::Ready)) {
                                (if ready { t.s("unready", "UNREADY") } else { t.s("ready-up", "READY UP") })
                            }
                        }
                        @if host {
                            button type="button" class="ssm-btn ssm-btn--primary ssm-btn--wide" data-do=(act(&Msg::StartMatch)) disabled[!can] {
                                @if can {
                                    (t.s("start-match", "START MATCH"))
                                } @else {
                                    (t.with("waiting-for-players", "WAITING FOR PLAYERS{{notReady}}", &[("notReady", &if all_ready { "" } else { " (NOT READY)" })]))
                                }
                            }
                        }
                        button type="button" class="ssm-btn ssm-btn--ghost" data-do=(act(&Msg::LeaveLobby)) { (t.s("leave-lobby", "LEAVE LOBBY")) }
                    }
                }
            }
        })
    }
}
