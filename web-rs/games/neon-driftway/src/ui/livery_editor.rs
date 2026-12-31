//! `LiveryEditor.tsx`: base colour, two accents, a stripe; kept on the device, saved to the account, shared as a code.

use kit::{Answer, Cx, Html, act, html, use_t};
use serde::{Deserialize, Serialize};

use super::view::{BUTTON, svg};
use super::{LIVERY_PATH, Msg as Game, net};
use crate::engine::constants::ICONS;
use crate::engine::livery::{KEY, Livery, STRIPES, Stripe};

#[derive(Serialize, Deserialize)]
pub enum Msg {
    Open,
    Close,
    /// Which colour (0 base, 1 and 2 the accents), and `#rrggbb`.
    Colour(u8, String),
    Stripe(Stripe),
    Copy,
    /// Whether the clipboard took it.
    Copied(bool),
    Code(String),
    Import,
    Save,
    Loaded {
        status: u16,
        text: String,
    },
    Saved {
        status: u16,
    },
}

pub struct Editor {
    pub livery: Livery,
    pub open: bool,
    code: String,
}

impl Editor {
    pub fn new(livery: Livery) -> Self {
        Self { livery, open: false, code: String::new() }
    }

    /// A saved livery follows the member to a new browser.
    pub fn load(&self, cx: &mut Cx<Game>) {
        cx.get(LIVERY_PATH, |a: Answer| Game::Livery(Msg::Loaded { status: a.status, text: a.text }));
    }

    fn set(&mut self, livery: Livery, cx: &mut Cx<Game>) {
        self.livery = livery;
        cx.store_json(KEY, &self.livery);
    }

    /// What to tell the reader, when there is something.
    pub fn update(&mut self, msg: Msg, cx: &mut Cx<Game>) -> Option<&'static str> {
        let t = use_t("f-action");
        match msg {
            Msg::Open => self.open = true,
            Msg::Close => self.open = false,
            Msg::Colour(slot, value) => {
                let colour = Livery::colour(&value)?;
                let mut next = self.livery.clone();
                match slot {
                    0 => next.base = colour,
                    1 => next.accent1 = colour,
                    _ => next.accent2 = colour,
                }
                self.set(next, cx);
            }
            Msg::Stripe(stripe) => self.set(Livery { stripe, ..self.livery.clone() }, cx),
            Msg::Copy => {
                cx.copy(&self.livery.encode(), |done| Game::Livery(Msg::Copied(done)));
            }
            Msg::Copied(done) => return done.then(|| t.s("ndw-livery-copied", "Code copied")),
            Msg::Code(code) => self.code = code,
            Msg::Import => {
                if self.code.trim().is_empty() {
                    return None;
                }
                let Some(livery) = Livery::decode(&self.code) else {
                    return Some(t.s("ndw-livery-bad-code", "That is not a valid livery code"));
                };
                self.set(livery, cx);
                self.code.clear();
            }
            Msg::Save => {
                let body = net::Code { code: Some(self.livery.encode()) };
                cx.send("PUT", LIVERY_PATH, Some(&body), |a: Answer| Game::Livery(Msg::Saved { status: a.status }));
            }
            Msg::Loaded { status, text } => {
                let code = (Answer { status, text }).found::<net::Code>().and_then(|c| c.code);
                if let Some(remote) = code.and_then(|code| Livery::decode(&code)) {
                    self.set(remote, cx);
                }
            }
            Msg::Saved { status } => {
                return Some(if (200..300).contains(&status) {
                    t.s("ndw-livery-saved", "Livery saved to your account")
                } else {
                    t.s("ndw-livery-save-failed", "Could not save the livery")
                });
            }
        }
        None
    }
}

/// `drawLivery` as a drawing of 160 units.
fn preview(livery: &Livery) -> Html {
    let colour = |hex: &str| format!("#{hex}");
    html! {
        svg viewBox="0 0 100 100" class="size-32 rounded-lg" aria-hidden="true" {
            rect x="0" y="0" width="100" height="100" fill=(colour(&livery.base)) {}
            @for (x, width, paint) in livery.bands() {
                rect x=(kit::js::short(x * 100.0)) y="0" width=(kit::js::short(width * 100.0)) height="100" fill=(colour(paint)) {}
            }
            @if livery.stripe == Stripe::Chevron {
                @for i in 0..4 {
                    @let paint = if i % 2 == 1 { &livery.accent2 } else { &livery.accent1 };
                    path d={ "M10 " (30 + i * 20) "L50 " (10 + i * 20) "L90 " (30 + i * 20) } fill="none" stroke=(colour(paint)) stroke-width="7" {}
                }
            }
        }
    }
}

pub fn view(editor: &Editor, signed_in: bool) -> Html {
    if !editor.open {
        return html! {};
    }
    let t = use_t("f-action");
    let livery = &editor.livery;
    let say = |msg: Msg| act(&Game::Livery(msg));
    let colours = [
        (t.s("ndw-livery-base", "Base colour"), &livery.base),
        (t.s("ndw-livery-accent1", "Accent 1"), &livery.accent1),
        (t.s("ndw-livery-accent2", "Accent 2"), &livery.accent2),
    ];
    let stripe = |stripe: Stripe| match stripe {
        Stripe::None => t.s("ndw-stripe-none", "Plain"),
        Stripe::Center => t.s("ndw-stripe-center", "Centre"),
        Stripe::Twin => t.s("ndw-stripe-twin", "Twin"),
        Stripe::Chevron => t.s("ndw-stripe-chevron", "Chevron"),
        Stripe::Side => t.s("ndw-stripe-side", "Side"),
    };
    let small = "rounded-md border border-zinc-600 text-zinc-200 hover:bg-zinc-800";
    html! {
        div data-key="livery" class="absolute inset-0 z-50 flex items-center justify-center bg-black/70 p-4" {
            div role="dialog" aria-modal="true" aria-labelledby="livery-title" class="max-h-[90dvh] w-full max-w-md space-y-4 overflow-y-auto rounded-lg border border-zinc-700 bg-zinc-900 p-4 text-white" {
                div class="flex items-start justify-between gap-3" {
                    h2 id="livery-title" class="text-lg font-bold" { (t.s("ndw-livery-title", "Livery editor")) }
                    button type="button" data-do=(say(Msg::Close)) class="min-h-11 min-w-11 rounded text-xl text-zinc-400 hover:text-white" aria-label=(use_t("c-neon-driftway").s("back", "Back")) { "×" }
                }
                p class="text-sm text-zinc-400" { (t.s("ndw-livery-desc", "Paints your own bonnet and wheel hub. Other drivers in multiplayer do not see it: the car update that is sent between players carries no paint.")) }
                div class="flex justify-center" { (preview(livery)) }
                @for (slot, (label, value)) in colours.iter().enumerate() {
                    label class="flex items-center justify-between gap-3 text-sm" {
                        span { (label) }
                        input type="color" value={ "#" (value) } data-input=(say(Msg::Colour(slot as u8, "$value".into()))) class="h-11 w-16 cursor-pointer rounded bg-transparent";
                    }
                }
                div role="radiogroup" aria-label=(t.s("ndw-livery-stripe", "Stripe")) class="flex flex-wrap gap-1" {
                    @for one in STRIPES {
                        @let on = one == livery.stripe;
                        button type="button" role="radio" aria-checked=(if on { "true" } else { "false" }) data-do=(say(Msg::Stripe(one)))
                            class={ "min-h-11 flex-1 rounded border px-2 text-xs font-bold " (if on { "border-cyan-400 bg-cyan-500/20 text-cyan-200" } else { "border-zinc-700 text-zinc-400" }) } {
                            (stripe(one))
                        }
                    }
                }
                div class="flex items-center gap-2" {
                    code class="flex-1 truncate rounded border border-zinc-700 bg-black px-2 py-1.5 text-xs" dir="ltr" { (livery.encode()) }
                    button type="button" data-do=(say(Msg::Copy)) class={ (BUTTON) " " (small) } {
                        (svg(&ICONS.copy, "w-4 h-4")) (t.s("ndw-livery-copy", "Copy"))
                    }
                }
                form class="flex items-center gap-2" data-submit=(say(Msg::Import)) {
                    input value=(editor.code) data-input=(say(Msg::Code("$value".into()))) placeholder="ND1-00c8ff-ffffff-ff3366-0" dir="ltr"
                        aria-label=(t.s("ndw-livery-import-label", "Livery code to import")) class="min-h-11 min-w-0 flex-1 rounded border border-zinc-700 bg-black px-2 text-sm";
                    button type="submit" disabled[editor.code.trim().is_empty()] class={ (BUTTON) " " (small) } { (t.s("ndw-livery-import", "Import")) }
                }
                button type="button" data-do=(say(Msg::Save)) disabled[!signed_in] class={ (BUTTON) " w-full bg-cyan-600 text-white" } { (t.s("ndw-livery-save", "Save to my account")) }
            }
        }
    }
}
