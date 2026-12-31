//! The chat and the voice menus (`tf2/Comms.tsx`). What is said is text, never markup.

use super::{Menu, Msg, Over, press};
use crate::t;
use kit::{Html, html};
use source_sim::net::lobby::CHAT_MAX_LENGTH;
use tf2_client::hud::State;
use tf2_client::hud::state::ChatLine;
use tf2_ui::icons;

/// Seconds a line stays while nobody types.
const CHAT_TIME: f64 = 12.0;

/// The parts of a line, and whether each is in the team's colour (`chatRuns`).
fn runs(line: &ChatLine) -> Vec<(String, bool)> {
    let (name, text) = (line.name.clone(), &line.text);
    if line.system {
        return vec![(text.clone(), false)];
    }
    if line.voice.is_some() {
        return vec![(format!("(Voice) {name}"), true), (format!(": {text}"), false)];
    }
    let spectator = line.team < 2;
    let before = match (line.team_only, spectator, line.dead) {
        (true, true, _) => "(Spectator) ",
        (true, false, true) => "*DEAD*(TEAM) ",
        (true, false, false) => "(TEAM) ",
        (false, true, _) => "*SPEC* ",
        (false, false, true) => "*DEAD* ",
        (false, false, false) => "",
    };
    vec![(before.to_owned(), false), (name, true), (format!(" :  {text}"), false)]
}

fn voice_words(menu: u8) -> (&'static str, [&'static str; 8]) {
    let t = t();
    match menu {
        0 => (
            t.s("voice_menu_1", "Voice Menu 1"),
            [
                t.s("voice_medic", "MEDIC!"),
                t.s("voice_thanks", "Thanks!"),
                t.s("voice_go", "Go! Go! Go!"),
                t.s("voice_move_up", "Move Up!"),
                t.s("voice_go_left", "Go Left"),
                t.s("voice_go_right", "Go Right"),
                t.s("voice_yes", "Yes"),
                t.s("voice_no", "No"),
            ],
        ),
        1 => (
            t.s("voice_menu_2", "Voice Menu 2"),
            [
                t.s("voice_incoming", "Incoming"),
                t.s("voice_spy", "Spy!"),
                t.s("voice_sentry_ahead", "Sentry Ahead!"),
                t.s("voice_teleporter_here", "Teleporter Here"),
                t.s("voice_dispenser_here", "Dispenser Here"),
                t.s("voice_sentry_here", "Sentry Here"),
                t.s("voice_activate_uber", "Activate Charge!"),
                t.s("voice_uber_ready", "MEDIC: ÜberCharge Ready"),
            ],
        ),
        _ => (
            t.s("voice_menu_3", "Voice Menu 3"),
            [
                t.s("voice_help", "Help!"),
                t.s("voice_battle_cry", "Battle Cry"),
                t.s("voice_cheers", "Cheers"),
                t.s("voice_jeers", "Jeers"),
                t.s("voice_positive", "Positive"),
                t.s("voice_negative", "Negative"),
                t.s("voice_nice_shot", "Nice Shot"),
                t.s("voice_good_job", "Good Job"),
            ],
        ),
    }
}

impl Over {
    pub(super) fn chat(&self, state: &State) -> Html {
        let t = t();
        let typing = match self.menu {
            Menu::Chat { team } => Some(team),
            _ => None,
        };
        let recent = |line: &&ChatLine| typing.is_some() || state.now - line.at <= CHAT_TIME;
        let mut lines: Vec<_> =
            state.chat.iter().rev().filter(recent).take(if typing.is_some() { 30 } else { 6 }).collect();
        lines.reverse();
        html! {
            div class="tf2g-panel" data-key="chat" style="left:calc(var(--u) * 10);top:calc(var(--u) * 250);width:calc(var(--u) * 320);height:calc(var(--u) * 120)" {
                div class="tf2g-chat" data-open=(typing.is_some()) {
                    div class="tf2g-chat-lines" role="log" aria-live="polite" aria-label=(t.s("chat_aria", "Chat")) {
                        @for line in lines {
                            div class={ "tf2g-chat-line tf2g-team-" (line.team) (if line.system { " tf2g-chat-system" } else { "" }) } data-key=(line.id) {
                                @for (text, name) in runs(line) {
                                    @if name { b { (text) } } @else { span { (text) } }
                                }
                            }
                        }
                    }
                    @if let Some(team) = typing {
                        form class="tf2g-chat-input pointer-events-auto" data-submit=(press(Msg::Send)) {
                            label for="tf2g-chat-field" {
                                @if team { (t.s("chat_say_team", "Say (TEAM) :")) } @else { (t.s("chat_say", "Say :")) }
                            }
                            input id="tf2g-chat-field" type="text" value=(self.draft) maxlength=(CHAT_MAX_LENGTH) autocomplete="off"
                                enterkeyhint="send" data-input=(press(Msg::Type("$value".to_owned())));
                            @if self.touch {
                                button type="button" class="tf2g-chat-close" aria-label=(t.s("chat_close", "Close chat")) data-do=(press(Msg::Close)) {
                                    (tf2_ui::icon(icons::X, ""))
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    pub(super) fn voice_menu(menu: u8) -> Html {
        let (title, items) = voice_words(menu);
        html! {
            div class="tf2g-panel tf2g-interactive" data-key="voice" style="left:calc(var(--u) * 10);top:calc(50% - var(--u) * 130);width:calc(var(--u) * 190);height:calc(var(--u) * 200)" {
                div class="tf2g-menu-list" role="menu" aria-label=(title) {
                    div class="tf2g-menu-box" {
                        div class="tf2g-menu-title" { (title) }
                        @for (at, label) in items.iter().enumerate() {
                            button type="button" role="menuitem" class="tf2g-menu-item" data-do=(press(Msg::Pick(at + 1))) {
                                kbd { (at + 1) "." }
                                span { (label) }
                            }
                        }
                        button type="button" role="menuitem" class="tf2g-menu-item" data-do=(press(Msg::Close)) {
                            kbd { "0." }
                            span { (t().s("menu_cancel", "Cancel")) }
                        }
                    }
                }
            }
        }
    }
}
