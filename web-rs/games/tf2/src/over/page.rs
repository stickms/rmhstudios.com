//! The page's side of [`Over`](super::Over): what the shell heard goes in, what comes out goes to the game.

use super::{Msg, Out, press};
use crate::menu::{BUTTON, OFF};
use crate::{Msg as Page, Tf2, t};
use kit::{Cx, Html, Key, html};
use source_play::{Action, HudCommand};

impl Tf2 {
    /// Sends what was asked for, and says who has the keys and the mouse now.
    pub(crate) fn carry_over(&mut self, out: Out, cx: &mut Cx<Page>) {
        for command in &out.commands {
            if let HudCommand::Class(class) = command
                && class != "random"
            {
                self.choice.class.clone_from(class);
                self.choice.keep(cx);
            }
        }
        if out.focus {
            cx.focus("#tf2g-chat-field");
        }
        let paused = self.shell.is_paused();
        let touches = self.shell.touches();
        let Some(flags) = self.shell.hud().map(|state| self.over.flags(state)) else { return };
        self.shell.takes_menu = self.over.holds_menu();
        let had = std::mem::replace(&mut self.over.had_cursor, flags.cursor);
        let Some(client) = self.shell.client() else { return };
        for command in out.commands {
            client.command(command);
        }
        // The pause menu has the keys by itself.
        if !paused {
            {
                let mut input = client.input();
                if out.put_away {
                    input.push(Action::LastInv, true);
                }
                (input.menu_open, input.pda_open) = (flags.menu_open, flags.pda_open);
                (input.suspended, input.cursor) = (flags.typing, flags.cursor);
            }
            if !touches && had != flags.cursor {
                client.lock_pointer(!flags.cursor);
            }
        }
    }

    /// After the shell's own frame: what was asked for since the last one.
    pub(crate) fn over_frame(&mut self, cx: &mut Cx<Page>) {
        let asked = self.shell.asked();
        if !self.shell.running() {
            return;
        }
        self.over.touch = self.shell.touches();
        let paused = self.shell.is_paused();
        let mut out = Out::default();
        if let Some(state) = self.shell.hud() {
            self.over.follow(state);
            for action in asked.into_iter().filter(|_| !paused) {
                let one = self.over.impulse(action, state);
                out.commands.extend(one.commands);
                out.put_away |= one.put_away;
                out.focus |= one.focus;
            }
        }
        self.carry_over(out, cx);
    }

    pub(crate) fn on_over(&mut self, msg: Msg, cx: &mut Cx<Page>) {
        let Some(state) = self.shell.hud() else { return };
        let out = self.over.update(msg, state);
        self.carry_over(out, cx);
    }

    pub(crate) fn over_key(&self, key: &Key) -> Option<Page> {
        if !self.shell.running() || self.shell.is_paused() || key.dialog {
            return None;
        }
        let reload = self.shell.settings.keybinds.keys(Action::Reload);
        self.over.key(key, self.shell.hud()?, reload).map(Page::Over)
    }

    pub(crate) fn class_button(&self) -> Html {
        html! {
            button type="button" class={ "pointer-events-auto " (BUTTON) " " (OFF) " text-white" } data-do=(press(Msg::Open { class: true })) {
                (t().s("rs_change_class", "Change class"))
            }
        }
    }
}
