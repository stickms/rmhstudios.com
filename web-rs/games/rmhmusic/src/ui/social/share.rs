//! `social/ShareDialog.tsx`: the Share button and its dialog. Nothing is public until Copy link is pressed.
//!
//! A screen keeps a [`Share`], puts [`Share::view`] where the button goes, and passes it the messages of
//! `wrap(Msg)`.

use kit::{Answer, Cx, Html, act, html};
use serde::{Deserialize, Serialize};

use super::intl;
use super::parts::{TEXT_BUTTON, dialog};
use super::text::share_text;
use crate::engine::sprint::social::{DailyShareBody, Payload, Share as Made, SongMode, SongShareBody};
use crate::ui::Msg as App;
use crate::ui::shell::{PRIMARY, SECONDARY, t};

const URL: &str = "/api/rmhmusic/share";

/// What to share: a Daily date, or a song and mode. The server builds the rest.
#[derive(Clone, Debug)]
pub enum Target {
    Daily { date: String },
    Song { song_id: String, mode: SongMode },
}

#[derive(Debug, Serialize, Deserialize)]
pub enum Msg {
    Open,
    Close,
    Name(bool),
    Copy,
    #[serde(skip)]
    Made(Answer),
    /// Asks how the clipboard answered.
    Look,
    Sheet,
}

#[derive(Clone, Debug, PartialEq)]
enum Phase {
    Idle,
    Making,
    /// The link is made; the clipboard has not answered yet.
    Copying(Made),
    Copied(Made),
    /// The clipboard said no: the link is shown to copy.
    Manual(Made),
    Failed(u16),
}

pub struct Share {
    target: Target,
    /// The lines to preview, from the result on screen.
    preview: Payload,
    open: bool,
    show_name: bool,
    phase: Phase,
}

impl Share {
    pub fn new(target: Target, preview: Payload) -> Self {
        Self { target, preview, open: false, show_name: false, phase: Phase::Idle }
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn update(&mut self, msg: Msg, cx: &mut Cx<App>, wrap: fn(Msg) -> App) {
        match msg {
            Msg::Open => self.open = true,
            Msg::Close => {
                self.open = false;
                self.phase = Phase::Idle;
            }
            Msg::Name(on) => {
                if matches!(self.phase, Phase::Idle | Phase::Failed(_)) {
                    self.show_name = on;
                }
            }
            Msg::Copy => {
                if self.phase == Phase::Making {
                    return;
                }
                self.phase = Phase::Making;
                let show_name = self.show_name;
                let then = move |answer| wrap(Msg::Made(answer));
                match &self.target {
                    Target::Daily { date } => {
                        cx.send("POST", URL, Some(&DailyShareBody { kind: "daily", date, show_name }), then)
                    }
                    Target::Song { song_id, mode } => cx.send(
                        "POST",
                        URL,
                        Some(&SongShareBody { kind: "song", song_id, mode: *mode, show_name }),
                        then,
                    ),
                }
            }
            Msg::Made(answer) => {
                if self.phase != Phase::Making {
                    return;
                }
                let status = answer.status;
                match answer.found::<Made>() {
                    Some(made) => {
                        intl::copy(&[intl::origin(), made.path.clone()].concat());
                        self.phase = Phase::Copying(made);
                        cx.later(50.0, wrap(Msg::Look));
                    }
                    None => self.phase = Phase::Failed(status),
                }
            }
            Msg::Look => {
                let Phase::Copying(made) = &self.phase else { return };
                match intl::copied() {
                    Some(true) => self.phase = Phase::Copied(made.clone()),
                    Some(false) => {
                        self.phase = Phase::Manual(made.clone());
                        cx.focus("#rmm-share-url");
                    }
                    None => cx.later(100.0, wrap(Msg::Look)),
                }
            }
            Msg::Sheet => {
                if let Phase::Copied(made) | Phase::Manual(made) = &self.phase {
                    let lines = share_text(&made.payload);
                    intl::share(
                        &[lines.title.as_str(), ": ", &lines.lead].concat(),
                        &[intl::origin(), made.path.clone()].concat(),
                    );
                }
            }
        }
    }

    pub fn view(&self, label: Option<&str>, wrap: fn(Msg) -> App) -> Html {
        let t = t();
        html! {
            button type="button" data-do=(act(&wrap(Msg::Open))) data-key="share" class=(SECONDARY) {
                (label.unwrap_or_else(|| t.s("share-button", "Share")))
            }
            @if self.open {
                (self.dialog(wrap))
            }
        }
    }

    fn dialog(&self, wrap: fn(Msg) -> App) -> Html {
        let t = t();
        let made = match &self.phase {
            Phase::Copying(m) | Phase::Copied(m) | Phase::Manual(m) => Some(m),
            _ => None,
        };
        // Once made, the dialog shows what the link shows: the server's stored copy.
        let lines = share_text(made.map_or(&self.preview, |m| &m.payload));
        let locked = !matches!(self.phase, Phase::Idle | Phase::Failed(_));
        let status = match &self.phase {
            Phase::Copied(_) => t.s("share-copied-status", "Link copied."),
            Phase::Failed(409) => t.s(
                "share-failed-cap",
                "You have 50 shared links. Stop sharing one under Friends and sharing to share another.",
            ),
            Phase::Failed(400) => t.s("share-failed-nothing", "There is no saved result to share yet."),
            Phase::Failed(_) => t.s("share-failed", "Couldn't make the link. Try again."),
            _ => "",
        };
        let body = html! {
            div class="flex flex-col gap-2 pr-11 text-left" {
                h2 id="rmm-share-title" class="rmm-display text-2xl leading-8 text-app-text" {
                    (t.s("share-title", "Share this result"))
                }
            }
            div class="rmm-sheet divide-y divide-app-border" {
                div class="space-y-1 p-4" {
                    p class="text-sm leading-5 text-app-text-muted" { (lines.lead) }
                    p class="text-xl leading-7 font-semibold text-app-text" { (lines.title) }
                    @if !lines.subtitle.is_empty() {
                        p class="text-sm leading-5 text-app-text" { (lines.subtitle) }
                    }
                    p class="text-sm leading-5 text-app-text-muted" { (lines.stars) }
                }
                p class="px-4 py-3 text-sm leading-5 text-app-text" {
                    @if self.show_name {
                        (t.s("share-shows-name", "Shows your name and picture."))
                    } @else {
                        (t.s("share-shows-learner", "Shows \"A learner\" instead of your name."))
                    }
                }
            }
            label class="flex min-h-11 items-center gap-3 text-sm leading-5 text-app-text" {
                input type="checkbox" checked[self.show_name] disabled[locked]
                    data-change=(act(&wrap(Msg::Name(!self.show_name)))) class="h-5 w-5 accent-app-accent";
                (t.s("share-show-name", "Show my name and picture"))
            }
            p id="rmm-share-who" class="text-sm leading-5 text-app-text-muted" {
                (t.s("share-who", "Anyone with the link can see this. It stops working after 90 days, or when you stop sharing it under Friends and sharing. Previews already posted elsewhere may stay."))
            }
            @if let Phase::Manual(m) = &self.phase {
                div class="space-y-1" data-key="manual" {
                    label for="rmm-share-url" class="text-sm leading-5 font-medium text-app-text" {
                        (t.s("share-copy-this", "Copy this link"))
                    }
                    input id="rmm-share-url" readonly value=({ [intl::origin(), m.path.clone()].concat() })
                        class="h-11 w-full rounded-app-sm border border-app-border bg-app-surface px-3 font-mono text-sm text-app-text select-all";
                }
            }
            p role="status" aria-live="polite" class="min-h-5 text-sm leading-5 text-app-text" data-key="status" {
                (status)
            }
            div class="flex flex-wrap items-center gap-x-5 gap-y-2" data-key="actions" {
                button type="button" disabled[matches!(self.phase, Phase::Making | Phase::Copying(_))]
                    data-do=(act(&wrap(Msg::Copy))) class=(PRIMARY) {
                    @if matches!(self.phase, Phase::Copied(_)) {
                        (t.s("share-copied", "Link copied"))
                    } @else {
                        (t.s("share-copy", "Copy link"))
                    }
                }
                @if matches!(self.phase, Phase::Copied(_) | Phase::Manual(_)) && intl::can_share() {
                    button type="button" data-do=(act(&wrap(Msg::Sheet))) class=(TEXT_BUTTON) {
                        (t.s("share-sheet", "More ways to share"))
                    }
                }
            }
        };
        dialog("rmm-share-title", Some("rmm-share-who"), "share-dialog", &wrap(Msg::Close), body)
    }
}
