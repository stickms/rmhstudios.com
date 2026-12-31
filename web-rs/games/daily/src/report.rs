//! "Something wrong with this puzzle?" and its dialog (`PuzzleReportEntry.tsx`, `ReportPuzzleDialog.tsx`).
//!
//! A page keeps a [`Report`], draws [`Report::entry`] under the share row and [`Report::dialog`] anywhere, sends
//! [`Msg`] back to [`Report::update`], and sends [`Msg::Close`] on Escape while [`Report::is_open`].

use kit::{Cx, Html, html, use_t};
use serde::{Deserialize, Serialize};

use crate::persist::{Obj, text_of};

const PATH: &str = "/api/daily-puzzles/report";
const NOTE_MAX: usize = 300;

/// The modes a model writes, whose puzzles can be reported (`REPORTABLE_MODES`).
pub fn reportable(mode: &str) -> bool {
    matches!(mode, "alibi" | "spectrum" | "outcast" | "chainlink" | "impostor")
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub enum Msg {
    Open,
    Close,
    Kind(String),
    Note(String),
    Send,
    Sent(u16, String),
    /// The line that says it went is taken down again.
    Quiet,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Body<'a> {
    game_mode: &'a str,
    date_key: &'a str,
    kind: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    note: Option<&'a str>,
}

/// What the team concluded about a day that was already looked at.
#[derive(Debug)]
struct Review {
    fault: bool,
    note: Option<String>,
}

#[derive(Debug, Default)]
pub struct Report {
    mode: String,
    date: String,
    open: bool,
    kind: Option<String>,
    note: String,
    sending: bool,
    review: Option<Review>,
    /// What the React page says in a toast: whether it went, and the words.
    said: Option<(bool, String)>,
}

impl Report {
    pub fn is_open(&self) -> bool {
        self.open
    }

    /// Which puzzle the dialog is about.
    pub fn about(&mut self, mode: &str, date: &str) {
        if self.mode != mode || self.date != date {
            *self = Self { mode: mode.to_owned(), date: date.to_owned(), ..Self::default() };
        }
    }

    pub fn update<M: 'static>(&mut self, msg: Msg, cx: &mut Cx<M>, wrap: fn(Msg) -> M) {
        match msg {
            Msg::Open => {
                self.open = true;
                self.kind = None;
                self.note.clear();
                self.review = None;
                self.said = None;
            }
            Msg::Close => {
                self.open = false;
                self.review = None;
            }
            Msg::Kind(kind) => self.kind = Some(kind),
            Msg::Note(note) => self.note = note.chars().take(NOTE_MAX).collect(),
            Msg::Send => {
                let Some(kind) = self.kind.clone() else { return };
                if self.sending {
                    return;
                }
                self.sending = true;
                let note = self.note.trim();
                let body = Body {
                    game_mode: &self.mode,
                    date_key: &self.date,
                    kind: &kind,
                    note: (!note.is_empty()).then_some(note),
                };
                cx.send("PUT", PATH, Some(&body), move |a| wrap(Msg::Sent(a.status, a.text)));
            }
            Msg::Sent(status, text) => {
                self.sending = false;
                let body = Obj::read(&text).unwrap_or_default();
                let t = use_t("puzzle-reports");
                if (200..300).contains(&status) {
                    match body.get("review").and_then(|r| Obj::read(&r.0)) {
                        Some(review) => {
                            self.review = Some(Review {
                                fault: text_of(&review, "outcome").as_deref() == Some("fault"),
                                note: text_of(&review, "note"),
                            });
                        }
                        None => {
                            self.open = false;
                            self.said = Some((true, t.s("sent", "Thanks. The report was sent.").to_owned()));
                            cx.later(4000.0, wrap(Msg::Quiet));
                        }
                    }
                } else {
                    let own = match text_of(&body, "code").as_deref() {
                        Some("PUZZLE_REPORT_NOT_PLAYED") => Some(
                            use_t("errors")
                                .s("puzzleReportNotPlayed", "Finish this puzzle before reporting it")
                                .to_owned(),
                        ),
                        _ => text_of(&body, "error"),
                    };
                    let failed =
                        own.unwrap_or_else(|| t.s("send-failed", "The report did not send. Try again.").to_owned());
                    self.said = Some((false, failed));
                    cx.later(6000.0, wrap(Msg::Quiet));
                }
            }
            Msg::Quiet => self.said = None,
        }
    }

    /// The button under the share row, for a member with a result.
    pub fn entry(&self, wrap: &dyn Fn(Msg) -> String) -> Html {
        let t = use_t("puzzle-reports");
        html! {
            button type="button" data-slot="button" data-variant="ghost" data-size="sm" data-do=(wrap(Msg::Open))
                class={ (crate::shell::BUTTON) " " (crate::shell::SMALL) " hover:bg-site-bg-subtle text-site-text-muted" } {
                (t.s("entry", "Something wrong with this puzzle?"))
            }
        }
    }

    /// The dialog, and the line a toast would be.
    pub fn dialog(&self, wrap: &dyn Fn(Msg) -> String) -> Html {
        html! {
            @if let Some((good, line)) = &self.said {
                div role=(if *good { "status" } else { "alert" }) data-key="report-said"
                    class="surface-overlay fixed inset-x-4 bottom-4 z-50 mx-auto max-w-md rounded-site border border-site-border bg-site-surface px-4 py-3 text-center text-sm text-site-text" {
                    (line)
                }
            }
            @if self.open { (self.open_dialog(wrap)) }
        }
    }

    fn open_dialog(&self, wrap: &dyn Fn(Msg) -> String) -> Html {
        let t = use_t("puzzle-reports");
        let close = wrap(Msg::Close);
        let body = if let Some(review) = &self.review {
            let t = use_t("fix-notices");
            html! {
                div class="flex flex-col gap-2 pe-11 text-start" {
                    h2 class="t-heading" id="report-title" { (t.s("dialog-reviewed-title", "We have looked at this puzzle")) }
                    p class="text-sm text-site-text-muted" {
                        @if review.fault {
                            (t.s("outcome-fault", "You were right: the puzzle had a fault. Thank you."))
                        } @else {
                            (t.s("outcome-stands", "We checked the puzzle and its answer stands."))
                        }
                    }
                }
                @if let Some(note) = &review.note {
                    p dir="auto" class="t-body whitespace-pre-wrap break-words text-site-text" { (note) }
                }
                p class="t-meta text-site-text-muted" {
                    (t.s("dialog-reviewed-saved", "Your report was saved with the others for this day."))
                }
                div class="flex flex-col-reverse gap-3 sm:flex-row sm:items-center sm:justify-end sm:gap-4" {
                    button type="button" data-slot="button" data-variant="primary" data-do=(close)
                        class={ (crate::shell::BUTTON) " " (crate::shell::PRIMARY) " " (crate::shell::MEDIUM) } {
                        (t.s("dialog-reviewed-close", "Close"))
                    }
                }
            }
        } else {
            let kinds = [
                ("two-answers", "kind-two-answers", "Two answers fit"),
                ("wrong-answer", "kind-wrong-answer", "The answer is wrong"),
                ("unclear", "kind-unclear", "The clue is unclear or contradicts itself"),
                ("other", "kind-other", "Something else"),
            ];
            let cannot = self.kind.is_none() || self.sending;
            html! {
                div class="flex flex-col gap-2 pe-11 text-start" {
                    h2 class="t-heading" id="report-title" { (t.s("dialog-title", "Something wrong with this puzzle?")) }
                    p class="text-sm text-site-text-muted" {
                        (t.s("dialog-description", "Say what is wrong and someone will look at it. Sending again replaces your report."))
                    }
                }
                fieldset class="space-y-1.5" {
                    legend class="sr-only" { (t.s("kind-legend", "What is wrong")) }
                    @for (value, key, english) in kinds {
                        @let on = self.kind.as_deref() == Some(value);
                        label class={ "flex min-h-11 cursor-pointer items-center gap-3 rounded-site-sm border px-3 py-2 t-body "
                            (if on { "border-site-text text-site-text" } else { "border-site-border text-site-text-muted hover:bg-site-surface-hover" }) } {
                            input type="radio" name="puzzle-report-kind" value=(value) checked[on]
                                data-change=(wrap(Msg::Kind(value.to_owned()))) class="accent-(--site-accent)";
                            (t.s(key, english))
                        }
                    }
                }
                textarea data-slot="textarea" dir="auto" rows="3" maxlength="300"
                    aria-label=(t.s("note-label", "Note (optional)"))
                    placeholder=(t.s("note-placeholder", "Add a note (optional)"))
                    data-input=(wrap(Msg::Note("$value".to_owned())))
                    class="flex min-h-0 w-full resize-none rounded-site border border-site-border bg-site-surface px-3 py-2 text-base leading-relaxed text-site-text placeholder:text-site-text-muted sm:text-sm" {
                    (self.note)
                }
                div class="flex flex-col-reverse gap-3 sm:flex-row sm:items-center sm:justify-end sm:gap-4" {
                    button type="button" data-slot="button" data-variant="ghost" data-do=(close) disabled[self.sending]
                        class={ (crate::shell::BUTTON) " " (crate::shell::GHOST) " " (crate::shell::MEDIUM) } {
                        (t.s("cancel", "Cancel"))
                    }
                    button type="button" data-slot="button" data-variant="primary" data-do=(wrap(Msg::Send)) disabled[cannot]
                        class={ (crate::shell::BUTTON) " " (crate::shell::PRIMARY) " " (crate::shell::MEDIUM) } {
                        @if self.sending { (t.s("sending", "Sending…")) } @else { (t.s("send", "Send report")) }
                    }
                }
            }
        };
        html! {
            div data-key="report-dialog" {
                div class="glass-scrim fixed inset-0 z-50" data-do=(wrap(Msg::Close)) {}
                div role="dialog" aria-modal="true" aria-labelledby="report-title"
                    class="surface-overlay fixed left-1/2 top-1/2 z-50 grid max-h-[calc(100dvh-2rem)] w-[calc(100dvw-2rem)] max-w-md -translate-x-1/2 -translate-y-1/2 gap-5 overflow-y-auto rounded-site p-5 text-site-text sm:w-full sm:gap-6 sm:p-6" {
                    (body)
                    button type="button" data-do=(wrap(Msg::Close)) aria-label=(use_t("c-ui").s("close", "Close"))
                        class="absolute end-2 top-2 flex size-11 items-center justify-center rounded-site text-site-text-muted hover:text-site-text" {
                        (crate::icons::Icon::X.draw("size-4"))
                    }
                }
            }
        }
    }
}
