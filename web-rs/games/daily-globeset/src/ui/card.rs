//! One card (`GlobeSetCard.tsx`): six places for six dots, each colour always in its own.

use kit::{Html, act, html, use_t};

use super::Msg;
use crate::engine::Card;

pub const TOKENS: [&str; 6] = [
    "--globeset-dot-red",
    "--globeset-dot-orange",
    "--globeset-dot-yellow",
    "--globeset-dot-green",
    "--globeset-dot-blue",
    "--globeset-dot-purple",
];

pub fn color_name(bit: usize) -> &'static str {
    let t = use_t("c-daily-puzzles");
    match bit {
        0 => t.s("globeset-color-red", "red"),
        1 => t.s("globeset-color-orange", "orange"),
        2 => t.s("globeset-color-yellow", "yellow"),
        3 => t.s("globeset-color-green", "green"),
        4 => t.s("globeset-color-blue", "blue"),
        _ => t.s("globeset-color-purple", "purple"),
    }
}

/// The glyph in a dot, so that colour is not the only thing said: circle, triangle, square, diamond, hexagon, star. At
/// a radius of 6.38, as `shapePath` draws them.
const SHAPES: [&str; 6] = [
    "M -6.38 0 a 6.38 6.38 0 1 0 12.76 0 a 6.38 6.38 0 1 0 -12.76 0 Z",
    "M 0 -6.38 L 5.87 4.21 L -5.87 4.21 Z",
    "M -4.98 -4.98 H 4.98 V 4.98 H -4.98 Z",
    "M 0 -6.38 L 6.38 0 L 0 6.38 L -6.38 0 Z",
    "M 0 -6.38 L 5.53 -3.19 L 5.53 3.19 L 0 6.38 L -5.53 3.19 L -5.53 -3.19 Z",
    "M 0 -6.38 L 1.69 -2.32 L 6.07 -1.97 L 2.73 0.89 L 3.75 5.16 L 0 2.87 L -3.75 5.16 L -2.73 0.89 L -6.07 -1.97 L -1.69 -2.32 Z",
];

#[derive(Default)]
pub struct Looks {
    pub selected: bool,
    pub hinted: bool,
    pub solving: bool,
    pub disabled: bool,
    pub shapes: bool,
    /// 1 to 7.
    pub position: usize,
    /// On the globe: its place, so that the globe turns to it on focus. And whether it is in the tab order.
    pub place: Option<(usize, bool)>,
}

pub fn card(card: Card, looks: &Looks) -> Html {
    let dots: Vec<&str> = (0..6).filter(|&bit| card & (1 << bit) != 0).map(color_name).collect();
    let label = use_t("c-daily-puzzles").with(
        "globeset-card-label",
        "Card {{n}}: {{dots}}",
        &[("n", &looks.position), ("dots", &dots.join(", "))],
    );
    let edge = if looks.solving {
        "border-site-success"
    } else if looks.hinted && !looks.selected {
        "border-site-warning"
    } else if looks.selected {
        "border-site-accent"
    } else {
        "border-[var(--globeset-card-edge)] hover:border-site-accent/60"
    };
    let ring = if looks.selected { " shadow-[0_0_0_4px_var(--site-bg-subtle)]" } else { "" };
    let focus = looks.place.map(|(at, _)| act(&Msg::Pointer { at, what: "$value".to_owned() }));
    let out_of_order = looks.place.is_some_and(|(_, reachable)| !reachable);
    html! {
        button type="button" data-do=(act(&Msg::Toggle(card))) disabled[looks.disabled] data-pointer=[focus]
            tabindex=[out_of_order.then_some("-1")] aria-pressed=(if looks.selected { "true" } else { "false" })
            aria-label=(label)
            class={ "gs-card group relative aspect-[10/7] w-full rounded-site border-2 outline-none transition-[border-color,box-shadow,transform] duration-site focus-visible:ring-2 focus-visible:ring-site-accent focus-visible:ring-offset-2 focus-visible:ring-offset-site-bg disabled:cursor-default "
                (edge) (ring) }
            style="background:var(--globeset-card-face)" {
            span aria-hidden="true" class="absolute start-1.5 top-1 font-mono text-[0.6rem] leading-none opacity-35"
                style="color:var(--globeset-dot-ink)" { (looks.position) }
            svg viewBox="0 0 100 72" class="h-full w-full" focusable="false" aria-hidden="true" {
                @for bit in (0..6).filter(|&bit| card & (1 << bit) != 0) {
                    g transform=(["translate(", ["20", "50", "80"][bit % 3], " ", if bit < 3 { "22" } else { "52" }, ")"].concat()) {
                        circle r="11" fill={ "var(" (TOKENS[bit]) ")" } stroke="var(--globeset-dot-ink)"
                            stroke-opacity="0.45" stroke-width="1" {}
                        @if looks.shapes {
                            path d=(SHAPES[bit]) fill="none" stroke="var(--globeset-dot-ink)" stroke-opacity="0.8"
                                stroke-width="1.6" stroke-linejoin="round" {}
                        }
                    }
                }
            }
        }
    }
}
