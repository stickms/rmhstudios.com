//! Dunesday Messenger (`MessengerApp.tsx`, `Buddy.tsx`): the assistant, as a Windows Live Messenger conversation. What
//! is said lasts as long as the window; the question goes with the plan as ids and numbers.

use kit::{Html, use_t};
use maud::html;
use serde::{Deserialize, Serialize};

use super::planner::glyphs::{self, glyph};
use super::planner::parts::label;
use crate::engine::value::Object;
use crate::ui::app::{App, At, Ctx};
use crate::ui::sfx::Sfx;
use crate::ui::view::user_tile;

#[derive(Serialize, Deserialize)]
pub enum Msg {
    Draft(String),
    Send,
    /// A suggestion, or a question handed over by another app.
    Ask(String),
    Shield,
    Answered(u16, String),
}

#[derive(Clone, Serialize)]
struct Turn {
    role: &'static str,
    content: String,
}

#[derive(Default)]
pub struct Messenger {
    turns: Vec<Turn>,
    draft: String,
    pending: bool,
    error: Option<String>,
    /// The box is made anew for each question, so that it is empty again.
    sent: u32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Night {
    date: String,
    items: Vec<String>,
}

#[derive(Serialize)]
struct Own {
    id: String,
    title: String,
    minutes: f64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Plan<'a> {
    deadline: &'a str,
    finish_date: Option<&'a str>,
    minutes_per_day: f64,
    mode: &'a str,
    remaining_minutes: f64,
    watched: Vec<&'a str>,
    partial: std::collections::BTreeMap<&'a str, f64>,
    included: Vec<&'a str>,
    upcoming: Vec<Night>,
    custom: Vec<Own>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Question<'a> {
    question: &'a str,
    history: &'a [Turn],
    spoiler_shield: bool,
    today: &'a str,
    plan: Plan<'a>,
}

/// `text.slice(0, most)`, by UTF-16 units, without splitting a character.
fn cut(text: &str, most: usize) -> &str {
    let mut units = 0;
    for (at, c) in text.char_indices() {
        units += c.len_utf16();
        if units > most {
            return &text[..at];
        }
    }
    text
}

/// What is sent with `question`.
fn payload(ctx: &Ctx<Msg>, question: &str, history: &[Turn]) -> Option<String> {
    let t = ctx.desk.words();
    let book = &ctx.desk.book;
    let state = &book.state;
    let titles = state.all_titles();
    let own = |id: &str| id.starts_with("custom-");
    let plan = Plan {
        deadline: &state.settings.deadline,
        finish_date: book.plan.finish_date.as_deref(),
        minutes_per_day: crate::engine::round(book.plan.minutes_per_day),
        mode: &state.settings.mode,
        remaining_minutes: crate::engine::round(book.remaining_minutes),
        watched: state.watched.keys().map(String::as_str).filter(|id| !own(id)).take(120).collect(),
        partial: state
            .episodes_watched
            .iter()
            .filter(|(id, n)| **n > 0.0 && !own(id))
            .map(|(id, n)| (id.as_str(), *n))
            .collect(),
        included: titles
            .iter()
            .filter(|x| x.franchise != "extra" && state.is_included(x))
            .map(|x| x.id.as_str())
            .collect(),
        upcoming: book
            .plan
            .days
            .iter()
            .filter(|d| !d.entries.is_empty())
            .take(14)
            .map(|d| Night {
                date: d.date.clone(),
                items: d.entries.iter().take(12).map(|e| cut(&label(t, &titles, e), 120).to_owned()).collect(),
            })
            .collect(),
        custom: state
            .custom_titles
            .iter()
            .filter(|c| state.included.get(&c.id).copied().unwrap_or(true))
            .map(|c| Own { id: c.id.clone(), title: c.title.clone(), minutes: c.minutes })
            .collect(),
    };
    let spoiler_shield = state.spoiler_shield;
    kit::json::write(&Question { question, history, spoiler_shield, today: &book.today, plan })
}

/// `**bold**` only.
fn rich(text: &str) -> Html {
    let mut parts: Vec<(bool, &str)> = Vec::new();
    let mut rest = text;
    let mut from = 0;
    while let Some(open) = rest[from..].find("**").map(|i| i + from) {
        let inner = &rest[open + 2..];
        let end = inner.find('*');
        match end.filter(|&e| e > 0 && inner[e..].starts_with("**")) {
            Some(end) => {
                parts.push((false, &rest[..open]));
                parts.push((true, &inner[..end]));
                rest = &inner[end + 2..];
                from = 0;
            }
            None => from = open + 1,
        }
    }
    parts.push((false, rest));
    html! {
        @for (bold, part) in parts {
            @if bold { strong { (part) } } @else if !part.is_empty() { (part) }
        }
    }
}

impl App for Messenger {
    type Msg = Msg;

    fn open(ctx: &mut Ctx<Msg>) -> Self {
        let mut app = Self::default();
        ctx.focus(".ds-os-win--active .ds-buddy-compose textarea");
        if let Some(question) = ctx.param("ask") {
            app.ask(&question, ctx);
        }
        app
    }

    fn update(&mut self, msg: Msg, ctx: &mut Ctx<Msg>) {
        match msg {
            Msg::Draft(draft) => self.draft = draft,
            Msg::Send => {
                let draft = self.draft.clone();
                self.ask(&draft, ctx);
            }
            Msg::Ask(question) => self.ask(&question, ctx),
            Msg::Shield => {
                let state = &mut ctx.desk.book.state;
                state.spoiler_shield = !state.spoiler_shield;
            }
            Msg::Answered(status, text) => self.answered(status, &text, ctx),
        }
    }

    fn view(&self, at: &At<Msg>) -> Html {
        let t = at.t;
        let shield = at.desk.book.state.spoiler_shield;
        let name = t.s("buddy-name", "Dunesday Buddy");
        let me = at.desk.name();
        let placeholder = t.s("buddy-placeholder", "Type a message…");
        let send = t.s("buddy-send", "Send");
        let suggestions = [
            t.s("ask-tonight", "What’s on tonight?"),
            t.s("ask-on-track", "Am I on track? What could I cut?"),
            t.s("ask-remember", "What should I remember before Doomsday?"),
            t.s("ask-skippable", "Which shows are safe to skip?"),
            t.s("ask-dune", "Explain the Bene Gesserit, spoiler-free"),
        ];
        html! {
            div class="ds-msn" {
                div class="ds-buddy-head" {
                    span class="ds-buddy-avatar" {
                        (glyph(glyphs::SMILE, 22))
                        span class="ds-presence" aria-hidden="true" {}
                    }
                    div style="min-width:0;flex:1" {
                        div class="ds-buddy-name" { (name) }
                        div class="ds-buddy-mood" {
                            @if shield {
                                (t.s("buddy-mood-shield", "(Online) — spoiler shield up, ask me anything"))
                            } @else {
                                (t.s("buddy-mood-open", "(Online) — spoilers allowed, you asked for it"))
                            }
                        }
                    }
                }
                div class="ds-msn-main" {
                    div class="ds-buddy-log" aria-live="polite" {
                        div class="ds-msg ds-msg--bot" data-key="hello" {
                            span class="ds-msg-who" { (name) }
                            (t.s("buddy-hello", "Hey! I know your plan and I know these movies. Ask about tonight, your pace, or any film — recaps, characters, what matters for December."))
                        }
                        @for (i, turn) in self.turns.iter().enumerate() {
                            @let user = turn.role == "user";
                            div class=(if user { "ds-msg ds-msg--user" } else { "ds-msg ds-msg--bot" }) data-key=(i) {
                                span class="ds-msg-who" { (if user { me.as_str() } else { name }) }
                                @if user { (turn.content) } @else { (rich(&turn.content)) }
                            }
                        }
                        @if self.pending {
                            div class="ds-msg ds-msg--bot" data-key="typing"
                                aria-label=(t.s("buddy-typing", "Buddy is typing…")) {
                                span class="ds-typing" aria-hidden="true" { span {} span {} span {} }
                            }
                        }
                        @if let Some(error) = &self.error {
                            div class="ds-msg ds-msg--error" role="alert" data-key="error" { (error) }
                        }
                        // The keyboard put here for a moment scrolls the log to its end.
                        div class="ds-buddy-end" tabindex="-1" data-key="end" {}
                    }
                    div class="ds-msn-pics" aria-hidden="true" {
                        span class="ds-usertile ds-msn-buddypic" style="width:72px;height:72px" { (glyph(glyphs::SMILE, 40)) }
                        (user_tile(at.desk.image(), 72, ""))
                    }
                }
                @if self.turns.is_empty() {
                    div class="ds-buddy-suggest" data-key="suggest" {
                        @for s in suggestions {
                            button type="button" class="ds-suggest" disabled[self.pending]
                                data-do=(at.act(Msg::Ask(s.to_owned()))) { (s) }
                        }
                    }
                }
                form class="ds-buddy-compose" data-key="compose" data-submit=(at.act(Msg::Send)) {
                    textarea class="ds-input" rows="2" maxlength="500" data-key=(self.sent)
                        placeholder=(placeholder) aria-label=(placeholder)
                        data-input=(at.act(Msg::Draft("$value".into())))
                        data-listen="enter" data-keydown=(at.act(Msg::Send)) { (self.draft) }
                    button type="submit" class="ds-btn" disabled[self.draft.trim().is_empty() || self.pending]
                        aria-label=(send) {
                        (glyph(glyphs::SEND, 16))
                        (send)
                    }
                }
                div class="ds-buddy-foot" data-key="foot" {
                    label class="ds-check" style="font-size:12px;align-items:center" {
                        input type="checkbox" checked[shield] data-change=(at.act(Msg::Shield));
                        (glyph(if shield { glyphs::SHIELD_CHECK } else { glyphs::SHIELD_OFF }, 14))
                        (t.s("spoiler-shield", "Spoiler shield"))
                    }
                    span {
                        span style="display:inline-block;vertical-align:-2px" { (glyph(glyphs::MESSAGE_CIRCLE, 12)) }
                        " " (t.s("buddy-ai-note", "AI can be wrong about details."))
                    }
                }
            }
        }
    }
}

impl Messenger {
    /// One question at a time.
    fn ask(&mut self, question: &str, ctx: &mut Ctx<Msg>) {
        let question = question.trim();
        if question.is_empty() || self.pending {
            return;
        }
        let history = &self.turns[self.turns.len().saturating_sub(6)..];
        let Some(body) = payload(ctx, cut(question, 500), history) else { return };
        self.turns.push(Turn { role: "user", content: question.to_owned() });
        self.draft.clear();
        self.sent += 1;
        (self.pending, self.error) = (true, None);
        let json = vec![("content-type", "application/json".to_owned())];
        ctx.send_once("POST", "/api/dunesday/ask", Some(body), json, |a| Msg::Answered(a.status, a.text));
        ctx.focus(".ds-os-win--active .ds-buddy-end");
        ctx.focus(".ds-os-win--active .ds-buddy-compose textarea");
    }

    fn answered(&mut self, status: u16, text: &str, ctx: &mut Ctx<Msg>) {
        let t = use_t("c-dunesday");
        self.pending = false;
        let said = Object::read(text);
        let failed = || t.s("ask-failed", "That didn’t go through. Try again.").to_owned();
        match status {
            200..300 => match said.get::<String>("answer").filter(|a| !a.is_empty()) {
                Some(answer) => {
                    ctx.sfx(Sfx::Bloop);
                    self.turns.push(Turn { role: "assistant", content: answer });
                }
                None => self.error = Some(failed()),
            },
            0 => self.error = Some(t.s("ask-offline", "Couldn’t reach Buddy. Check your connection.").to_owned()),
            429 => {
                let slow = "Whoa, lots of questions! Give it a minute and try again.";
                self.error = Some(t.s("ask-slow-down", slow).to_owned());
            }
            _ => self.error = Some(said.get::<String>("error").filter(|e| !e.is_empty()).unwrap_or_else(failed)),
        }
        // Only the window in front may move the keyboard.
        if ctx.desk.os.active == Some(ctx.win) {
            ctx.focus(".ds-os-win--active .ds-buddy-end");
            ctx.focus(".ds-os-win--active .ds-buddy-compose textarea");
        }
    }
}
