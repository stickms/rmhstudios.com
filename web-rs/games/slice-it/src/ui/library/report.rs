//! Reporting a song or someone's comment (`ReportSongButtons.tsx`, `ReportDialog.tsx`).

use kit::cx::Answer;
use kit::{Cx, Html, T, html, use_t};
use serde::{Deserialize, Serialize};

use super::data::{Report, Reported};
use super::parts::{self as p, btn, on};
use super::{Over, State as Library};
use crate::ui::Msg as Root;

#[derive(Serialize, Deserialize)]
pub enum Msg {
    /// A comment's when true, else a song's, and its id.
    Open(bool, String),
    Reason(String),
    Details(String),
    Send,
    #[serde(skip)]
    Sent(Answer),
}

pub struct State {
    comment: bool,
    id: String,
    reason: &'static str,
    details: String,
    sending: bool,
}

const REASONS: [(&str, &str, &str); 9] = [
    ("SPAM", "reason-spam", "Spam or scam"),
    ("HARASSMENT", "reason-harassment", "Harassment or bullying"),
    ("HATE", "reason-hate", "Hate speech"),
    ("VIOLENCE", "reason-violence", "Violence or threats"),
    ("SEXUAL", "reason-sexual", "Sexual or explicit content"),
    ("SELF_HARM", "reason-self-harm", "Self-harm"),
    ("MISINFORMATION", "reason-misinformation", "Misinformation"),
    ("ILLEGAL", "reason-illegal", "Illegal content"),
    ("OTHER", "reason-other", "Something else"),
];

fn send(msg: Msg) -> String {
    on(super::Msg::Report(msg))
}

pub fn update(library: &mut Library, msg: Msg, cx: &mut Cx<Root>) {
    let t: T = use_t("c-moderation");
    match msg {
        Msg::Open(comment, id) => {
            library.over = Over::Report(State { comment, id, reason: "", details: String::new(), sending: false });
        }
        Msg::Reason(value) => {
            if let Over::Report(state) = &mut library.over {
                state.reason = REASONS.iter().find(|(had, ..)| *had == value).map_or("", |(had, ..)| had);
            }
        }
        Msg::Details(value) => {
            if let Over::Report(state) = &mut library.over {
                state.details = value;
            }
        }
        Msg::Send => {
            let Over::Report(state) = &mut library.over else { return };
            if state.reason.is_empty() || state.sending {
                return;
            }
            state.sending = true;
            let details = state.details.trim();
            let body = Report {
                entity_type: if state.comment { "song-comment" } else { "song" },
                entity_id: &state.id,
                reason: state.reason,
                details: (!details.is_empty()).then_some(details),
            };
            cx.send("POST", "/api/moderation/report", Some(&body), |answer| {
                Root::Library(super::Msg::Report(Msg::Sent(answer)))
            });
        }
        Msg::Sent(answer) => {
            if let Over::Report(state) = &mut library.over {
                state.sending = false;
            }
            if answer.ok() {
                let again = kit::json::read::<Reported>(&answer.text).is_some_and(|body| body.already_reported);
                library.over = Over::Nothing;
                library.say(
                    cx,
                    if again {
                        use_t("my-reports").s("already-reported", "You already have an open report on this.")
                    } else {
                        t.s("toast-success", "Thanks — our team will review this.")
                    },
                );
            } else if answer.status == 401 {
                library.say(cx, t.s("toast-sign-in", "Please sign in to report content."));
            } else {
                library.say(cx, t.s("toast-error", "Could not submit report. Please try again."));
            }
        }
    }
}

pub fn dialog(state: &State) -> Html {
    let t = use_t("c-moderation");
    let body = html! {
        p class="text-sm text-site-text-muted" {
            (t.s("dialog-description", "Tell us what's wrong. Reports are anonymous to the person you're reporting."))
        }
        fieldset class="space-y-1.5" {
            @for (value, key, english) in REASONS {
                @let chosen = state.reason == value;
                label class={ "flex min-h-11 cursor-pointer items-center gap-3 rounded-site-sm border px-3 py-2 text-sm transition-colors "
                    (if chosen { "border-site-accent bg-site-bg-subtle text-site-text" }
                     else { "border-site-border text-site-text-muted hover:bg-site-surface-hover" }) } {
                    input type="radio" name="report-reason" value=(value) checked[chosen]
                        data-change=(send(Msg::Reason(value.into())));
                    (t.of(key, english))
                }
            }
        }
        textarea data-slot="textarea" aria-label=(t.s("field-report-details", "Report details")) maxlength="1000" rows="3"
            placeholder=(t.s("details-placeholder", "Add any details (optional)"))
            class="flex w-full min-h-0 resize-none px-3 py-2 rounded-site border border-site-border bg-site-surface text-base sm:text-sm text-site-text"
            data-input=(send(Msg::Details(p::VALUE.into()))) {}
        div class="flex flex-col-reverse gap-3 sm:flex-row sm:items-center sm:justify-end sm:gap-4" {
            button type="button" data-slot="button" data-variant="ghost" data-size="default"
                class=(btn("rounded-site border-transparent text-site-text hover:bg-site-bg-subtle h-9 px-4 pointer-coarse:h-11"))
                data-do=(on(super::Msg::Close)) disabled[state.sending] { (t.s("cancel", "Cancel")) }
            button type="button" data-slot="button" data-variant="default" data-size="default"
                class=(btn("rounded-site border-site-border bg-site-surface text-site-text hover:bg-site-bg-subtle h-9 px-4 pointer-coarse:h-11"))
                data-do=(send(Msg::Send)) disabled[state.reason.is_empty() || state.sending] {
                @if state.sending { (t.s("submitting", "Submitting…")) } @else { (t.s("submit-report", "Submit report")) }
            }
        }
    };
    let title = t.s("dialog-title", "Report content");
    p::dialog("report", "max-w-md", title, super::Msg::Close, use_t("common").s("close", "Close"), body)
}
