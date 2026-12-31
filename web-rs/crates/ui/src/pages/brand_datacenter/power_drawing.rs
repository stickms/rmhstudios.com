//! The one-line drawing of the power page, one sheet per station (`PowerDrawing.tsx`).

use leptos::prelude::*;

use crate::i18n::use_t;

#[derive(Clone, Copy, PartialEq)]
pub enum Feed {
    Live,
    Lost,
    Gen,
}

const A: i32 = 225;
const B: i32 = 345;

fn run(y: i32, x1: i32, x2: i32, state: &'static str, id: &'static str) -> impl IntoView {
    view! { <path class="pw-line" data-state=state data-id=id d=format!("M{x1} {y}H{x2}")></path> }
}

/// A circuit breaker: crossed when closed, one blade when open.
fn breaker(x: i32, y: i32, open: bool) -> impl IntoView {
    let blade = if open {
        format!("M{} {}L{} {}", x - 16, y + 16, x + 16, y - 16)
    } else {
        format!("M{} {}L{} {}M{} {}L{} {}", x - 16, y - 16, x + 16, y + 16, x - 16, y + 16, x + 16, y - 16)
    };
    view! {
        <g class="pw-sym" data-dead=open.then_some("true")>
            <rect x=x - 28 y=y - 28 width="56" height="56"></rect>
            <path d=blade></path>
        </g>
    }
}

fn transformer(x: i32, y: i32, dead: bool) -> impl IntoView {
    view! {
        <g class="pw-sym" data-dead=dead.then_some("true")>
            <circle cx=x - 20 cy=y r="32"></circle>
            <circle cx=x + 20 cy=y r="32"></circle>
        </g>
    }
}

fn tag(y: i32, text: &'static str) -> impl IntoView {
    view! { <text class="pw-tag" x="26" y=y - 18>{text}</text> }
}

fn volt(x: i32, y: i32, text: &'static str) -> impl IntoView {
    view! { <text class="pw-volt" x=x y=y text-anchor="middle">{text}</text> }
}

fn leader(tx: i32, ty: i32) -> impl IntoView {
    view! {
        <g class="pw-leader">
            <path d="M40 432H470"></path>
            <path d=format!("M470 432L{tx} {ty}")></path>
            <circle cx=tx cy=ty r="5"></circle>
        </g>
    }
}

fn title_block(x: i32, i: usize) -> impl IntoView {
    let t = use_t("c-rmh-datacenter");
    let y = 452;
    view! {
        <g class="pw-tb">
            <rect x=x y=y width="250" height="92"></rect>
            <path d=format!("M{x} {}H{}M{x} {}H{}M{} {}V{}", y + 34, x + 250, y + 63, x + 250, x + 150, y + 34, y + 92)></path>
            <text x=x + 10 y=y + 23 class="pw-tb-big">{t.s("pow-tb-title", "MAIN POWER TRAIN, ONE-LINE")}</text>
            <text x=x + 10 y=y + 53 class="pw-tb-s">{t.s("pow-tb-sheet", "SHEET")}</text>
            <text x=x + 10 y=y + 82 class="pw-tb-s">
                {format!("{} {}", t.s("pow-tb-scale", "SCALE"), t.s("pow-tb-scale-v", "NONE"))}
            </text>
            <text x=x + 160 y=y + 56 class="pw-tb-v">{format!("E-10{}", i + 1)}</text>
            <text x=x + 160 y=y + 82 class="pw-tb-s">{format!("{} C · {}/4", t.s("pow-tb-rev", "REV"), i + 1)}</text>
        </g>
    }
}

/// The cabinet end of the drawing as a rack elevation.
fn rack(x: i32, y: i32, label: &'static str, live: &'static str) -> impl IntoView {
    const KIT: [(i32, i32); 13] = [
        (1, 2),
        (4, 2),
        (7, 1),
        (9, 4),
        (14, 2),
        (17, 2),
        (20, 1),
        (22, 2),
        (25, 4),
        (30, 2),
        (33, 2),
        (36, 2),
        (39, 3),
    ];
    let (w, h) = (170, 468);
    let u = f64::from(h - 24) / 42.0;
    let units = KIT
        .map(|(at, span)| {
            view! {
                <rect class="pw-u" x=x + 22 y=f64::from(y + 12) + f64::from(at) * u width=w - 44 height=f64::from(span) * u - 3.0></rect>
            }
        })
        .into_iter()
        .collect_view();
    let lamps = KIT
        .map(|(at, _)| view! { <circle class="pw-led" cx=x + 32 cy=f64::from(y + 12) + f64::from(at) * u + 6.0 r="2.4"></circle> })
        .into_iter()
        .collect_view();
    view! {
        <g class="pw-sym pw-cab">
            <rect x=x y=y width=w height=h></rect>
            <path d=format!("M{} {}V{}M{} {}V{}", x + 16, y + 8, y + h - 8, x + w - 16, y + 8, y + h - 8)></path>
            {units}
            {lamps}
            <text class="pw-flag" x=x + w / 2 y=y + h + 24 text-anchor="middle">{label}</text>
            <text class="pw-flag pw-flag-b" x=x + w / 2 y=y + h + 44 text-anchor="middle">{live}</text>
        </g>
    }
}

fn cell(x: i32, y: i32) -> impl IntoView {
    view! { <path d=format!("M{x} {}V{}M{} {}V{}", y - 14, y + 14, x + 10, y - 8, y + 8)></path> }
}

fn utility(feed: Feed) -> impl IntoView {
    let t = use_t("c-rmh-datacenter");
    let out = feed != Feed::Live;
    let flag = if out { t.s("pow-svg-dead", "A FEED: DEAD") } else { t.s("pow-svg-live", "LIVE") };
    let open = out.then(|| {
        view! { <text class="pw-flag pw-flag-b" x="290" y=A - 66 text-anchor="middle">{t.s("pow-svg-open", "BREAKER OPEN")}</text> }
    });
    view! {
        <g>
            {volt(130, A - 14, "13.8 kV")}
            {volt(130, B - 14, "13.8 kV")}
            {volt(830, A - 14, "480 V")}
            {volt(830, B - 14, "480 V")}
            {breaker(290, A, out)}
            {breaker(290, B, false)}
            {transformer(600, A, out)}
            {transformer(600, B, false)}
            <text class="pw-flag" x="290" y=A - 48 text-anchor="middle">{flag}</text>
            {open}
            {leader(580, B + 38)}
        </g>
    }
}

fn ups(feed: Feed) -> impl IntoView {
    let t = use_t("c-rmh-datacenter");
    let (out, lost) = (feed != Feed::Live, feed == Feed::Lost);
    let trains = [(A, "UPS A", true), (B, "UPS B", false)]
        .map(|(y, name, a)| {
            let word = if a && lost { t.s("pow-svg-hold", "HOLDING") } else { t.s("pow-svg-ups-full", "CHARGED 8:00") };
            view! {
                <g class="pw-sym" data-dead=(a && out && !lost).then_some("true")>
                    <rect x="350" y=y - 44 width="300" height="88"></rect>
                    <text class="pw-sym-t" x="368" y=y - 8>{name}</text>
                    <text class="pw-flag pw-flag-in" x="368" y=y + 26>{word}</text>
                    {cell(510, y)}
                    {cell(530, y)}
                    {cell(550, y)}
                    <path d=format!("M584 {}q10-22 20 0t20 0", y + 4)></path>
                </g>
            }
        })
        .into_iter()
        .collect_view();
    view! {
        <g>
            {volt(120, A - 14, "480 V")}
            {volt(120, B - 14, "480 V")}
            {volt(870, A - 14, "480 V")}
            {volt(870, B - 14, "480 V")}
            {breaker(235, A, out)}
            {breaker(235, B, false)}
            {breaker(765, A, false)}
            {breaker(765, B, false)}
            {trains}
            {leader(500, B + 46)}
        </g>
    }
}

fn generation(feed: Feed) -> impl IntoView {
    let t = use_t("c-rmh-datacenter");
    let ats = t.s("pow-svg-ats", "ATS");
    let ready = t.s("pow-svg-gen-ready", "READY");
    let a_word = match feed {
        Feed::Gen => t.s("pow-svg-gen", "ON GENERATOR"),
        Feed::Lost => t.s("pow-svg-gen-start", "STARTING"),
        Feed::Live => ready,
    };
    let plant = [(A, 140, A - 30), (B, 430, B + 30)]
        .map(|(y, gy, from)| {
            view! {
                <g>
                    <g class="pw-sym">
                        <circle cx="560" cy=gy r="40"></circle>
                        <text class="pw-sym-t pw-sym-g" x="560" y=gy + 12 text-anchor="middle">"G"</text>
                        <path d=format!("M600 {gy}H790V{from}")></path>
                        <rect x="705" y=y - 30 width="110" height="60"></rect>
                        <text class="pw-sym-t" x="760" y=y + 9 text-anchor="middle">{ats}</text>
                    </g>
                </g>
            }
        })
        .into_iter()
        .collect_view();
    view! {
        <g>
            {volt(120, A - 14, "480 V")}
            {volt(120, B - 14, "480 V")}
            {volt(900, A - 14, "480 V")}
            {volt(900, B - 14, "480 V")}
            {breaker(270, A, false)}
            {breaker(270, B, false)}
            {plant}
            <text class="pw-flag" x="614" y="122">{a_word}</text>
            <text class="pw-flag pw-flag-b" x="614" y="102">"GEN A"</text>
            <text class="pw-flag" x="614" y="412">{ready}</text>
            <text class="pw-flag pw-flag-b" x="614" y="392">"GEN B"</text>
            {leader(518, 430)}
        </g>
    }
}

fn distribution() -> impl IntoView {
    let t = use_t("c-rmh-datacenter");
    let paths = [(A, t.s("pow-svg-bus-a", "BUSWAY A")), (B, t.s("pow-svg-bus-b", "BUSWAY B"))]
        .map(|(y, bus)| {
            view! {
                <g>
                    <path class="pw-bus" d=format!("M250 {y}H400")></path>
                    <text class="pw-flag pw-flag-b" x="325" y=y + 28 text-anchor="middle">{bus}</text>
                    <g class="pw-sym">
                        <rect x="460" y=y - 30 width="120" height="60"></rect>
                        <text class="pw-sym-t" x="520" y=y + 9 text-anchor="middle">"PDU"</text>
                    </g>
                </g>
            }
        })
        .into_iter()
        .collect_view();
    view! {
        <g>
            {volt(130, A - 24, "480 V")}
            {volt(130, B - 24, "480 V")}
            {volt(520, A - 52, "415/240 V")}
            {volt(520, B - 52, "415/240 V")}
            {paths}
            {leader(540, B + 34)}
            {rack(790, 40, t.s("pow-svg-cab", "CABINET, 40 kW"), t.s("pow-svg-live", "LIVE"))}
        </g>
    }
}

/// What one sheet draws for a state of the A feed: everything inside its `<svg>`.
pub fn segment(i: usize, feed: Feed) -> AnyView {
    let (lost, on_gen, a_out) = (feed == Feed::Lost, feed == Feed::Gen, feed != Feed::Live);
    let (far, end) = (-1400, 2400);
    let held = if on_gen {
        "dead"
    } else if lost {
        "batt"
    } else {
        "live"
    };
    let carried = if lost { "batt" } else { "live" };
    let a = match i {
        0 => run(A, far, end, if a_out { "dead" } else { "live" }, "a").into_any(),
        1 => view! { {run(A, far, 350, if a_out { "dead" } else { "live" }, "a1")} {run(A, 650, end, held, "a2")} }
            .into_any(),
        2 => view! { {run(A, far, 705, held, "a1")} {run(A, 815, end, carried, "a2")} }.into_any(),
        _ => run(A, far, 780, carried, "a").into_any(),
    };
    let b = if i == 2 {
        view! { {run(B, far, 705, "live", "b1")} {run(B, 815, end, "live", "b2")} }.into_any()
    } else {
        run(B, far, if i == 3 { 780 } else { end }, "live", "b").into_any()
    };
    let station = match i {
        0 => utility(feed).into_any(),
        1 => ups(feed).into_any(),
        2 => generation(feed).into_any(),
        _ => distribution().into_any(),
    };
    view! {
        {a}
        {b}
        {tag(A, "A")}
        {tag(B, "B")}
        {station}
        {title_block(if i == 3 { 500 } else { 720 }, i)}
    }
    .into_any()
}
