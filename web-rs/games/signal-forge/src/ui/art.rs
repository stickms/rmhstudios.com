//! The drawings, which are the React components' own (`data/art.json`): icons, waveforms, machines and the forge.

use kit::js::short;
use kit::{Html, html};

use crate::engine::data::{ART, Enemy, Intent, Tier, WAVES, Wave};

pub const INK: &str = "currentColor";
pub const AMBER: &str = "#FF8A2A";
pub const GOLD: &str = "#FFD27A";
pub const CYAN: &str = "#46D8F2";

/// The forge behind a screen: `menu`, or the act.
pub fn backdrop(scene: &str) -> Html {
    let markup = ART.backdrops.get(scene).map_or("", |markup| markup.0);
    // From the table, which has no player's words in it.
    Html::from_already_escaped_const(markup)
}

pub fn icon(name: &str, size: f64, color: &str) -> Html {
    let Some(icon) = ART.icons.get(name) else { panic!("no icon {name}") };
    let (fill, stroke, width) = if icon.stroked { ("none", color, "2.2") } else { (color, "none", "0") };
    html! {
        svg width=(short(size)) height=(short(size)) viewBox="0 0 24 24" aria-hidden="true" {
            path d=(icon.d) fill=(fill) stroke=(stroke) stroke-width=(width) stroke-linecap="round"
                stroke-linejoin="round" fill-rule="evenodd" {}
        }
    }
}

pub fn wave_color(wave: Wave) -> &'static str {
    match wave {
        Wave::Pulse => "#FFA436",
        Wave::Sine => "#46D8F2",
        Wave::Saw => "#FF6B5A",
        Wave::Noise => "#A6E86A",
        Wave::Any => "#F6E7D2",
    }
}

/// A waveform. A wildcard is all four at once.
pub fn wave(wave: Wave, size: i32, color: Option<&str>, width: f64) -> Html {
    let shown = if wave == Wave::Any { WAVES.as_slice() } else { &[wave] };
    let width = short(if wave == Wave::Any { width * 0.55 } else { width });
    html! {
        svg width=(size) height=(size) viewBox="0 0 24 24" aria-hidden="true" fill="none" stroke-linecap="round"
            stroke-linejoin="round" {
            @for one in shown {
                path d=(ART.waves.get(one.word()).map_or("", |d| d.0)) stroke-width=(width)
                    stroke=(color.filter(|_| wave != Wave::Any).unwrap_or(wave_color(*one))) {}
            }
        }
    }
}

pub fn intent_icon(kind: Option<Intent>) -> (&'static str, &'static str) {
    match kind.unwrap_or(Intent::Attack) {
        Intent::Attack => ("combat", "#FF6B5A"),
        Intent::Defend => ("block", "#46D8F2"),
        Intent::Buff => ("strength", "#FFA436"),
        Intent::Debuff => ("weak", "#C9A8FF"),
        Intent::Disrupt => ("static", "#A6E86A"),
        Intent::Summon => ("elite", "#FFD27A"),
        Intent::Charge => ("energy", "#FFD27A"),
    }
}

/// A machine: its silhouette in its act's metals, a crest for an elite, a halo for a boss. `id` is this drawing's own.
pub fn enemy(def: &Enemy, size: i32, id: &str) -> Html {
    let drawn = ART.inks.get(&def.act.to_string()).zip(ART.shapes.get(&def.shape));
    let Some((ink, shape)) = drawn else { panic!("no drawing of {}", def.id) };
    let core = ["sf-core-", id].concat();
    let halo = ["sf-halo-", id].concat();
    let mut body = shape.0.to_owned();
    for (name, value) in [
        ("@plate@", ink.plate.0),
        ("@dark@", ink.plate_dark.0),
        ("@trim@", ink.trim.0),
        ("@glow@", ink.glow.0),
        ("@core@", ink.core.0),
        ("@id@", core.as_str()),
    ] {
        body = body.replace(name, value);
    }
    html! {
        svg width=(size) height=(size) viewBox="-10 -10 140 140" aria-hidden="true" class="sf-enemy-art" {
            defs {
                radialGradient id=(core) {
                    stop offset="0%" stop-color="#FFFFFF" {}
                    stop offset="35%" stop-color=(ink.core) {}
                    stop offset="100%" stop-color=(ink.glow) {}
                }
                radialGradient id=(halo) {
                    stop offset="55%" stop-color=(ink.glow) stop-opacity="0.32" {}
                    stop offset="100%" stop-color=(ink.glow) stop-opacity="0" {}
                }
            }
            @if def.tier == Tier::Boss { circle cx="60" cy="60" r="70" fill={ "url(#" (halo) ")" } {} }
            ellipse cx="60" cy="118" rx="40" ry="6" fill="#000" opacity="0.45" {}
            (Html::from_already_escaped(body))
            @if def.tier == Tier::Elite {
                path d="M40 4 L48 -6 L54 4 L60 -8 L66 4 L72 -6 L80 4" fill="none" stroke="#D7894A" stroke-width="3"
                    stroke-linejoin="round" {}
            }
            @if def.tier == Tier::Boss {
                path d="M30 2 L40 -8 L50 2 L60 -10 L70 2 L80 -8 L90 2" fill="none" stroke=(ink.core)
                    stroke-width="3.5" stroke-linejoin="round" {}
            }
        }
    }
}
