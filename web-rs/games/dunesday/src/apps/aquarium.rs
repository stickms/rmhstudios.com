//! The aquarium (`AquariumApp.tsx` and `Aquarium.tsx`): tap a fish and it darts off.

use kit::Html;
use maud::html;
use serde::{Deserialize, Serialize};

use crate::ui::app::{App, At, Ctx};
use crate::ui::sfx::Sfx;

/// Class, body, fin, top, seconds across, delay, width.
const FISH: [(&str, &str, &str, u8, u8, i8, u8); 5] = [
    ("ds-fish--a", "#ff8a3d", "#ffd23d", 22, 16, -3, 46),
    ("ds-fish--b", "#3db6ff", "#a7ecff", 48, 22, -11, 38),
    ("ds-fish--a", "#ffd23d", "#ff8a3d", 64, 19, -7, 30),
    ("ds-fish--b", "#ff5fa2", "#ffc2dc", 34, 26, -18, 34),
    ("ds-fish--a", "#5fe08a", "#d4ffb8", 72, 24, -14, 26),
];

#[derive(Serialize, Deserialize)]
pub enum Msg {
    Startle(usize),
}

#[derive(Default)]
pub struct Aquarium {
    /// How often each fish was tapped: a new count plays the dart again.
    taps: [u32; 5],
}

impl App for Aquarium {
    type Msg = Msg;

    fn open(_: &mut Ctx<Msg>) -> Self {
        Self::default()
    }

    fn update(&mut self, Msg::Startle(fish): Msg, ctx: &mut Ctx<Msg>) {
        if let Some(taps) = self.taps.get_mut(fish) {
            *taps += 1;
            ctx.sfx(Sfx::Bloop);
        }
    }

    fn view(&self, at: &At<Msg>) -> Html {
        html! {
            div class="ds-aquarium-app" {
                div class="ds-tank" aria-hidden="true" {
                    div class="ds-tank-water" {
                        div class="ds-tank-caustics" {}
                        @for (i, &(class, body, fin, top, dur, delay, size)) in FISH.iter().enumerate() {
                            @let startled = if self.taps[i] > 0 { " ds-fish--startled" } else { "" };
                            span class={ "ds-fish " (class) (startled) } data-key={ "f" (i) "-" (self.taps[i]) }
                                style={ "top:" (top) "%;width:" (size) "px;animation-duration:" (dur) "s;animation-delay:" (delay) "s" }
                                data-down=(at.act(Msg::Startle(i))) {
                                span class="ds-fish-inner" {
                                    svg viewBox="0 0 64 40" {
                                        path d="M50 20 L63 8 L60 20 L63 32 Z" fill=(fin) {}
                                        ellipse cx="28" cy="20" rx="24" ry="14" fill=(body) {}
                                        path d="M22 7 Q30 -2 38 8 Z" fill=(fin) {}
                                        path d="M20 22 Q26 30 32 23" stroke=(fin) stroke-width="3" fill="none" stroke-linecap="round" {}
                                        ellipse cx="22" cy="13" rx="14" ry="5" fill="#ffffff" opacity="0.45" {}
                                        circle cx="13" cy="17" r="3.4" fill="#fff" {}
                                        circle cx="12.4" cy="17" r="1.8" fill="#0b2a4a" {}
                                    }
                                }
                            }
                        }
                        @for (i, left) in [12, 30, 55, 78, 90].iter().enumerate() {
                            span class="ds-tank-bubble" style={ "left:" (left) "%;animation-delay:-" (i * 17 / 10) "." (i * 17 % 10) "s" } {}
                        }
                        @for (i, left) in [8, 22, 70, 86].iter().enumerate() {
                            span class="ds-weed" style={ "left:" (left) "%;height:" (38 + (i % 2) * 18) "%;animation-delay:-" (i) "s" } {}
                        }
                        div class="ds-tank-sand" {}
                    }
                    div class="ds-tank-shine" {}
                }
            }
        }
    }
}
