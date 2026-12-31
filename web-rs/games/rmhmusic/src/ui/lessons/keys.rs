//! `KeySignatureLesson.tsx`: name the key from its signature.

use kit::js::short;
use kit::{Html, T, html, use_t};

use super::card::{STAFF_BOX, ruling};
use super::parts::msg;
use super::quiz::{Questions, Shown, Words};
use super::{Ctx, Msg, ViewCtx};
use crate::engine::learn::staff_card_layout::{CARD_GAP, CARD_H, CARD_W, card_y, flat_path, sharp_path};
use crate::engine::machines::key_signature::{self, Answer, Question};
use crate::engine::machines::session::{self, State};
use crate::engine::theory::clef::{Clef, clef_step};
use crate::engine::theory::key_signatures::{
    Accidental, Key, KeyMode, KeySignature, key_id, key_signature, key_tonic_glyphs, signature_positions,
};

pub struct Keys {
    pub mode: KeyMode,
}

fn w() -> T {
    use_t("music-scales")
}

/// The signature in words: "Key signature: 3 flats, treble clef".
fn describe(sig: KeySignature, clef: Clef) -> String {
    let t = w();
    let clef = if clef == Clef::Treble { t.s("clef-treble", "treble clef") } else { t.s("clef-bass", "bass clef") };
    let n = sig.count as i64;
    let text = match sig.accidental {
        None => {
            return t
                .with("sig-card-none", "Key signature: no sharps or flats, {{clef}}", &[("clef", &clef)])
                .into_owned();
        }
        Some(Accidental::Sharp) => t.count(
            "sig-card-sharps",
            "Key signature: {{count}} sharp, {{clef}}",
            "Key signature: {{count}} sharps, {{clef}}",
            n,
        ),
        Some(Accidental::Flat) => t.count(
            "sig-card-flats",
            "Key signature: {{count}} flat, {{clef}}",
            "Key signature: {{count}} flats, {{clef}}",
            n,
        ),
    };
    text.replace("{{clef}}", clef)
}

fn name(key: Key) -> String {
    let t = w();
    let mode = if key.mode == KeyMode::Major { t.s("mode-major", "major") } else { t.s("mode-minor", "minor") };
    // The note's glyphs keep left to right inside a sentence of any direction.
    let tonic = format!("\u{2066}{}\u{2069}", key_tonic_glyphs(key));
    t.with("key-name", "{{tonic}} {{mode}}", &[("tonic", &tonic), ("mode", &mode)]).into_owned()
}

fn signature_card(sig: KeySignature, clef: Clef, label: &str) -> Html {
    let view_box = format!("0 0 {} {}", short(CARD_W), short(CARD_H));
    html! {
        figure class=(STAFF_BOX) {
            svg viewBox=(view_box) role="img" aria-label=(label) class="block h-auto w-full text-app-text" {
                (ruling(clef, false))
                g fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round" {
                    @for (i, midi) in signature_positions(sig, clef).into_iter().enumerate() {
                        @let x = 54.0 + i as f64 * 11.0;
                        @let y = card_y(clef_step(clef, midi));
                        @let d = if sig.accidental == Some(Accidental::Sharp) { sharp_path(x, y) } else { flat_path(x, y + CARD_GAP / 4.0) };
                        path d=(d) {}
                    }
                }
            }
        }
    }
}

impl Questions for Keys {
    type Card = Question;
    type Answer = Answer;
    const FRAME: &'static str = "space-y-4";
    const BOX: &'static str = "";
    const MODE: bool = false;

    fn step(&mut self, s: &mut State<Question, Answer>, e: session::Event<Answer>, _: bool) -> Vec<session::Effect> {
        key_signature::step(s, e)
    }

    fn press(&mut self, m: Msg, s: &State<Question, Answer>, _: &mut Ctx) -> Option<Answer> {
        let Msg::Choice(i) = m else { return None };
        s.card()?.choices.get(usize::from(i)).map(|k| Answer { id: key_id(*k) })
    }

    fn words(&self, q: &Shown<Self>, _: &ViewCtx) -> Words {
        let t = w();
        let index = match q.state {
            State::Asking { index, .. } | State::Feedback { index, .. } => *index,
            _ => 0,
        };
        let count = t
            .with("question-count", "Question {{n}} of {{total}}", &[("n", &(index + 1)), ("total", &q.total)])
            .into_owned();
        let line = if q.given().is_some() {
            let name = q.card.map(|c| name(c.key)).unwrap_or_default();
            let right = q.wrong().is_none();
            if right {
                t.with("key-right", "Right: {{name}}.", &[("name", &name)]).into_owned()
            } else {
                t.with("key-not-quite", "Not quite: that is {{name}}.", &[("name", &name)]).into_owned()
            }
        } else if !q.in_session() {
            t.count(
                "key-score",
                "You named {{correct}} of {{total}} key.",
                "You named {{correct}} of {{total}} keys.",
                q.total as i64,
            )
            .replace("{{correct}}", &q.correct().to_string())
            .replace("{{total}}", &q.total.to_string())
        } else if self.mode == KeyMode::Major {
            t.s("key-hint-major", "Count the sharps or flats, then pick the key.").to_owned()
        } else {
            t.s("key-hint-minor", "A minor key shares its signature with a major key. Pick the minor.").to_owned()
        };
        let said = if q.asking() {
            match q.card {
                Some(c) if q.announce => vec![count.clone(), describe(key_signature(c.key), c.clef)],
                _ => Vec::new(),
            }
        } else {
            vec![line.clone()]
        };
        Words { count, line: vec![line], said }
    }

    fn question(&self, q: &Shown<Self>, _: &ViewCtx) -> Html {
        let t = w();
        let prompt = if self.mode == KeyMode::Major {
            t.s("key-prompt-major", "Which major key has this signature?")
        } else {
            t.s("key-prompt-minor", "Which minor key has this signature?")
        };
        html! {
            @if !q.in_session() {
                div class="min-h-40" {}
            } @else if let Some(c) = q.card {
                div class="space-y-2" {
                    @let sig = key_signature(c.key);
                    (signature_card(sig, c.clef, &describe(sig, c.clef)))
                    p class="text-sm leading-5 text-app-text-muted" { (prompt) }
                }
            }
        }
    }

    fn answers(&self, q: &Shown<Self>, _: &ViewCtx) -> Html {
        let t = w();
        let asking = q.asking();
        let picked = q.given().map(|a| a.id.as_str());
        let right_id = q.card.map(|c| key_id(c.key)).unwrap_or_default();
        html! {
            div role="group" aria-label=(t.s("key-choices", "Keys to choose from")) class="grid grid-cols-2 gap-3" {
                @for (i, choice) in q.card.map(|c| c.choices.as_slice()).unwrap_or_default().iter().enumerate() {
                    @let id = key_id(*choice);
                    @let right = !asking && id == right_id;
                    @let wrong = !asking && picked == Some(id.as_str()) && id != right_id;
                    @let tone = if right { "border-app-accent" } else if wrong { "border-app-danger" } else { "border-app-border hover:bg-app-surface-hover" };
                    button type="button" data-key=(id) aria-disabled=[(!asking).then_some("true")] data-do=(msg(Msg::Choice(i as u8)))
                        class={ "inline-flex min-h-11 items-center justify-center gap-2 rounded-app-sm border px-4 text-base font-medium text-app-text transition-colors " (tone) } {
                        span { (name(*choice)) }
                        (super::parts::mark(right, wrong, "music-scales"))
                    }
                }
            }
        }
    }
}
