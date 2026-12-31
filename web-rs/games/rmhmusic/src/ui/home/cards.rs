//! The learner's remembered cards and the gate in front of the pages that read them (`CardsGate.tsx`).

use kit::Html as Markup;
use kit::cx::Answer;
use kit::{Cx, act, html};
use serde::Deserialize;

use crate::engine::content::practice::CardRow;
use crate::engine::learn::schemas::Instrument as Path;
use crate::ui::learner::{Instrument, Load};
use crate::ui::shell::{PRIMARY, t};
use crate::ui::{Msg as App, Shared};

pub const URL: &str = "/api/rmhmusic/learn/cards";

#[derive(Default)]
pub struct Cards {
    pub rows: Vec<CardRow>,
    /// None while loading; Some(Ok) when they are here; Some(Err(signed out)) when they are not.
    state: Option<Result<(), bool>>,
    /// When they arrived: what the pages count from.
    pub at: f64,
}

#[derive(Deserialize)]
struct Rows {
    cards: Vec<CardRow>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Gate {
    Loading,
    Ready,
    SignedOut,
    Failed,
}

pub fn load(cx: &mut Cx<App>) {
    cx.get(URL, |answer| App::Home(super::Msg::Cards(answer)));
}

impl Cards {
    pub fn heard(&mut self, answer: Answer, now: f64) {
        let unauthorized = answer.status == 401;
        let Some(found) = answer.found::<Rows>() else {
            self.state = Some(Err(unauthorized));
            return;
        };
        // A row without an id is none (`isCardRow`).
        self.rows = found.cards;
        self.rows.retain(|r| !r.card_id.is_empty());
        self.state = Some(Ok(()));
        self.at = now;
    }

    pub fn gate(&self, s: &Shared) -> Gate {
        let profile = s.learner.state();
        if profile == (Load::Failed { unauthorized: true }) || self.state == Some(Err(true)) {
            return Gate::SignedOut;
        }
        if matches!(profile, Load::Failed { .. }) || self.state == Some(Err(false)) {
            return Gate::Failed;
        }
        if profile == Load::Ready && self.state == Some(Ok(())) { Gate::Ready } else { Gate::Loading }
    }

    /// Asks again for what failed.
    pub fn reload(&mut self, s: &mut Shared, cx: &mut Cx<App>) {
        if s.learner.state() != Load::Ready {
            s.learner.load(cx, App::Learner);
        }
        self.state = None;
        load(cx);
    }
}

/// The message of a gate that is not ready; nothing while loading or ready.
pub fn notice(gate: Gate, back: &str) -> Markup {
    let t = t();
    html! {
        @if gate == Gate::SignedOut {
            div role="alert" class="rmm-sheet space-y-3 p-5" {
                p class="text-app-text" { (t.s("error-signed-out", "Your session ended. Sign in again to continue.")) }
                a href=(sign_in(back)) class=(PRIMARY) { (t.s("sign-in", "Sign in")) }
            }
        }
        @if gate == Gate::Failed {
            div role="alert" class="rmm-sheet space-y-3 p-5" {
                p class="text-app-text" { (t.s("practice-load-failed", "Couldn't load your practice cards.")) }
                button type="button" data-do=(act(&App::Home(super::Msg::Reload))) class=(PRIMARY) {
                    (t.s("retry", "Try again"))
                }
            }
        }
    }
}

/// The sign-in page, coming back to `back`.
pub fn sign_in(back: &str) -> String {
    let mut out = String::from("/login?callbackURL=");
    for byte in back.bytes() {
        if byte.is_ascii_alphanumeric() || b"-_.".contains(&byte) {
            out.push(char::from(byte));
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

/// The learner's path, as the content tables name it.
pub fn path_of(instrument: Instrument) -> Path {
    match instrument {
        Instrument::Piano => Path::Piano,
        Instrument::Guitar => Path::Guitar,
        Instrument::Voice => Path::Voice,
    }
}
