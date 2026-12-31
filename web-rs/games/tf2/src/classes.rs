//! Another class or side in the middle of a match: `,` and `.` as the game has them, or the button in the corner while
//! the mouse is free.

use crate::menu::{BUTTON, OFF, choice_button, class_name};
use crate::{CLASSES, Msg, Tf2, t};
use kit::{Cx, Html, Key, act, html};
use source_play::HudCommand;

impl Tf2 {
    pub(crate) fn choose(&mut self, open: bool) {
        self.choosing = open;
        if let Some(client) = self.shell.client() {
            {
                let mut input = client.input();
                (input.cursor, input.menu_open) = (open, open);
            }
            client.lock_pointer(!open);
        }
    }

    pub(crate) fn command(&mut self, command: HudCommand) {
        self.choose(false);
        if let Some(client) = self.shell.client() {
            client.command(command);
        }
    }

    pub(crate) fn take_class(&mut self, class: String, cx: &mut Cx<Msg>) {
        self.choice.class.clone_from(&class);
        self.choice.keep(cx);
        self.command(HudCommand::Class(class));
    }

    pub(crate) fn class_key(&self, key: &Key) -> Option<Msg> {
        if !self.shell.running() || key.dialog {
            return None;
        }
        matches!(key.code.as_str(), "Comma" | "Period").then_some(Msg::Choose(!self.choosing))
    }

    pub(crate) fn class_button(&self) -> Html {
        html! {
            button type="button" class={ "pointer-events-auto " (BUTTON) " " (OFF) " text-white" } data-do=(act(&Msg::Choose(true))) {
                (t().s("rs_change_class", "Change class"))
            }
        }
    }

    pub(crate) fn class_menu(&self) -> Html {
        let t = t();
        html! {
            div class="pointer-events-auto absolute inset-0 flex items-center justify-center bg-black/70 p-4 text-white" {
                div class="flex max-h-full max-w-xl flex-col gap-3 overflow-y-auto" role="dialog" aria-label=(t.s("rs_change_class", "Change class")) {
                    h2 class="text-lg font-bold" { (t.s("rs_class", "Class")) }
                    div class="flex flex-wrap gap-2" {
                        @for (word, _) in CLASSES {
                            (choice_button(&Msg::Take(word.to_owned()), self.choice.class == word, class_name(word)))
                        }
                    }
                    h2 class="text-lg font-bold" { (t.s("rs_team", "Team")) }
                    div class="flex flex-wrap gap-2" {
                        @for (word, label) in [("red", t.s("rs_red", "RED")), ("blue", t.s("rs_blue", "BLU")), ("auto", t.s("rs_auto", "Auto")), ("spectate", t.s("rs_spectate", "Spectate"))] {
                            button type="button" class={ (BUTTON) " " (OFF) } data-do=(act(&Msg::Team(word.to_owned()))) { (label) }
                        }
                    }
                    button type="button" class={ (BUTTON) " " (OFF) } data-do=(act(&Msg::Choose(false))) { (t.s("rs_back", "Back")) }
                }
            }
        }
    }
}
