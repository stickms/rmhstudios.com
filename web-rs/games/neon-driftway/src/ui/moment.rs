//! A new personal best (`ResultMoment.tsx`, `ShareMomentSheet.tsx`, `useCelebration`): the card with its confetti, and
//! the sheet that makes a share link for it once the player asks.

use kit::js::short;
use kit::{Answer, Cx, Html, act, html, number, use_t};
use serde::{Deserialize, Serialize};

use super::view::svg;
use super::{Driftway, Msg as Game, device};
use crate::engine::constants::ICONS;

const MOMENTS: &str = "/api/moments";
/// `canvas-confetti`'s `particleCount`.
const PIECES: u32 = 120;
/// Its 200 ticks of a sixtieth of a second.
const CONFETTI_MS: f64 = 3300.0;

#[derive(Serialize, Deserialize)]
pub enum Msg {
    Dismiss,
    ConfettiOver(u32),
    Share,
    Made { status: u16, text: String },
    Close,
    Copy,
    Copied(bool),
    CopyOver,
    Feed,
    Native,
}

/// What is shared, and the link once the server made it.
#[derive(Default)]
pub struct Sheet {
    value: String,
    subtitle: String,
    /// The moment's id and its landing page.
    made: Option<(String, String)>,
    copied: bool,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Made {
    id: String,
    url: String,
}

fn headline(kind: &str) -> &'static str {
    let t = use_t("c-game");
    if kind == "first-score" {
        t.s("moment-first", "First score on the board")
    } else {
        t.s("moment-pb", "New personal best")
    }
}

/// The score, and what else is said of it.
fn words(game: &Driftway) -> Option<(&'static str, String, String)> {
    let moment = game.moment.as_ref()?;
    let t = use_t("c-game");
    let mut detail = Vec::new();
    if let Some(previous) = moment.previous.number {
        detail.push(t.with("moment-previous", "Previous best {{value}}", &[("value", &number(previous))]).into_owned());
    }
    if let Some(rank) = moment.rank.number {
        detail.push(t.with("moment-rank", "Rank #{{rank}}", &[("rank", &number(rank))]).into_owned());
    }
    Some((headline(&moment.kind), number(moment.score.number?).to_string(), detail.join(" · ")))
}

impl Driftway {
    /// The confetti, once for a moment.
    pub(super) fn celebrate(&mut self, cx: &mut Cx<Game>) {
        self.bursts += 1;
        self.confetti = true;
        cx.later(CONFETTI_MS, Game::Moment(Msg::ConfettiOver(self.bursts)));
    }

    pub(super) fn moment_msg(&mut self, msg: Msg, cx: &mut Cx<Game>) {
        let site = use_t("site");
        match msg {
            Msg::Dismiss => (self.moment, self.confetti) = (None, false),
            Msg::ConfettiOver(burst) => {
                if burst == self.bursts {
                    self.confetti = false;
                }
            }
            Msg::Share => {
                if self.sheet.is_some() {
                    return;
                }
                let Some((headline, value, detail)) = words(self) else { return };
                let subtitle = if detail.is_empty() { headline.to_owned() } else { format!("{headline} · {detail}") };
                #[derive(Serialize)]
                struct Payload<'a> {
                    title: &'a str,
                    value: &'a str,
                    subtitle: &'a str,
                }
                #[derive(Serialize)]
                struct Body<'a> {
                    kind: &'a str,
                    payload: Payload<'a>,
                }
                let payload = Payload { title: "Neon Driftway", value: &value, subtitle: &subtitle };
                cx.send("POST", MOMENTS, Some(&Body { kind: "arcade", payload }), |a| {
                    Game::Moment(Msg::Made { status: a.status, text: a.text })
                });
                self.sheet = Some(Sheet { value, subtitle, ..Sheet::default() });
            }
            Msg::Made { status, text } => {
                if self.sheet.is_none() {
                    return;
                }
                let made = (Answer { status, text }).found::<Made>().filter(|m| !m.id.is_empty() && !m.url.is_empty());
                match made {
                    Some(made) => {
                        if let Some(sheet) = &mut self.sheet {
                            sheet.made = Some((made.id, made.url));
                        }
                    }
                    None => {
                        self.sheet = None;
                        let said = if status == 401 {
                            site.s("share-moment-sign-in", "Please sign in to share.")
                        } else {
                            site.s("share-moment-error", "Could not create share link")
                        };
                        self.notify(said, cx);
                    }
                }
            }
            Msg::Close => self.sheet = None,
            Msg::Copy => {
                if let Some((_, url)) = self.sheet.as_ref().and_then(|s| s.made.as_ref()) {
                    cx.copy_then(url, |done| Game::Moment(Msg::Copied(done)));
                }
            }
            Msg::Copied(done) => {
                if !done {
                    self.notify(site.s("share-moment-copy-failed", "Could not copy link"), cx);
                } else if let Some(sheet) = &mut self.sheet {
                    sheet.copied = true;
                    cx.later(2000.0, Game::Moment(Msg::CopyOver));
                    self.notify(site.s("share-moment-copied", "Link copied"), cx);
                }
            }
            Msg::CopyOver => {
                if let Some(sheet) = &mut self.sheet {
                    sheet.copied = false;
                }
            }
            Msg::Feed => {
                let Some(sheet) = self.sheet.take() else { return };
                let Some((_, url)) = sheet.made else { return };
                cx.go(&format!("/share?title=&text={}&url={}", super::encode(&sheet.value), super::encode(&url)));
            }
            Msg::Native => {
                if let Some(sheet) = &self.sheet
                    && let Some((_, url)) = &sheet.made
                {
                    device::share_link("Neon Driftway", &sheet.value, url);
                }
            }
        }
    }
}

/// A burst from a quarter of the way down, in CSS alone: each piece has its own way up and down (`game.css`).
fn confetti() -> Html {
    const COLOURS: [&str; 3] = ["var(--site-accent,#9b7ad8)", "var(--site-success,#7bc88a)", "#fff"];
    html! {
        div data-key="confetti" aria-hidden="true" class="ndw-confetti" {
            @for i in 0..PIECES {
                @let part = |n: u32| f64::from(i.wrapping_mul(n).wrapping_add(n / 7) % 1009) / 1009.0;
                @let angle = (90.0 + (part(613) - 0.5) * 80.0).to_radians();
                @let reach = 420.0 * (0.5 + part(389) * 0.5);
                i style={
                    "--x:" (short((angle.cos() * reach).round())) "px;--y:" (short((-angle.sin() * reach).round()))
                    "px;--r:" (short((part(271) * 1440.0 - 720.0).round())) "deg;background:" (COLOURS[i as usize % 3])
                } {}
            }
        }
    }
}

pub fn card(game: &Driftway) -> Html {
    let Some((headline, score, detail)) = words(game) else { return html! {} };
    let t = use_t("c-game");
    let press = |msg: Msg| act(&Game::Moment(msg));
    html! {
        @if game.confetti { (confetti()) }
        div data-key="moment" role="status" aria-live="polite" class="ndw-moment surface-overlay pointer-events-auto fixed left-1/2 top-[calc(var(--safe-top,0px)+1rem)] z-50 flex w-[min(92vw,22rem)] -translate-x-1/2 items-center gap-3 rounded-site p-4" {
            span class="flex h-10 w-10 shrink-0 items-center justify-center rounded-full bg-site-accent text-site-accent-fg" { (svg(&ICONS.trophy, "h-5 w-5")) }
            span class="min-w-0 flex-1" {
                span class="block text-xs font-medium uppercase tracking-wide text-site-text-muted" { (headline) }
                span class="block text-lg font-semibold tabular-nums text-site-text" { (score) }
                @if !detail.is_empty() { span class="block truncate text-xs text-site-text-muted" { (detail) } }
            }
            button type="button" data-do=(press(Msg::Share)) class="flex min-h-11 shrink-0 items-center gap-1.5 rounded-full bg-site-accent px-3 text-sm font-medium text-site-accent-fg hover:opacity-90" {
                (svg(&ICONS.share, "h-4 w-4")) (t.s("moment-share", "Share"))
            }
            button type="button" data-do=(press(Msg::Dismiss)) class="inline-flex min-h-11 min-w-11 shrink-0 items-center justify-center rounded-full text-site-text hover:bg-site-surface-hover" aria-label=(t.s("moment-dismiss", "Dismiss")) { (svg(&ICONS.x, "h-4 w-4")) }
        }
    }
}

const ACTION: &str = "flex min-h-11 w-full items-center gap-3 rounded-site border border-site-border bg-site-surface px-4 py-3 text-start text-sm font-medium text-site-text hover:bg-site-surface-hover";

pub fn sheet(game: &Driftway) -> Html {
    let Some(sheet) = &game.sheet else { return html! {} };
    let t = use_t("site");
    let press = |msg: Msg| act(&Game::Moment(msg));
    let mark = |icon: &str| svg(icon, "h-4 w-4 shrink-0 text-site-text-muted");
    html! {
        div data-key="sheet" class="absolute inset-0 z-[60] flex items-center justify-center bg-black/70 p-4" {
            div role="dialog" aria-modal="true" aria-labelledby="share-title" class="surface-overlay max-h-[90dvh] w-full max-w-sm space-y-3 overflow-y-auto rounded-site p-5" {
                div class="flex items-start justify-between gap-3" {
                    h2 id="share-title" class="flex items-center gap-2 text-lg font-semibold text-site-text" {
                        (svg(&ICONS.share, "h-5 w-5 text-site-accent")) (t.s("share-moment-title", "Share this moment"))
                    }
                    button type="button" data-do=(press(Msg::Close)) class="inline-flex min-h-11 min-w-11 items-center justify-center rounded-full text-site-text hover:bg-site-surface-hover" aria-label=(use_t("c-neon-driftway").s("back", "Back")) { (svg(&ICONS.x, "h-4 w-4")) }
                }
                p class="text-sm text-site-text-muted" { (sheet.value) }
                @match &sheet.made {
                    None => {
                        p role="status" class="py-8 text-center text-sm text-site-text-muted" { (t.s("share-moment-preparing", "Preparing your card…")) }
                    }
                    Some((id, _)) => {
                        div class="flex flex-col gap-2" {
                            div class="mb-1 overflow-hidden rounded-site border border-site-border bg-site-bg-subtle" {
                                img src={ "/api/og/moment/" (id) } alt=(sheet.value) title=(sheet.subtitle) width="1200" height="630" class="h-auto w-full";
                            }
                            button type="button" data-do=(press(Msg::Copy)) class=(ACTION) {
                                @if sheet.copied {
                                    (svg(&ICONS.check, "h-4 w-4 shrink-0 text-site-success")) (t.s("share-moment-copied", "Link copied"))
                                } @else {
                                    (mark(&ICONS.copy)) (t.s("share-moment-copy", "Copy link"))
                                }
                            }
                            button type="button" data-do=(press(Msg::Feed)) class=(ACTION) { (mark(&ICONS.send)) (t.s("share-moment-to-feed", "Share to feed")) }
                            @if game.device.shares {
                                button type="button" data-do=(press(Msg::Native)) class=(ACTION) { (mark(&ICONS.link)) (t.s("share-moment-native", "Share via…")) }
                            }
                            a href={ "/api/og/moment/" (id) "?variant=story" } download={ "rmh-moment-" (id) ".png" } class=(ACTION) {
                                (mark(&ICONS.download)) (t.s("share-moment-download", "Download for stories"))
                            }
                        }
                    }
                }
            }
        }
    }
}
