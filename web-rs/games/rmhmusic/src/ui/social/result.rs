//! `/rmhmusic/r/$token`: `SharedResultPage.tsx`, a shared result's public page, signed out or in. The one screen of the
//! app a visitor has: no profile, no input and no sound. Its head is the server's (crates/server/src/share.rs).

use kit::{Answer, Cx, Html, act, html, use_t};
use serde::{Deserialize, Serialize};

use super::parts::{TEXT_BUTTON, avatar};
use super::report::{self, Done, Report};
use super::text::{learner_name, share_text};
use crate::engine::sprint::social::Payload;
use crate::ui::home::landing::notehead;
use crate::ui::shell::{Icon, PRIMARY, icon, mode_toggle, t};
use crate::ui::{Msg as App, Screen, Shared};

#[derive(Debug, Serialize, Deserialize)]
pub enum Msg {
    #[serde(skip)]
    Read(Answer),
    Retry,
    Report,
    Close,
    Reported(report::Msg),
}

fn msg(m: Msg) -> App {
    App::Result(m)
}

fn reported(m: report::Msg) -> App {
    msg(Msg::Reported(m))
}

#[derive(Deserialize)]
struct View {
    state: String,
    id: Option<String>,
    #[serde(default)]
    mine: bool,
    payload: Option<Payload>,
    name: Option<String>,
    image: Option<String>,
    #[serde(default)]
    today: bool,
}

#[derive(Default)]
pub struct SharedResult {
    token: String,
    signed_in: bool,
    /// The last answer that was a view.
    view: Option<View>,
    /// The request failed and nothing has come.
    failed: bool,
    fetching: bool,
    report: Option<Report>,
    done: Option<Done>,
}

impl SharedResult {
    pub fn new(token: &str, signed_in: bool) -> Self {
        Self { token: token.to_owned(), signed_in, ..Self::default() }
    }

    fn ask(&mut self, cx: &mut Cx<App>) {
        self.fetching = true;
        let path = format!("/api/rmhmusic/r/{}", self.token);
        cx.get(&path, |answer| msg(Msg::Read(answer)));
    }

    /// What there is to show: a result, that there is none any more, or nothing yet.
    fn live(&self) -> Option<(&View, &Payload)> {
        let view = self.view.as_ref().filter(|v| v.state == "live")?;
        Some((view, view.payload.as_ref()?))
    }
}

impl Screen for SharedResult {
    fn enter(&mut self, _: &mut Shared, cx: &mut Cx<App>) {
        self.ask(cx);
    }

    fn update(&mut self, m: App, _: &mut Shared, cx: &mut Cx<App>) {
        let App::Result(m) = m else { return };
        match m {
            Msg::Read(answer) => {
                self.fetching = false;
                match answer.found::<View>().filter(|v| v.state == "gone" || v.payload.is_some()) {
                    Some(view) => (self.view, self.failed) = (Some(view), false),
                    None => self.failed = true,
                }
            }
            Msg::Retry => {
                if !self.fetching {
                    self.ask(cx);
                }
            }
            Msg::Report => {
                if let Some(id) = self.live().filter(|(v, _)| !v.mine && self.signed_in).and_then(|(v, _)| v.id.clone())
                {
                    self.done = None;
                    self.report = Some(Report::share(id));
                }
            }
            Msg::Close => self.report = None,
            Msg::Reported(m) => {
                let Some(report) = &mut self.report else { return };
                if let Some(done) = report.update(m, cx, reported) {
                    self.done = Some(done);
                    self.report = None;
                }
            }
        }
    }

    fn key(&self, key: &kit::Key) -> Option<App> {
        (key.key == "Escape" && self.report.is_some()).then(|| msg(Msg::Close))
    }

    fn view(&self, s: &Shared) -> Html {
        let t = t();
        let live = self.live();
        let body = html! {
            @if let Some((view, payload)) = live {
                div data-key="live" class="arrive" { (card(view, payload)) }
            } @else if self.view.is_some() {
                div data-key="gone" class="rmm-sheet space-y-2 p-6" {
                    h1 class="rmm-display text-[2rem] leading-10 text-app-text" {
                        (t.s("share-gone-title", "This result is no longer shared"))
                    }
                    p class="text-base leading-6 text-app-text-muted" {
                        (t.s("share-gone-body", "The link has stopped working. RMH Music teaches reading music and playing it, one short lesson at a time."))
                    }
                }
            } @else if self.failed {
                div data-key="failed" class="rmm-sheet space-y-2 p-6" {
                    p role="alert" class="text-base leading-6 text-app-text" { (t.s("share-load-failed", "Couldn't load this result.")) }
                    button type="button" disabled[self.fetching] data-do=(act(&msg(Msg::Retry))) class=(TEXT_BUTTON) {
                        (t.s("retry", "Try again"))
                    }
                }
            } @else {
                (skeleton())
            }
        };
        html! {
            div class="app-theme rmhmusic-theme" {
                div class="app-page" data-key="page" {
                    div class="rmm-column mx-auto flex w-full max-w-xl flex-1 flex-col pr-[max(1.25rem,var(--safe-right))] pl-[max(1.25rem,var(--safe-left))]" {
                        header class="flex flex-wrap items-center justify-between gap-2 pt-[calc(0.5rem+var(--safe-top))]" {
                            a href="/rmhmusic"
                                class="-ms-3 flex min-h-11 min-w-0 items-center gap-1.5 rounded-app-sm px-3 py-2 text-sm font-medium text-app-text-muted transition-colors hover:text-app-text" {
                                (icon(Icon::ArrowLeft, "h-4 w-4 shrink-0 rtl-flip"))
                                span { (t.s("share-app-name", "RMH Music")) }
                            }
                            div class="ms-auto flex shrink-0 items-center gap-2" { (mode_toggle(s.dark)) }
                        }
                        main class="flex-1 space-y-4 pt-3 pb-8" {
                            (body)
                            div data-key="ways" class="flex flex-wrap items-center gap-x-5 gap-y-2" {
                                a href="/rmhmusic" class=(PRIMARY) { (t.s("share-try", "Try RMH Music")) }
                                @if let Some((view, _)) = live.filter(|_| self.signed_in) {
                                    @if view.today {
                                        a href="/rmhmusic/sprint" class=(TEXT_BUTTON) { (t.s("share-play-today", "Play today's challenge")) }
                                    }
                                    @if view.id.is_some() && !view.mine {
                                        button type="button" data-do=(act(&msg(Msg::Report))) class=(TEXT_BUTTON) {
                                            (t.s("share-report", "Report"))
                                        }
                                    }
                                }
                            }
                            @if let Some(done) = self.done {
                                p role="status" data-key="reported" class="text-sm text-app-text-muted" { (done.words()) }
                            }
                        }
                    }
                }
                @if let Some(report) = &self.report {
                    (report.view(reported, &msg(Msg::Close)))
                }
            }
        }
    }
}

fn card(view: &View, payload: &Payload) -> Html {
    let lines = share_text(payload);
    let name = learner_name(view.name.as_deref());
    let earned = match payload {
        Payload::Daily { stars, .. } | Payload::Song { stars, .. } => *stars,
    };
    html! {
        article class="rmm-sheet divide-y divide-app-border" {
            div class="space-y-2 p-6" {
                p class="text-base leading-6 text-app-text-muted" { (lines.lead) }
                h1 class="rmm-display text-[2.5rem] leading-[3rem] text-app-text" { (lines.title) }
                p class="text-base leading-6 text-app-text" { (lines.subtitle) }
                p class="flex items-center gap-1" role="img" aria-label=(lines.stars) {
                    @for i in 0..3 {
                        (notehead(if i < earned { "filled" } else { "open" }, "h-4 w-6 text-app-accent"))
                    }
                }
            }
            div class="flex items-center gap-3 px-6 py-4" {
                // No picture stands in for "A learner": a placeholder face would read as someone's.
                @if view.name.is_some() { (avatar(view.image.as_deref(), 32)) }
                p class="min-w-0 truncate text-base leading-6 text-app-text" { (name) }
            }
        }
    }
}

/// The card's own rows at their line heights, so nothing moves when it arrives.
fn skeleton() -> Html {
    let row = |outer: &str, inner: &str| html! { div class=(outer) { div class=(inner) {} } };
    html! {
        div data-key="pending" role="status" aria-busy="true" {
            span class="sr-only" { (use_t("c-rmhmusic").s("share-loading", "Loading this result…")) }
            div class="rmm-sheet divide-y divide-app-border" aria-hidden="true" {
                div class="space-y-2 p-6" {
                    (row("flex h-6 items-center", "app-skeleton h-4 w-48"))
                    (row("flex h-12 items-center", "app-skeleton h-9 w-56 max-w-full"))
                    (row("flex h-6 items-center", "app-skeleton h-4 w-40"))
                    (row("flex h-4 items-center", "app-skeleton h-4 w-20"))
                }
                div class="flex items-center gap-3 px-6 py-4" {
                    div class="app-skeleton size-8 shrink-0 rounded-full" {}
                    div class="app-skeleton h-4 w-32" {}
                }
            }
        }
    }
}
