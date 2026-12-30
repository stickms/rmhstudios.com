//! What the lessons share: `LessonParts.tsx`, `QuestionSession.tsx`'s sheet, `Notehead.tsx` and the mode toggle.

use kit::{Html, act, html};

use super::{App, Msg};
use crate::engine::learn::practice_mode::PracticeMode;
use crate::ui::shell::{Icon, PRIMARY, icon, t, tabs};

pub fn msg(m: Msg) -> String {
    act(&App::Lessons(m))
}

/// A notehead as a star: filled for one earned.
fn notehead(filled: bool) -> Html {
    html! {
        svg viewBox="0 0 28 20" aria-hidden="true" class="h-5 w-7 text-app-accent" {
            ellipse cx="14" cy="10" rx="9.5" ry="6.5" transform="rotate(-20 14 10)"
                fill=(if filled { "currentColor" } else { "none" }) stroke="currentColor" stroke-width="1.6" {}
        }
    }
}

fn back_to_path() -> Html {
    html! {
        a href="/rmhmusic" class="inline-flex min-h-11 items-center justify-center px-2 text-sm font-medium text-app-accent" {
            (t().s("lesson-back-to-path", "Back to your lessons"))
        }
    }
}

/// How a finished lesson stands.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Ended {
    Saving,
    Saved,
    Failed,
    SignedOut,
}

/// The end of a lesson. `stars` are drawn as three noteheads; None draws none.
pub fn result(kind: Ended, stars: Option<u8>, return_to: &str, class: &str) -> Html {
    let t = t();
    if matches!(kind, Ended::Saved | Ended::Saving) {
        let outer = format!(
            "rmm-sheet flex h-full flex-col items-center-safe justify-center-safe gap-2 overflow-y-auto p-4 text-center {class}"
        );
        return html! {
            div class=(outer) data-key="done" {
                @if let Some(stars) = stars {
                    p class="flex justify-center gap-1" role="img"
                        aria-label=(t.count("lesson-stars", "{{count}} star", "{{count}} stars", i64::from(stars))) {
                        @for i in 0..3 { (notehead(i < stars)) }
                    }
                }
                p role="status" class="min-h-5 self-stretch text-sm text-app-text-dim" {
                    @if kind == Ended::Saving { (t.s("lesson-saving", "Saving…")) }
                }
                (back_to_path())
            }
        };
    }
    let outer = format!(
        "rmm-sheet flex h-full flex-col items-center-safe justify-center-safe gap-3 overflow-y-auto p-4 text-center {class}"
    );
    html! {
        div role="alert" class=(outer) data-key="problem" {
            p class="text-sm text-app-danger" {
                @if kind == Ended::SignedOut {
                    (t.s("error-signed-out", "Your session ended. Sign in again to continue."))
                } @else {
                    (t.s("lesson-save-failed", "Couldn't save your progress. Check your connection and try again."))
                }
            }
            @if kind == Ended::SignedOut {
                a href={ "/login?callbackURL=" (return_to) } class=(PRIMARY) { (t.s("sign-in", "Sign in")) }
            } @else {
                button type="button" data-do=(msg(Msg::Retry)) class=(PRIMARY) { (t.s("retry", "Try again")) }
            }
            (back_to_path())
        }
    }
}

/// The question's sheet: the title line, the question, and the sentence line with Next, which is there all along.
pub struct Sheet<'a> {
    pub title: &'a str,
    /// Changes with the question, so that a new one is drawn anew.
    pub title_key: String,
    pub question: Html,
    /// The sentences of the line.
    pub line: &'a [String],
    pub line_key: String,
    /// What the live region says.
    pub said: &'a [String],
    pub feedback: bool,
    /// Learning mode after a miss: the button asks the same question again.
    pub retry: bool,
}

pub fn sheet(s: Sheet) -> Html {
    let t = t();
    let next = if s.feedback { PRIMARY.to_owned() } else { format!("{PRIMARY} hidden") };
    html! {
        section class="rmm-sheet space-y-2 p-5 text-center sm:p-6" data-key="sheet" {
            h2 class="rmm-display min-h-8 text-2xl leading-8 text-app-text" {
                span data-key=(s.title_key) { (s.title) }
            }
            (s.question)
            div class="flex min-h-11 flex-wrap items-center gap-3" {
                div class="flex min-h-10 min-w-0 flex-[1_1_7rem] items-center justify-center" {
                    p class="text-sm leading-5 break-words text-app-text-muted" data-key=(s.line_key) {
                        @if s.line.len() == 1 {
                            (s.line[0])
                        } @else {
                            @for part in s.line { span class="block" { (part) } }
                        }
                    }
                }
                button type="button" data-next="" data-do=(msg(Msg::Next)) inert[!s.feedback] class=(next) {
                    @if s.retry { (t.s("flash-try-again", "Try again")) } @else { (t.s("flash-next", "Next")) }
                }
                p class="sr-only" aria-live="polite" {
                    @for part in s.said.iter().filter(|p| !p.is_empty()) { span class="block" { (part) } }
                }
            }
        }
    }
}

/// `PracticeModeToggle`.
pub fn mode_toggle(mode: PracticeMode) -> Html {
    let t = t();
    let pick = |m: &str| App::Lessons(Msg::Mode(m.to_owned()));
    html! {
        div {
            (tabs(
                t.s("mode-practice", "Practice mode"),
                "rmm-mode",
                mode.word(),
                &[
                    ("learning", t.s("mode-learning", "Learning"), pick("learning")),
                    ("test", t.s("mode-test", "Test"), pick("test")),
                ],
            ))
            p class="mt-2 min-h-10 text-sm leading-5 text-app-text-muted" {
                @if mode == PracticeMode::Learning {
                    (t.s("mode-learning-says", "Wrong answers show what you played, and the question stays until you get it right."))
                } @else {
                    (t.s("mode-test-says", "One answer per question, then on to the next."))
                }
            }
        }
    }
}

/// A placeholder bar.
pub fn bar(class: &str) -> Html {
    let class = format!("app-skeleton {class}");
    html! { div class=(class) {} }
}

/// The skeleton's sheet: the title line and what stands under it.
pub fn skeleton_sheet(under: Html) -> Html {
    html! {
        section class="rmm-sheet space-y-2 p-5 text-center sm:p-6" {
            div class="h-8" { (bar("mx-auto h-8 w-40")) }
            (under)
        }
    }
}

pub fn skeleton_line(class: &str) -> Html {
    let class = format!("flex {class} items-center");
    html! { div class=(class) { (bar("h-5 w-56 max-w-full")) } }
}

/// The classes of an answer button of a finished or asked question.
pub fn choice_tone(asking: bool, correct: bool, given: bool) -> &'static str {
    if asking {
        "border-app-border-bright text-app-text"
    } else if correct {
        "border-app-accent text-app-accent"
    } else if given {
        "rmm-flash__struck border-app-border text-app-text-dim"
    } else {
        "border-app-border text-app-text-dim"
    }
}

/// A check or a cross after an answer button's words, with what it means for a screen reader.
pub fn mark(right: bool, wrong: bool, namespace: &str) -> Html {
    let t = kit::use_t(namespace);
    html! {
        @if right {
            (icon(Icon::Check, "h-4 w-4 shrink-0"))
            span class="sr-only" { (t.s("choice-right", "right answer")) }
        }
        @if wrong {
            (icon(Icon::Close, "h-4 w-4 shrink-0 text-app-danger"))
            span class="sr-only" { (t.s("choice-wrong", "your answer, not right")) }
        }
    }
}
