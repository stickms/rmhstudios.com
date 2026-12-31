//! "Report this room" (`components/moderation/ReportDialog.tsx` as `ReportRoomButton` opens it, for a room).

use kit::{Answer, Cx, Html, act, html, use_t};
use serde::{Deserialize, Serialize};

use super::parts::{Toast, button_class, dialog};

/// `REPORT_REASONS` of `lib/moderation/report-constants.ts`, with their keys and English.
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

/// The page that lists the reader's own reports.
const YOURS: &str = "/settings/security";

#[derive(Default)]
pub struct Form {
    reason: Option<usize>,
    details: String,
    sending: bool,
}

#[derive(Debug, Deserialize, Serialize)]
pub enum Msg {
    Reason(usize),
    Details(String),
    Send,
    #[serde(skip)]
    Sent(Answer),
}

/// What became of it: the toast's kind, its words and whether it points at "Your reports", and whether to close.
pub struct Said {
    pub kind: &'static str,
    pub message: &'static str,
    pub reports: bool,
}

impl Said {
    pub fn toast(&self, id: u32) -> Toast {
        let action = self.reports.then(|| (use_t("my-reports").s("view-reports", "Your reports"), YOURS));
        Toast { id, kind: self.kind, message: self.message.into(), exiting: false, action }
    }
}

impl Form {
    /// `send` wraps a message of this form into the page's.
    pub fn update<M>(
        &mut self,
        msg: Msg,
        cx: &mut Cx<M>,
        room: &str,
        send: impl Fn(Msg) -> M + 'static,
    ) -> Option<Said> {
        #[derive(Serialize)]
        #[serde(rename_all = "camelCase")]
        struct Body<'a> {
            entity_type: &'static str,
            entity_id: &'a str,
            reason: &'static str,
            #[serde(skip_serializing_if = "Option::is_none")]
            details: Option<&'a str>,
        }
        let t = use_t("c-moderation");
        match msg {
            Msg::Reason(at) => self.reason = Some(at),
            Msg::Details(details) => self.details = details.chars().take(1000).collect(),
            Msg::Send => {
                let (value, ..) = self.reason.and_then(|at| REASONS.get(at))?;
                if self.sending {
                    return None;
                }
                self.sending = true;
                let details = Some(crate::engine::party::trim(&self.details)).filter(|d| !d.is_empty());
                let body = Body { entity_type: "tube-room", entity_id: room, reason: value, details };
                cx.send("POST", "/api/moderation/report", Some(&body), move |answer| send(Msg::Sent(answer)));
            }
            Msg::Sent(answer) => {
                #[derive(Deserialize)]
                #[serde(rename_all = "camelCase", default)]
                #[derive(Default)]
                struct Sent {
                    already_reported: bool,
                }
                self.sending = false;
                let status = answer.status;
                return Some(match answer.found::<Sent>() {
                    Some(sent) if sent.already_reported => Said {
                        kind: "info",
                        message: use_t("my-reports").s("already-reported", "You already have an open report on this."),
                        reports: true,
                    },
                    Some(_) => Said {
                        kind: "success",
                        message: t.s("toast-success", "Thanks — our team will review this."),
                        reports: true,
                    },
                    None if status == 401 => Said {
                        kind: "error",
                        message: t.s("toast-sign-in", "Please sign in to report content."),
                        reports: false,
                    },
                    None => Said {
                        kind: "error",
                        message: t.s("toast-error", "Could not submit report. Please try again."),
                        reports: false,
                    },
                });
            }
        }
        None
    }

    /// The dialog; `send` wraps a message of this form, `close` is the page's own message for closing a dialog.
    pub fn view<M: Serialize>(&self, send: impl Fn(Msg) -> M, close: &M) -> Html {
        let t = use_t("c-moderation");
        dialog(
            "sm:max-w-md",
            "report-title",
            html! {
                div class="flex flex-col gap-2 pr-11 text-left" {
                    h2 id="report-title" class="t-heading" { (t.s("dialog-title", "Report content")) }
                    p class="text-sm text-site-text-muted" {
                        (t.s("dialog-description", "Tell us what's wrong. Reports are anonymous to the person you're reporting."))
                    }
                }
                fieldset class="space-y-1.5" {
                    @for (at, (value, key, english)) in REASONS.into_iter().enumerate() {
                        label class={ "flex cursor-pointer items-center gap-3 rounded-site-sm border px-3 py-2 text-sm transition-colors "
                            (if self.reason == Some(at) { "border-site-accent bg-site-bg-subtle text-site-text" }
                                else { "border-site-border text-site-text-muted hover:bg-site-surface-hover" }) } {
                            input type="radio" data-slot="radio" name="report-reason" value=(value) checked[self.reason == Some(at)]
                                data-change=(act(&send(Msg::Reason(at))))
                                class="size-4 shrink-0 cursor-pointer disabled:cursor-not-allowed disabled:opacity-50 pointer-coarse:size-5";
                            (t.s(key, english))
                        }
                    }
                }
                textarea aria-label=(t.s("field-report-details", "Report details")) maxlength="1000" rows="3"
                    placeholder=(t.s("details-placeholder", "Add any details (optional)"))
                    data-input=(act(&send(Msg::Details("$value".into()))))
                    class="flex w-full rounded-site border border-site-border bg-site-surface px-3 py-2 text-base sm:text-sm leading-relaxed text-site-text transition-[border-color] duration-(--m1) ease-[ease] placeholder:text-site-text-muted aria-invalid:border-site-danger disabled:cursor-not-allowed disabled:opacity-50 min-h-0 resize-none" {
                    (self.details)
                }
                div class="flex flex-col-reverse gap-3 sm:flex-row sm:items-center sm:justify-end sm:gap-4" {
                    button type="button" data-slot="button" class=(button_class("ghost", "")) disabled[self.sending] data-do=(act(close)) {
                        (t.s("cancel", "Cancel"))
                    }
                    button type="button" data-slot="button" class=(button_class("default", "")) disabled[self.reason.is_none() || self.sending]
                        data-do=(act(&send(Msg::Send))) {
                        (if self.sending { t.s("submitting", "Submitting…") } else { t.s("submit-report", "Submit report") })
                    }
                }
            },
        )
    }
}
