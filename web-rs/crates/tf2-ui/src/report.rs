//! The dialog that reports what a member shared to the site's moderators (`components/moderation/ReportDialog.tsx`).

use kit::{Answer, Cx, Html, html, use_t};
use serde::{Deserialize, Serialize};

use crate::{Btn, FIELD, Kind, Modal, icon, icons};

const PATH: &str = "/api/moderation/report";
/// Characters, as the server has it.
const MOST: u32 = 1000;

/// `lib/moderation/report-constants.ts`, each with the key and the English of its words.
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

pub struct Report {
    /// What it is about, as the server names it: `tf2-hud`, and the thing's id.
    kind: &'static str,
    id: String,
    reason: Option<usize>,
    details: String,
    sending: bool,
    /// It is sent. True when there was one of this reader's already.
    sent: Option<bool>,
}

#[derive(Serialize, Deserialize)]
pub enum Msg {
    Reason(usize),
    Details(String),
    Send,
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

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Said {
    already_reported: bool,
}

impl Report {
    pub fn new(kind: &'static str, id: &str) -> Self {
        Self { kind, id: id.to_owned(), reason: None, details: String::new(), sending: false, sent: None }
    }

    /// Gives what went wrong, to be said at the top of the page. `wrap` makes the page's message of one of these.
    pub fn update<M: 'static>(&mut self, msg: Msg, cx: &mut Cx<M>, wrap: fn(Msg) -> M) -> Option<&'static str> {
        match msg {
            Msg::Reason(at) => self.reason = Some(at),
            Msg::Details(text) => self.details = text,
            Msg::Send => {
                let Some((reason, ..)) = self.reason.and_then(|at| REASONS.get(at)) else { return None };
                if std::mem::replace(&mut self.sending, true) {
                    return None;
                }
                let details = Some(self.details.trim()).filter(|text| !text.is_empty());
                let body = Body { entity_type: self.kind, entity_id: &self.id, reason, details };
                cx.send("POST", PATH, Some(&body), move |answer| wrap(Msg::Sent(answer)));
            }
            Msg::Sent(answer) => {
                self.sending = false;
                let t = use_t("c-moderation");
                match answer.status {
                    200..=299 => self.sent = Some(answer.found::<Said>().unwrap_or_default().already_reported),
                    401 => return Some(t.s("toast-sign-in", "Please sign in to report content.")),
                    _ => return Some(t.s("toast-error", "Could not submit report. Please try again.")),
                }
            }
        }
        None
    }

    /// `on` makes a press of one of these messages.
    pub fn view(&self, close: &str, on: impl Fn(Msg) -> String) -> Html {
        let t = use_t("c-moderation");
        let title = t.s("dialog-title", "Report content");
        if let Some(already) = self.sent {
            let mine = use_t("my-reports");
            let said = if already {
                mine.s("already-reported", "You already have an open report on this.")
            } else {
                t.s("toast-success", "Thanks — our team will review this.")
            };
            let foot = Btn {
                kind: Kind::Primary,
                text: crate::t().s("close", "Close"),
                press: close.to_owned(),
                ..Btn::default()
            };
            return Modal { title, close, ..Modal::default() }.html(
                html! {
                    p role="status" class="flex items-center gap-2 text-sm text-app-text" { (icon(icons::CHECK, "size-4 shrink-0 text-app-success")) (said) }
                    a href="/settings/security" class="mt-3 inline-flex items-center text-sm text-app-accent-text underline pointer-coarse:min-h-11" { (mine.s("view-reports", "Your reports")) }
                },
                Some(foot.html()),
            );
        }
        let about =
            t.s("dialog-description", "Tell us what's wrong. Reports are anonymous to the person you're reporting.");
        let send =
            if self.sending { t.s("submitting", "Submitting…") } else { t.s("submit-report", "Submit report") };
        let details = t.s("details-placeholder", "Add any details (optional)");
        let foot = html! {
            (Btn { kind: Kind::Ghost, text: t.s("cancel", "Cancel"), press: close.to_owned(), off: self.sending, ..Btn::default() }.html())
            (Btn { kind: Kind::Primary, text: send, press: on(Msg::Send), off: self.reason.is_none() || self.sending, ..Btn::default() }.html())
        };
        Modal { title, about, close, ..Modal::default() }.html(
            html! {
                fieldset class="space-y-1.5" {
                    legend class="sr-only" { (title) }
                    @for (at, (_, key, english)) in REASONS.iter().enumerate() {
                        @let is = self.reason == Some(at);
                        @let look = if is { "border-app-accent bg-app-surface-hover text-app-text" } else { "border-app-border text-app-text-muted hover:bg-app-surface-hover" };
                        label class={ "flex cursor-pointer items-center gap-3 rounded-app-sm border px-3 py-2 text-sm pointer-coarse:min-h-11 " (look) } {
                            input type="radio" name="report-reason" class="accent-app-accent" checked[is] data-change=(on(Msg::Reason(at)));
                            (t.s(key, english))
                        }
                    }
                }
                textarea rows="3" maxlength=(MOST) aria-label=(t.s("field-report-details", "Report details")) placeholder=(details)
                    data-input=(on(Msg::Details("$value".into()))) class={ (FIELD) "mt-3 block w-full resize-none py-2 text-sm pointer-coarse:h-auto" } {}
            },
            Some(foot),
        )
    }
}
