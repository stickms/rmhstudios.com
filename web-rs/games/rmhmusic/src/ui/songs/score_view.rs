//! `ScoreView.tsx`: a song's score in its fixed window, with the cursor and the pencil marks.

use kit::js::short;
use kit::{Html, html};

use crate::engine::learn::staff_card_layout::{
    CARD_GAP, HEAD_RX, HEAD_RY, clef_glyph, flat_path, now_mark_path, ruled_line, sharp_path,
};
use crate::engine::songs::layout::{
    LaidNote, Layout, MARK_Y, NOW_Y, STAFF_BOTTOM, STAFF_TOP, System, TAB_GAP, TAB_TOP, UNIT_PX,
};
use crate::engine::songs::score::{Printed, Version};
use crate::engine::theory::clef::Clef;

/// A pencilled natural sign.
pub fn natural_path(x: f64, y: f64) -> String {
    let f = |n: f64| short((n * 100.0).round() / 100.0).to_string();
    let line = |x0, y0, x1, y1| format!("M {} {} L {} {}", f(x0), f(y0), f(x1), f(y1));
    [
        line(x - 2.4, y - 9.0, x - 2.4, y + 4.0),
        line(x + 2.4, y - 4.0, x + 2.4, y + 9.0),
        line(x - 2.4, y - 2.0, x + 2.4, y - 4.0),
        line(x - 2.4, y + 4.0, x + 2.4, y + 2.0),
    ]
    .join(" ")
}

/// A lone eighth's flag from its stem's end, curling away from the head.
pub fn flag_path(x: f64, y: f64, up: bool) -> String {
    let f = |n: f64| short((n * 100.0).round() / 100.0).to_string();
    let d = if up { 1.0 } else { -1.0 };
    format!(
        "M {} {} C {} {} {} {} {} {}",
        f(x),
        f(y),
        f(x + 1.0),
        f(y + 7.0 * d),
        f(x + 9.0),
        f(y + 9.0 * d),
        f(x + 6.0),
        f(y + 18.0 * d)
    )
}

/// A pencil tick or cross.
fn mark_path(x: f64, y: f64, right: bool) -> String {
    let f = |n: f64| short((n * 100.0).round() / 100.0).to_string();
    if right {
        format!(
            "M {} {} L {} {} L {} {}",
            f(x - 4.0),
            f(y),
            f(x - 1.0),
            f(y + 3.5),
            f(x + 4.5),
            f(y - 4.0)
        )
    } else {
        format!(
            "M {} {} L {} {} M {} {} L {} {}",
            f(x - 3.5),
            f(y - 3.5),
            f(x + 3.5),
            f(y + 3.5),
            f(x + 3.5),
            f(y - 3.5),
            f(x - 3.5),
            f(y + 3.5)
        )
    }
}

fn n(value: f64) -> String {
    short(value).to_string()
}

fn ruling(sys: &System, version: Version) -> Html {
    let glyph = clef_glyph(if version.bass() { Clef::Bass } else { Clef::Treble });
    let (left, right) = (4.0, sys.right);
    let tab_bottom = TAB_TOP + 5.0 * TAB_GAP;
    let guitar = version == Version::Guitar;
    html! {
        g fill="none" stroke="currentColor" stroke-width="1" stroke-linecap="round" opacity="0.6" {
            @for i in 0..5 {
                path d=(ruled_line(i, left, right)) {}
            }
            path d={ "M " (n(left + 0.2)) " " (n(STAFF_TOP - 0.3)) " L " (n(left - 0.2)) " " (n(STAFF_BOTTOM + 0.3)) } {}
            @if guitar {
                @for i in 0..6 {
                    @let y = TAB_TOP + f64::from(i) * TAB_GAP;
                    path d={ "M " (n(left)) " " (n(y)) " L " (n(right)) " " (n(y + if i % 2 == 1 { 0.3 } else { -0.2 })) } {}
                }
                path d={ "M " (n(left)) " " (n(TAB_TOP)) " L " (n(left)) " " (n(tab_bottom)) } {}
            }
        }
        g fill="none" stroke="currentColor" stroke-linecap="round" stroke-width="1.2" {
            @for (i, &x) in sys.bar_lines.iter().enumerate() {
                @let last = sys.is_final && i == sys.bar_lines.len() - 1;
                @for (y1, y2) in [Some((STAFF_TOP, STAFF_BOTTOM)), guitar.then_some((TAB_TOP, tab_bottom))].into_iter().flatten() {
                    @if last {
                        g {
                            line x1=(n(x - 5.0)) x2=(n(x - 5.0)) y1=(n(y1)) y2=(n(y2)) {}
                            line x1=(n(x - 1.2)) x2=(n(x - 1.2)) y1=(n(y1)) y2=(n(y2)) stroke-width="3" {}
                        }
                    } @else {
                        line x1=(n(x)) x2=(n(x)) y1=(n(y1)) y2=(n(y2)) {}
                    }
                }
            }
        }
        g fill="currentColor" {
            path d=(glyph.path) {}
            @for d in &glyph.dots {
                circle cx=(n(d.cx)) cy=(n(d.cy)) r=(n(d.r)) {}
            }
            @if version.octave_clef() {
                text x="19.5" y="101" text-anchor="middle" direction="ltr" font-size="10" class="rmm-display" stroke="none" { "8" }
            }
            @if guitar {
                text x="14" y=(n(TAB_TOP + 13.0)) text-anchor="middle" direction="ltr" font-size="9" class="rmm-display" stroke="none" {
                    tspan x="14" dy="0" { "T" }
                    tspan x="14" dy="9" { "A" }
                    tspan x="14" dy="9" { "B" }
                }
            }
        }
        g fill="none" stroke="currentColor" stroke-linecap="round" stroke-width="1.2" {
            @for k in &sys.key_sig {
                path d=(if k.kind == Printed::Sharp { sharp_path(k.x, k.y) } else { flat_path(k.x, k.y) }) {}
            }
        }
        @if let Some(time) = sys.time_sig {
            g fill="currentColor" text-anchor="middle" direction="ltr" font-size="21" class="rmm-display" {
                text x=(n(time.x)) y=(n(STAFF_TOP + 2.0 * CARD_GAP - 3.0)) { (n(time.beats)) }
                text x=(n(time.x)) y=(n(STAFF_BOTTOM - 3.0)) { (time.unit) }
            }
        }
    }
}

fn head(note: &LaidNote, open_width: &str) -> Html {
    let turn = format!("rotate(-20 {} {})", n(note.x), n(note.y));
    html! {
        ellipse cx=(n(note.x)) cy=(n(note.y)) rx=(n(HEAD_RX)) ry=(n(HEAD_RY)) transform=(turn)
            stroke=[note.filled.then_some("none")] fill=[(!note.filled).then_some("none")]
            stroke-width=[(!note.filled).then_some(open_width)] {}
    }
}

fn glyph(note: &LaidNote) -> Html {
    html! {
        g {
            @for (i, l) in note.ledgers.iter().enumerate() {
                @let tilt = if i % 2 == 1 { -0.3 } else { 0.35 };
                path d={ "M " (n(l.x0)) " " (n(l.y + tilt)) " L " (n(l.x1)) " " (n(l.y - tilt)) } stroke-width="1.4" fill="none" {}
            }
            @if let Some(s) = note.stem {
                line x1=(n(s.x)) x2=(n(s.x)) y1=(n(s.y1)) y2=(n(s.y2)) stroke-width="1.3" {}
                @if note.flag {
                    path d=(flag_path(s.x, s.y2, s.y2 < note.y)) stroke-width="1.6" fill="none" {}
                }
            }
            (head(note, "1.6"))
            @if let Some(dot) = note.dot {
                circle cx=(n(dot.x)) cy=(n(dot.y)) r="1.6" stroke="none" {}
            }
            @if let Some(a) = note.accidental {
                path d=(match a.kind {
                    Printed::Sharp => sharp_path(a.x, a.y),
                    Printed::Flat => flat_path(a.x, a.y),
                    Printed::Natural => natural_path(a.x, a.y),
                }) stroke-width="1.2" fill="none" {}
            }
        }
    }
}

/// The score's window. Empty until its width is known.
pub fn view(layout: Option<&Layout>, cursor: i32, marks: &[Option<bool>], label: &str) -> Html {
    html! {
        div class="rmm-score" tabindex="0" role="group" aria-label=(label) data-key="score" {
            @if let Some(layout) = layout {
                svg width=(n(layout.width * UNIT_PX)) height=(n(layout.height * UNIT_PX))
                    viewBox={ "0 0 " (n(layout.width)) " " (n(layout.height)) } aria-hidden="true" class="block text-app-text" {
                    @for sys in &layout.systems {
                        g transform={ "translate(0 " (n(sys.top)) ")" } {
                            (ruling(sys, layout.version))
                            g stroke="currentColor" fill="currentColor" stroke-linecap="round" {
                                @for note in &sys.notes { (glyph(note)) }
                                @for b in &sys.beams {
                                    line x1=(n(b.x1)) y1=(n(b.y1)) x2=(n(b.x2)) y2=(n(b.y2)) stroke-width="4" stroke-linecap="butt" {}
                                }
                            }
                            @if layout.version == Version::Guitar {
                                g fill="currentColor" stroke="none" font-size="10" text-anchor="middle" direction="ltr" class="rmm-tab-fret" {
                                    @for note in &sys.notes {
                                        @if let Some(tab) = note.tab {
                                            text x=(n(note.x)) y=(n(tab.y + 3.5)) { (tab.fret) }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    @for sys in &layout.systems {
                        g transform={ "translate(0 " (n(sys.top)) ")" } {
                            @for note in &sys.notes {
                                @if note.index as i32 == cursor {
                                    g class="text-app-accent" stroke="currentColor" fill="currentColor" data-key={ "cursor" (note.index) } {
                                        (head(note, "1.8"))
                                        path d=(now_mark_path(note.x, NOW_Y)) fill="none" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" {}
                                    }
                                } @else if let Some(right) = marks.get(note.index).copied().flatten() {
                                    path data-key={ "mark" (note.index) } class=(if right { "text-app-accent" } else { "text-app-danger" })
                                        d=(mark_path(note.x, MARK_Y, right)) fill="none" stroke="currentColor" stroke-width="1.4"
                                        stroke-linecap="round" stroke-linejoin="round" {}
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
