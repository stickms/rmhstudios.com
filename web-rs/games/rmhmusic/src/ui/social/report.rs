//! `components/moderation/ReportDialog.tsx`, as the Daily board uses it (no community rules there).

use kit::{Answer, Cx, Html, act, html, use_t};
use serde::{Deserialize, Serialize};

use super::parts::dialog;
use crate::ui::Msg as App;
use crate::ui::shell::{PRIMARY, SECONDARY};

const URL: &str = "/api/moderation/report";
/// `REPORT_DETAILS_MAX`.
const DETAILS_MAX: usize = 1000;

#[derive(Debug, Serialize, Deserialize)]
pub enum Msg {
    Reason(u8),
    Details(String),
    Submit,
    #[serde(skip)]
    Sent(Answer),
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Body<'a> {
    entity_type: &'static str,
    entity_id: &'a str,
    reason: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    details: Option<&'a str>,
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

/// How a report ended: what the board says under itself (the site says it in a toast).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Done {
    Sent,
    Already,
}

impl Done {
    pub fn words(self) -> &'static str {
        match self {
            Done::Sent => use_t("c-moderation").s("toast-success", "Thanks — our team will review this."),
            Done::Already => use_t("my-reports").s("already-reported", "You already have an open report on this."),
        }
    }
}

#[derive(Default)]
pub struct Report {
    pub entity_id: String,
    /// What is reported, when it is not a Daily score.
    kind: Option<&'static str>,
    reason: Option<u8>,
    details: String,
    submitting: bool,
    failed: Option<u16>,
}

impl Report {
    pub fn new(entity_id: String) -> Self {
        Self { entity_id, ..Self::default() }
    }

    /// Another member's public song (`ReportSong.tsx`).
    pub fn song(entity_id: String) -> Self {
        Self { kind: Some("music-song"), ..Self::new(entity_id) }
    }

    /// A shared result (`/rmhmusic/r/$token`).
    pub fn share(entity_id: String) -> Self {
        Self { kind: Some("music-share"), ..Self::new(entity_id) }
    }

    /// What the report came to, once it has.
    pub fn update(&mut self, msg: Msg, cx: &mut Cx<App>, wrap: fn(Msg) -> App) -> Option<Done> {
        match msg {
            Msg::Reason(i) => self.reason = Some(i),
            Msg::Details(text) => self.details = text.chars().take(DETAILS_MAX).collect(),
            Msg::Submit => {
                let reason = self.reason.and_then(|i| REASONS.get(usize::from(i)))?;
                if self.submitting {
                    return None;
                }
                self.submitting = true;
                self.failed = None;
                let details = self.details.trim();
                let body = Body {
                    entity_type: self.kind.unwrap_or("music-score"),
                    entity_id: &self.entity_id,
                    reason: reason.0,
                    details: (!details.is_empty()).then_some(details),
                };
                cx.send("POST", URL, Some(&body), move |answer| wrap(Msg::Sent(answer)));
            }
            Msg::Sent(answer) => {
                if !self.submitting {
                    return None;
                }
                self.submitting = false;
                if answer.ok() {
                    #[derive(Deserialize)]
                    #[serde(rename_all = "camelCase")]
                    struct Said {
                        #[serde(default)]
                        already_reported: Option<bool>,
                    }
                    let already = answer.found::<Said>().and_then(|s| s.already_reported) == Some(true);
                    return Some(if already { Done::Already } else { Done::Sent });
                }
                self.failed = Some(answer.status);
            }
        }
        None
    }

    pub fn view(&self, wrap: fn(Msg) -> App, close: &App) -> Html {
        let t = use_t("c-moderation");
        let failed = self.failed.map(|status| {
            if status == 401 {
                t.s("toast-sign-in", "Please sign in to report content.")
            } else {
                t.s("toast-error", "Could not submit report. Please try again.")
            }
        });
        let body = html! {
            div class="flex flex-col gap-2 pr-11 text-left" {
                h2 id="rmm-report-title" class="rmm-display text-2xl leading-8 text-app-text" {
                    (t.s("dialog-title", "Report content"))
                }
                p id="rmm-report-about" class="text-sm text-app-text-muted" {
                    (t.s("dialog-description", "Tell us what's wrong. Reports are anonymous to the person you're reporting."))
                }
            }
            fieldset class="space-y-1.5" {
                @for (i, (_, key, english)) in REASONS.iter().enumerate() {
                    @let on = self.reason == Some(i as u8);
                    label class={ "flex min-h-11 cursor-pointer items-center gap-3 rounded-app-sm border px-3 py-2 text-sm transition-colors " (if on { "border-app-accent bg-app-surface-hover text-app-text" } else { "border-app-border text-app-text-muted hover:bg-app-surface-hover" }) } {
                        input type="radio" name="report-reason" checked[on]
                            data-change=(act(&wrap(Msg::Reason(i as u8)))) class="size-4 accent-app-accent";
                        (t.s(key, english))
                    }
                }
            }
            textarea aria-label=(t.s("field-report-details", "Report details")) maxlength=(DETAILS_MAX) rows="3"
                placeholder=(t.s("details-placeholder", "Add any details (optional)"))
                data-input=(act(&wrap(Msg::Details("$value".into()))))
                class="w-full resize-none rounded-app-sm border border-app-border bg-app-surface px-3 py-2 text-sm text-app-text" {
                (self.details)
            }
            @if let Some(words) = failed {
                p role="alert" class="text-sm text-app-danger" { (words) }
            }
            div class="flex flex-col-reverse gap-3 sm:flex-row sm:items-center sm:justify-end sm:gap-4" {
                button type="button" disabled[self.submitting] data-do=(act(close)) class=(SECONDARY) {
                    (t.s("cancel", "Cancel"))
                }
                button type="button" disabled[self.reason.is_none() || self.submitting] data-do=(act(&wrap(Msg::Submit)))
                    class=(PRIMARY) {
                    @if self.submitting { (t.s("submitting", "Submitting…")) } @else { (t.s("submit-report", "Submit report")) }
                }
            }
        };
        dialog("rmm-report-title", Some("rmm-report-about"), "report-dialog", close, body)
    }
}
