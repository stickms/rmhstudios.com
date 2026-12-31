//! The assistant: one says what should change, and sees what would before anything does (`HudAssistant.tsx`).
//!
//! It answers in two steps: which files the wish touches, and then what to change in them. It never writes a file. What
//! it proposes is tried on the files first, and doing it is one step of the history (`tf2_hud::ai`).

use kit::json::{Raw, read};
use kit::{Cx, Html, act, html};
use serde::{Deserialize, Serialize};
use tf2_hud::ai::{self, Applied, Context, Proposal, limits};
use tf2_hud::project::Overlay;
use tf2_ui::{Btn, FIELD, Kind, Modal, icon, icons, t};

use crate::Msg as All;
use crate::core::Core;
use crate::save::sign_in;

#[derive(Clone, Copy, PartialEq, Debug)]
enum State {
    Pending,
    Done,
    Discarded,
}

struct Offer {
    changes: Vec<Proposal>,
    applied: Vec<Applied>,
    /// Changes that cannot be made, or made no sense to begin with.
    skipped: usize,
    state: State,
    /// The project right after it was done. To undo it is offered only while the project is still this: after another
    /// edit it would take back that one.
    after: Option<Overlay>,
}

struct Message {
    id: u32,
    own: bool,
    text: String,
    offer: Option<Offer>,
}

/// As it is sent.
#[derive(Clone, Serialize)]
struct Said {
    role: &'static str,
    content: String,
}

/// A wish under way.
struct Wish {
    text: String,
    history: Vec<Said>,
    notes: Option<String>,
    /// The files it touches. Empty while it is asked which.
    files: Vec<String>,
    /// Those files as they were sent. None while some are still on their way here.
    shown: Option<Vec<(String, String)>>,
}

#[derive(Default)]
pub struct Assistant {
    messages: Vec<Message>,
    typed: String,
    wish: Option<Wish>,
    /// The number of the last wish: the answer to one that was stopped is not listened to.
    turn: u32,
    last: u32,
    /// What the talk is about (a panel, a problem, the scheme), until it is taken away.
    about: Option<Context>,
    unsigned: bool,
}

#[derive(Serialize, Deserialize)]
pub enum Msg {
    Typed(String),
    Enter,
    Say(String),
    Forget,
    Stop,
    Apply(u32),
    Discard(u32),
    Undo(u32),
    /// The note that an account is needed goes away.
    Unsigned,
    /// The files of the wish with this number are here.
    #[serde(skip)]
    Here(u32),
}

fn on(msg: Msg) -> String {
    act(&All::Assistant(msg))
}

fn unavailable() -> &'static str {
    t().s(
        "hud-ai-unavailable",
        "The assistant is not available right now. You can still change colours in the Scheme panel and positions and sizes in the Inspector.",
    )
}

/// `"r g b"` or `"r g b a"`, as a colour of CSS.
fn color(value: &str) -> Option<String> {
    let parts: Vec<&str> = value.split_whitespace().collect();
    let is_number = |part: &&str| part.len() <= 3 && part.bytes().all(|b| b.is_ascii_digit());
    if !(3..=4).contains(&parts.len()) || !parts.iter().all(is_number) {
        return None;
    }
    let alpha = parts.get(3).and_then(|part| part.parse::<f64>().ok()).unwrap_or(255.0);
    Some(["rgb(", &parts[..3].join(" "), " / ", &kit::js::short(alpha.min(255.0) / 255.0), ")"].concat())
}

impl Assistant {
    pub fn update(&mut self, msg: Msg, core: &mut Core, cx: &mut Cx<All>) {
        match msg {
            Msg::Typed(text) => self.typed = text,
            Msg::Enter => self.send(&self.typed.clone(), core, cx),
            Msg::Say(text) => self.send(&text, core, cx),
            Msg::Forget => self.about = None,
            Msg::Stop => self.wish = None,
            Msg::Apply(id) => self.apply(id, core, cx),
            Msg::Discard(id) => {
                if let Some(offer) = self.offer(id) {
                    offer.state = State::Discarded;
                }
            }
            Msg::Undo(id) => {
                if let Some(offer) = self.offer(id)
                    && offer.after.as_ref().is_some_and(|after| after.is(&core.project.overlay))
                {
                    offer.state = State::Discarded;
                    core.travel(cx, -1);
                }
            }
            Msg::Unsigned => self.unsigned = false,
            Msg::Here(turn) if turn == self.turn => self.here(core, cx),
            Msg::Here(_) => {}
        }
    }

    fn offer(&mut self, id: u32) -> Option<&mut Offer> {
        self.messages.iter_mut().find(|message| message.id == id)?.offer.as_mut()
    }

    fn add(&mut self, own: bool, text: impl Into<String>, offer: Option<Offer>, cx: &mut Cx<All>) {
        self.last += 1;
        self.messages.push(Message { id: self.last, own, text: text.into(), offer });
        cx.command("chat-end", &());
    }

    /// Something elsewhere asks: `core.question` is taken.
    pub fn asked(&mut self, core: &mut Core, cx: &mut Cx<All>) {
        let Some(question) = core.question.take() else { return };
        self.about = question.about;
        if question.prompt.is_empty() {
            return;
        }
        // One wish at a time: another waits in the field.
        if question.send && self.wish.is_none() {
            self.send(&question.prompt, core, cx);
        } else {
            self.typed = question.prompt;
        }
    }

    fn send(&mut self, text: &str, core: &mut Core, cx: &mut Cx<All>) {
        let text = ai::cut(text.trim(), limits::MESSAGE).to_owned();
        if text.is_empty() || self.wish.is_some() {
            return;
        }
        if !core.member {
            self.unsigned = true;
            return;
        }
        self.typed.clear();
        let before = &self.messages[self.messages.len().saturating_sub(limits::HISTORY)..];
        let history = before.iter().map(|message| Said {
            role: if message.own { "user" } else { "assistant" },
            content: ai::cut(&message.text, limits::HISTORY_CHARS).to_owned(),
        });
        let history: Vec<_> = history.collect();
        // A question about a panel or a problem comes with its files, and need not ask which.
        let about = self.about.as_ref();
        let files: Vec<String> =
            about.iter().flat_map(|about| &about.files).filter(|file| core.has(file)).cloned().collect();
        let notes = about.map(|about| about.notes.clone());
        self.add(true, text.clone(), None, cx);
        self.turn += 1;
        if files.is_empty() {
            #[derive(Serialize)]
            struct Ask<'a> {
                stage: &'static str,
                message: &'a str,
                paths: Vec<&'a str>,
                history: &'a [Said],
            }
            let paths = core.paths();
            let paths = ai::offered(paths.iter().map(|path| &**path));
            self.ask(&Ask { stage: "select", message: &text, paths, history: &history }, cx);
        } else {
            core.once(cx, files.iter().map(String::as_str), All::Assistant(Msg::Here(self.turn)));
        }
        self.wish = Some(Wish { text, history, notes, files, shown: None });
    }

    fn ask(&self, body: &impl Serialize, cx: &mut Cx<All>) {
        if let Some(body) = kit::json::write(body) {
            cx.command("ask", &(self.turn, body));
        }
    }

    /// The wish goes on with its files.
    fn here(&mut self, core: &Core, cx: &mut Cx<All>) {
        let Some(wish) = self.wish.as_mut().filter(|wish| wish.shown.is_none() && !wish.files.is_empty()) else {
            return;
        };
        let texts = wish.files.iter().filter_map(|file| Some((file.clone(), core.text(file)?.to_string())));
        let texts: Vec<_> = texts.collect();
        if texts.is_empty() {
            self.wish = None;
            return self.add(false, unavailable(), None, cx);
        }
        #[derive(Serialize)]
        struct Shown<'a> {
            path: &'a str,
            text: String,
        }
        #[derive(Serialize)]
        struct Ask<'a> {
            stage: &'static str,
            message: &'a str,
            files: Vec<Shown<'a>>,
            history: &'a [Said],
            #[serde(skip_serializing_if = "Option::is_none")]
            context: Option<&'a str>,
        }
        let files = texts.iter().map(|(path, text)| Shown { path, text: ai::excerpt(path, text) }).collect();
        let body = kit::json::write(&Ask {
            stage: "edit",
            message: &wish.text,
            files,
            history: &wish.history,
            context: wish.notes.as_deref(),
        });
        wish.shown = Some(texts);
        cx.command("ask", &(self.turn, body.unwrap_or_default()));
    }

    pub fn heard(&mut self, name: &str, data: &str, core: &mut Core, cx: &mut Cx<All>) {
        #[derive(Default, Deserialize)]
        #[serde(default)]
        struct Reply {
            unavailable: bool,
            files: Option<Vec<String>>,
            summary: Option<String>,
            changes: Option<Raw>,
            malformed: usize,
        }
        let Some((turn, status, text)) = read::<(u32, u16, String)>(data).filter(|_| name == "answer") else { return };
        if turn != self.turn {
            return;
        }
        let Some(mut wish) = self.wish.take() else { return };
        let t = t();
        let reply = if (200..300).contains(&status) { read::<Reply>(&text) } else { None };
        match (reply, wish.shown.take()) {
            (Some(Reply { unavailable: true, .. }), _) => self.add(false, unavailable(), None, cx),
            (Some(Reply { files: Some(files), .. }), None) => {
                wish.files = files.into_iter().filter(|file| core.has(file)).collect();
                if wish.files.is_empty() {
                    let sorry = t.s("hud-ai-no-files", "I could not tell which part of the HUD that touches. Try naming it — health, ammo, the crosshair, the scoreboard — or a colour.");
                    return self.add(false, sorry, None, cx);
                }
                core.once(cx, wish.files.iter().map(String::as_str), All::Assistant(Msg::Here(turn)));
                self.wish = Some(wish);
            }
            (Some(Reply { summary: Some(summary), changes: Some(changes), malformed, .. }), Some(shown)) => {
                let (changes, bad) = ai::read_changes(&changes.0);
                // Tried on the files: what the player is told is what would change, and not what was said to.
                let find = |file: &str| shown.iter().find(|(path, _)| path == file).map(|(_, text)| text.as_str());
                let tried = ai::apply(&find, &changes);
                let skipped = tried.rejected.len() + malformed + bad;
                let offer = Offer { changes, applied: tried.applied, skipped, state: State::Pending, after: None };
                let usual = t.s("hud-ai-no-summary", "Here is what I would change.").to_owned();
                self.add(false, if summary.is_empty() { usual } else { summary }, Some(offer), cx);
            }
            _ => {
                self.unsigned |= status == 401;
                let sorry = match status {
                    402 => t.s("ai-limit", "You have used this month's AI allowance."),
                    429 => t.s("ai-rate", "Too many requests. Wait a moment and try again."),
                    _ => t.s("hud-ai-error", "Something went wrong asking the assistant. Nothing was changed."),
                };
                self.add(false, sorry, None, cx);
            }
        }
    }

    fn apply(&mut self, id: u32, core: &mut Core, cx: &mut Cx<All>) {
        let Some(message) = self.messages.iter_mut().find(|message| message.id == id) else { return };
        let label = ["AI: ", ai::cut(&message.text, 60)].concat();
        let Some(offer) = message.offer.as_mut().filter(|offer| offer.state == State::Pending) else { return };
        // On the files as they are now: something may have been edited since.
        let mut texts: Vec<(&str, _)> = Vec::new();
        for change in &offer.changes {
            if !texts.iter().any(|(path, _)| *path == change.file)
                && let Some(text) = core.text(&change.file)
            {
                texts.push((&change.file, text));
            }
        }
        let find = |file: &str| texts.iter().find(|(path, _)| *path == file).map(|(_, text)| &**text);
        let done = ai::apply(&find, &offer.changes);
        offer.applied = done.applied;
        if done.files.is_empty() {
            offer.state = State::Discarded;
            return;
        }
        let before = core.project.overlay.clone();
        let files = done.files.iter().map(|(path, text)| (path.as_str(), text.as_str()));
        core.project.write_all(core.base.index.as_deref(), &label, files, None, cx.clock);
        offer.state = State::Done;
        if !core.project.overlay.is(&before) {
            offer.after = Some(core.project.overlay.clone());
        }
        core.changed(cx);
    }

    /// The same over the page, where there is no room beside the preview.
    pub fn sheet(&self, core: &Core) -> Html {
        let away = act(&All::Away);
        let modal = Modal {
            title: t().s("hud-ai-title", "HUD assistant"),
            about: intro(),
            close: &away,
            sheet: true,
            ..Modal::default()
        };
        html! {
            (modal.html(self.talk(core), Some(self.field())))
            (self.account(core))
        }
    }

    pub fn view(&self, core: &Core) -> Html {
        html! {
            div class="flex h-full min-h-0 flex-col" {
                div class="flex min-h-0 flex-1 flex-col gap-3 overflow-y-auto p-3" {
                    p class="text-xs text-app-text-muted" { (intro()) }
                    (self.talk(core))
                }
                div class="shrink-0 border-t border-app-border p-3" { (self.field()) }
            }
            (self.account(core))
        }
    }

    fn account(&self, core: &Core) -> Html {
        html! {
            @if self.unsigned { (sign_in(t().s("feature-hud-ai", "Use the HUD assistant"), core, &on(Msg::Unsigned))) }
        }
    }

    fn field(&self) -> Html {
        let t = t();
        let hint = t.s("hud-ai-placeholder", "What should change?");
        html! {
            div class="flex w-full flex-col gap-2" {
                @if let Some(about) = &self.about {
                    p class="flex items-center gap-1.5 text-xs text-app-text-muted" {
                        span class="min-w-0 truncate" { (t.with("hud-ai-about", "About: {{what}}", &[("what", &about.label)])) }
                        button type="button" aria-label=(t.s("hud-ai-forget", "Stop talking about this")) data-do=(on(Msg::Forget))
                            class="inline-flex shrink-0 items-center justify-center rounded-app-sm p-0.5 hover:bg-app-surface-hover pointer-coarse:size-11" {
                            (icon(icons::X, "size-3.5"))
                        }
                    }
                }
                div class="flex w-full items-center gap-2" {
                    input value=(self.typed) maxlength=(limits::MESSAGE) placeholder=(hint) aria-label=(hint) enterkeyhint="send"
                        data-input=(r#"{"Assistant":{"Typed":"$value"}}"#) data-enter=(on(Msg::Enter)) class={ (FIELD) "h-8 flex-1" };
                    @if self.wish.is_some() {
                        (Btn { icon: Some(icons::X), text: t.s("hud-ai-stop", "Stop"), press: on(Msg::Stop), ..Btn::default() }.html())
                    } @else {
                        (Btn { kind: Kind::Primary, icon: Some(icons::SEND), text: t.s("ai-send", "Send"), press: on(Msg::Enter), off: self.typed.trim().is_empty(), ..Btn::default() }.html())
                    }
                }
            }
        }
    }

    fn talk(&self, core: &Core) -> Html {
        let t = t();
        html! {
            div class="flex min-h-48 flex-col gap-3" aria-live="polite" {
                @if self.messages.is_empty() { (self.hints()) }
                @for message in &self.messages {
                    div data-key=(message.id) class=(if message.own {
                        "ms-auto max-w-[85%] rounded-app-sm bg-app-accent/15 px-3 py-2 text-sm"
                    } else {
                        "max-w-full rounded-app-sm border border-app-border bg-app-bg px-3 py-2 text-sm"
                    }) {
                        p class="whitespace-pre-wrap break-words" { (message.text) }
                        @if let Some(offer) = &message.offer { (offered(message.id, offer, core)) }
                    }
                }
                @if let Some(wish) = &self.wish {
                    p data-key="step" role="status" class="text-sm text-app-text-dim" {
                        @if wish.files.is_empty() { (t.s("hud-ai-finding", "Finding the right files…")) }
                        @else { (t.s("hud-ai-editing", "Working out the changes…")) }
                    }
                }
                div data-key="end" data-chat-end {}
            }
        }
    }

    fn hints(&self) -> Html {
        let t = t();
        let hints = if self.about.is_some() {
            vec![
                t.s("hud-ai-chip-explain", "Explain what this does"),
                t.s("hud-ai-chip-readable", "Make it easier to read"),
                t.s("hud-ai-chip-match", "Make it match the rest of the HUD"),
            ]
        } else {
            vec![
                t.s("hud-ai-chip-health", "Make the health number bigger"),
                t.s("hud-ai-chip-colour", "Change the main colour to blue"),
                t.s("hud-ai-chip-ammo", "Move the ammo display to the left"),
                t.s("hud-ai-chip-theme", "Give the whole HUD a dark teal and amber look"),
            ]
        };
        html! {
            div data-key="hints" class="flex flex-col items-start gap-3" {
                p class="flex items-center gap-2 text-sm text-app-text-muted" {
                    (icon(icons::SPARKLES, "size-4 shrink-0 text-app-accent"))
                    (t.s("ai-try", "Try one of these, or type your own:"))
                }
                div class="flex flex-wrap gap-2" {
                    @for hint in hints { (Btn { text: hint, press: on(Msg::Say(hint.to_owned())), ..Btn::default() }.html()) }
                }
            }
        }
    }
}

fn intro() -> &'static str {
    t().s("hud-ai-intro", "Describe what you want. You will see exactly what would change before anything is applied.")
}

/// A value before or after a change, with its colour when it is one.
fn value(value: Option<&str>, none: &str) -> Html {
    html! {
        @if let Some(color) = value.and_then(color) {
            span aria-hidden="true" class="inline-block size-3 shrink-0 rounded-sm border border-app-border-bright" style={ "background:" (color) } {}
        }
        span class="break-all" { (value.unwrap_or(none)) }
    }
}

fn offered(id: u32, offer: &Offer, core: &Core) -> Html {
    let t = t();
    let change = |change: &Applied| {
        // Without the file's own block, which says the file's name again.
        let keys = change.path.get(1..).filter(|rest| !rest.is_empty()).unwrap_or(&change.path);
        html! {
            li class="rounded-app-sm border border-app-border px-2 py-1.5" {
                span class="block truncate text-app-text-dim" title=(change.file) { (change.file.rsplit('/').next().unwrap_or_default()) }
                span class="block break-words font-semibold" { (keys.join(" › ")) }
                span class="mt-0.5 flex flex-wrap items-center gap-1.5 text-app-text-muted" {
                    (value(change.before.as_deref(), t.s("hud-ai-unset", "(not set)")))
                    span aria-hidden="true" { "→" }
                    (value(change.after.as_deref(), t.s("hud-ai-removed", "(removed)")))
                }
            }
        }
    };
    html! {
        div class="mt-2 flex flex-col gap-2" {
            @if offer.applied.is_empty() {
                p class="text-xs text-app-text-dim" { (t.s("hud-ai-nothing", "Nothing in the files needs to change.")) }
            } @else {
                p class="text-xs font-semibold text-app-text-muted" {
                    @if offer.state == State::Done { (t.s("hud-ai-what-changed", "What changed")) }
                    @else { (t.s("hud-ai-what-would", "What would change")) }
                }
                ul class="flex flex-col gap-1.5 text-xs" { @for one in &offer.applied { (change(one)) } }
            }
            @if offer.skipped > 0 {
                @let words = "{{count}} suggested change could not be used and was skipped.";
                p class="text-xs text-app-warning" { (t.count("hud-ai-skipped", words, words, offer.skipped as i64)) }
            }
            div class="flex flex-wrap items-center gap-2" {
                @match offer.state {
                    State::Pending if offer.applied.is_empty() => {}
                    State::Pending => {
                        (Btn { kind: Kind::Primary, icon: Some(icons::CHECK), text: t.s("hud-ai-apply", "Apply to my HUD"), press: on(Msg::Apply(id)), ..Btn::default() }.html())
                        (Btn { kind: Kind::Ghost, text: t.s("hud-ai-discard", "Discard"), press: on(Msg::Discard(id)), ..Btn::default() }.html())
                    }
                    State::Done => {
                        span class="flex items-center gap-1 text-xs text-app-success" {
                            (icon(icons::CHECK, "size-4"))
                            (t.s("hud-ai-applied", "Applied. One undo reverts it."))
                        }
                        @let off = !offer.after.as_ref().is_some_and(|after| after.is(&core.project.overlay));
                        (Btn { kind: Kind::Ghost, icon: Some(icons::UNDO_2), text: t.s("ai-undo", "Undo"), press: on(Msg::Undo(id)), off, ..Btn::default() }.html())
                    }
                    State::Discarded => { span class="text-xs text-app-text-dim" { (t.s("hud-ai-discarded", "Not applied.")) } }
                }
            }
        }
    }
}
