//! The assistant: a theme, an idea or an enemy in the player's words, and items to put on with one press. When the site's
//! model cannot be asked, the words are looked for in the items' names, and the answer says so.

use kit::{Answer, Cx, Html, act, html};
use serde::Serialize;
use tf2_loadout::api::{ASSISTANT_URL, Answer as Reply};
use tf2_loadout::assistant::{Action, MAX_HISTORY, MAX_HISTORY_TEXT, MAX_MESSAGE, suggest};
use tf2_loadout::catalog::{Index, TfClass};
use tf2_loadout::loadout::LoadoutSlots;
use tf2_ui::{Btn, FIELD, Kind, Modal, icon, icons, t, tile};

use crate::bench::Bench;
use crate::{Msg, Need, Shared};

struct Message {
    id: u32,
    own: bool,
    text: String,
    actions: Vec<Action>,
    /// Which of them were put on.
    done: Vec<bool>,
    /// Whom they are for.
    class: TfClass,
}

#[derive(Default)]
pub struct Chat {
    pub open: bool,
    messages: Vec<Message>,
    typed: String,
    /// The question under way: the class it was asked for, and its words.
    asked: Option<(TfClass, String)>,
}

/// The first `most` UTF-16 units, as script cuts a text.
fn cut(text: &str, most: usize) -> &str {
    let mut left = most;
    let end = text.char_indices().find(|(_, c)| {
        let fits = c.len_utf16() <= left;
        left = left.saturating_sub(c.len_utf16());
        !fits
    });
    end.map_or(text, |(at, _)| &text[..at])
}

impl Chat {
    fn add(&mut self, own: bool, class: TfClass, text: String, actions: Vec<Action>, cx: &mut Cx<Msg>) {
        let id = self.messages.last().map_or(1, |last| last.id + 1);
        self.messages.push(Message { id, own, text, done: vec![false; actions.len()], actions, class });
        cx.command("chat-end", &());
    }

    /// Those of a message to be put on, which are then marked as put on. None are for another class than they were made for.
    pub fn take(&mut self, id: u32, one: Option<usize>, class: TfClass) -> Vec<Action> {
        let Some(message) = self.messages.iter_mut().find(|had| had.id == id && had.class == class) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for (at, (action, done)) in message.actions.iter().zip(&mut message.done).enumerate() {
            if one.is_none_or(|one| one == at) {
                *done = true;
                out.push(action.clone());
            }
        }
        out
    }

    pub fn update(
        &mut self,
        msg: Msg,
        index: &Index,
        class: TfClass,
        slots: &LoadoutSlots,
        shared: &mut Shared,
        cx: &mut Cx<Msg>,
    ) {
        match msg {
            Msg::Assistant(open) => {
                self.open = open;
                if open {
                    cx.command("chat-end", &());
                }
            }
            Msg::Typed(text) => self.typed = text,
            Msg::Send => {
                let text = self.typed.clone();
                self.ask(&text, class, slots, shared, cx);
            }
            Msg::Say(text) => self.ask(&text, class, slots, shared, cx),
            Msg::Answered(answer) => self.came(answer, index, slots, shared, cx),
            _ => {}
        }
    }

    fn ask(&mut self, text: &str, class: TfClass, slots: &LoadoutSlots, shared: &mut Shared, cx: &mut Cx<Msg>) {
        #[derive(Serialize)]
        struct Said<'a> {
            role: &'static str,
            content: &'a str,
        }
        #[derive(Serialize)]
        #[serde(rename_all = "camelCase")]
        struct Ask<'a> {
            tf_class: TfClass,
            slots: &'a LoadoutSlots,
            message: &'a str,
            history: Vec<Said<'a>>,
        }
        let message = cut(text.trim(), MAX_MESSAGE);
        if message.is_empty() || self.asked.is_some() {
            return;
        }
        if !shared.member {
            (self.open, shared.need) = (false, Some(Need::Ask));
            return;
        }
        let before = &self.messages[self.messages.len().saturating_sub(MAX_HISTORY)..];
        let history = before.iter().map(|had| Said {
            role: if had.own { "user" } else { "assistant" },
            content: cut(&had.text, MAX_HISTORY_TEXT),
        });
        let body = Ask { tf_class: class, slots, message, history: history.collect() };
        cx.send("POST", ASSISTANT_URL, Some(&body), Msg::Answered);
        self.asked = Some((class, message.to_owned()));
        self.typed.clear();
        self.add(true, class, message.to_owned(), Vec::new(), cx);
    }

    fn came(&mut self, answer: Answer, index: &Index, slots: &LoadoutSlots, shared: &mut Shared, cx: &mut Cx<Msg>) {
        let Some((class, asked)) = self.asked.take() else { return };
        let t = t();
        let status = answer.status;
        let (text, actions) = match answer.found::<Reply>() {
            Some(reply) if reply.unavailable => {
                let found = suggest(index, class, &asked, slots);
                let text = if found.is_empty() {
                    t.s("ai-none", "The assistant is not available right now and nothing matched your words. Try a colour, a theme or a weapon name.")
                } else {
                    t.s(
                        "ai-fallback",
                        "The assistant is not available right now, so these are items whose names match your words:",
                    )
                };
                (text.to_owned(), found)
            }
            Some(reply) => (reply.reply, reply.actions),
            None => {
                if status == 401 {
                    (self.open, shared.need) = (false, Some(Need::Ask));
                }
                let text = match status {
                    402 => t.s("ai-limit", "You have used this month's AI allowance."),
                    429 => t.s("ai-rate", "Too many requests. Wait a moment and try again."),
                    _ => t.s("ai-error", "Something went wrong asking the assistant. Please try again."),
                };
                (text.to_owned(), Vec::new())
            }
        };
        let actions = actions.into_iter().filter(|action| index.item(action.item).is_some()).collect();
        self.add(false, class, text, actions, cx);
    }

    pub fn view(&self, bench: &Bench, shared: &Shared) -> Html {
        let t = t();
        let close = act(&Msg::Assistant(false));
        let hint = t.s("ai-placeholder", "Ask for a theme, a counter, an idea…");
        let foot = html! {
            div class="flex w-full items-center gap-2" {
                input value=(self.typed) maxlength=(MAX_MESSAGE) placeholder=(hint) aria-label=(hint) enterkeyhint="send"
                    data-input=(r#"{"Typed":"$value"}"#) data-enter=(act(&Msg::Send)) class={ (FIELD) "h-8 flex-1" };
                (Btn {
                    kind: Kind::Primary, icon: Some(icons::SEND), text: t.s("ai-send", "Send"), press: act(&Msg::Send),
                    off: self.asked.is_some() || self.typed.trim().is_empty(), ..Btn::default()
                }.html())
            }
        };
        let hints = [
            t.s("ai-chip-halloween", "A spooky Halloween look"),
            t.s("ai-chip-counter", "A loadout that counters Spies"),
            t.s("ai-chip-cosmetics", "Suggest a cosmetic set"),
        ];
        Modal {
            title: t.s("ai-title", "Loadout assistant"),
            about: t.s("ai-intro", "Describe a theme, ask for ideas, or say what you need to counter. Suggestions can be equipped with one tap."),
            close: &close,
            wide: true,
            sheet: !shared.wide,
            ..Modal::default()
        }
        .html(
            html! {
                div class="flex min-h-48 flex-col gap-3" aria-live="polite" {
                    @if self.messages.is_empty() {
                        div data-key="hints" class="flex flex-col items-start gap-3" {
                            p class="flex items-center gap-2 text-sm text-app-text-muted" {
                                (icon(icons::SPARKLES, "size-4 shrink-0 text-app-accent"))
                                (t.s("ai-try", "Try one of these, or type your own:"))
                            }
                            div class="flex flex-wrap gap-2" {
                                @for hint in hints { (Btn { text: hint, press: act(&Msg::Say(hint.into())), ..Btn::default() }.html()) }
                            }
                        }
                    }
                    @for message in &self.messages { (said(message, bench)) }
                    @if self.asked.is_some() {
                        p data-key="thinking" role="status" class="text-sm text-app-text-dim" { (t.s("ai-thinking", "Thinking…")) }
                    }
                    div data-key="end" data-chat-end {}
                }
            },
            Some(foot),
        )
    }
}

fn said(message: &Message, bench: &Bench) -> Html {
    let look = if message.own {
        "ms-auto max-w-[85%] rounded-app-sm bg-app-accent/15 px-3 py-2 text-sm"
    } else {
        "max-w-full rounded-app-sm border border-app-border bg-app-bg px-3 py-2 text-sm"
    };
    let t = t();
    let index = &bench.index;
    let other = message.class != bench.class;
    html! {
        div data-key=(message.id) class=(look) {
            p class="whitespace-pre-wrap break-words" { (message.text) }
            @if !message.actions.is_empty() {
                div class="mt-2 flex flex-col gap-2" {
                    ul class="grid grid-cols-3 gap-2 sm:grid-cols-4" {
                        @for (at, (action, done)) in message.actions.iter().zip(&message.done).enumerate() {
                            @if let Some(item) = index.item(action.item) {
                                @let paint = action.paint.and_then(|id| index.paint(id));
                                @let effect = action.effect.and_then(|id| index.effect(id));
                                @let slot = action.slot.trim_end_matches(|c: char| c.is_ascii_digit());
                                @let slot = [slot, " ", &action.slot[slot.len()..]].concat();
                                @let parts = [Some(slot.trim()), paint.map(|paint| paint.name.as_str()), effect.map(|effect| effect.name.as_str())];
                                li class="flex min-w-0 flex-col gap-1" {
                                    (tile(item, paint))
                                    span class="truncate text-xs font-semibold" title=(item.name) { (item.name) }
                                    span class="truncate text-[11px] text-app-text-dim" { (parts.into_iter().flatten().collect::<Vec<_>>().join(" · ")) }
                                    (Btn {
                                        text: if *done { t.s("ai-applied", "Equipped") } else { t.s("ai-equip", "Equip") },
                                        press: act(&Msg::Apply(message.id, Some(at))), off: *done || other, ..Btn::default()
                                    }.html())
                                }
                            }
                        }
                    }
                    div class="flex flex-wrap items-center gap-2" {
                        (Btn {
                            kind: Kind::Primary, text: t.s("ai-equip-all", "Equip all"), press: act(&Msg::Apply(message.id, None)),
                            off: other || message.done.iter().all(|done| *done), ..Btn::default()
                        }.html())
                        @if bench.undo.is_some() {
                            (Btn { kind: Kind::Ghost, icon: Some(icons::UNDO_2), text: t.s("ai-undo", "Undo"), press: act(&Msg::Undo), ..Btn::default() }.html())
                        }
                    }
                }
            }
        }
    }
}
