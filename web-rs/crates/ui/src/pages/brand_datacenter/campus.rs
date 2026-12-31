//! One campus as a dossier (`CampusPage.tsx`, `CampusDrawings.tsx`, `campus/HallModel.tsx`). The model is the SVG
//! React shows without WebGL; turning it is `browser/brand_datacenter/`.

use leptos::prelude::*;

use super::shared::{
    ROOT, accent, campus_href, cooling_label, cooling_lines, current, descriptions, desk_href, floors, frame, names,
    panel_head, supply_label,
};
use crate::address::Address;
use crate::calc::brand_datacenter::{
    CAMPUSES, Campus, HOME_PITCH, HOME_YAW, PUE_TARGET, code_stretch, model, percent, pue_fraction, racks, rtt,
    wireframe,
};
use crate::i18n::use_t;
use crate::pages::page::{Drawn, Head, drawn};

/// The names a campus page is headed with in search results, which are not translated.
const TITLES: [&str; 6] = [
    "Ashburn, Virginia",
    "Dublin, Ireland",
    "Singapore",
    "Frankfurt, Germany",
    "Hillsboro, Oregon",
    "São Paulo, Brazil",
];

pub fn draw(address: &Address) -> Option<Drawn> {
    let id = address.param("campus");
    let i = CAMPUSES.iter().position(|c| c.id == id)?;
    let name = TITLES[i];
    let path = campus_href(CAMPUSES[i].id);
    let head = Head {
        title: format!("{name} — RMH Datacenter"),
        description: format!(
            "The {name} campus of RMH Datacenter: its hall, contracted power, PUE, cooling, power sourcing, carriers, committed capacity and latency to the other five campuses."
        ),
        path: path.clone(),
        ..Head::default()
    };
    Some(drawn(frame("campus", &path, page(i)))?.with_head(head))
}

fn hall_model(c: &'static Campus, label: String) -> impl IntoView {
    let t = use_t("c-rmh-datacenter");
    let wf = wireframe(&c.hall, HOME_YAW, HOME_PITCH, 4, 4);
    let lines = model(c, &wf);
    let [x, y, w, h] = lines.view;
    let wires = wf
        .wires
        .iter()
        .map(|wire| {
            let points = wire.points.iter().map(|(x, y)| format!("{x:.1},{y:.1}")).collect::<Vec<_>>().join(" ");
            view! {
                <polyline points=points fill="none" class="cm-wire" stroke-opacity=format!("{:.2}", 0.35 + 0.5 * wire.depth)></polyline>
            }
        })
        .collect_view();
    let rows = lines
        .racks
        .iter()
        .map(|&[(ax, ay), (bx, by), (ex, ey)]| {
            view! {
                <g>
                    <line x1=bx y1=by x2=ex y2=ey class="cm-rack-dim"></line>
                    <line x1=ax y1=ay x2=bx y2=by class="cm-rack-lit"></line>
                </g>
            }
        })
        .collect_view();
    let fibres = lines
        .fibres
        .iter()
        .map(|points| {
            let points = points.iter().map(|(x, y)| format!("{x:.1},{y:.1}")).collect::<Vec<_>>().join(" ");
            view! { <polyline points=points fill="none" class="cm-fibre"></polyline> }
        })
        .collect_view();
    view! {
        <figure class="cm-model" data-live="false">
            <div
                class="cm-stage"
                tabindex="0"
                role="group"
                aria-roledescription=t.s("campus-model-role", "orbitable model")
                aria-label=label
                data-campus=c.id
            >
                <svg class="cm-svg" viewBox=format!("{x:.1} {y:.1} {w:.1} {h:.1}") aria-hidden="true">
                    {wires}
                    {rows}
                    {fibres}
                </svg>
            </div>
            <div class="cm-controls">
                <button type="button" class="cm-btn" data-turn="left" aria-label=t.s("campus-turn-left", "Turn the model left")>"◂"</button>
                <button type="button" class="cm-btn" data-turn="home">{t.s("campus-reset", "Reset view")}</button>
                <button type="button" class="cm-btn" data-turn="right" aria-label=t.s("campus-turn-right", "Turn the model right")>"▸"</button>
            </div>
        </figure>
    }
}

/// The PUE on a half dial from 1.00 to the 1.40 floor, with the 1.20 target ticked.
fn dial(pue: f64, label: &'static str, target: &'static str) -> impl IntoView {
    const R: f64 = 78.0;
    let at = |f: f64, r: f64| {
        let a = std::f64::consts::PI * (1.0 - f);
        (100.0 + a.cos() * r, 100.0 - a.sin() * r)
    };
    let f = pue_fraction(pue);
    let (nx, ny) = at(f, R - 10.0);
    let target_f = pue_fraction(PUE_TARGET);
    let (t0x, t0y) = at(target_f, R - 14.0);
    let (t1x, t1y) = at(target_f, R + 8.0);
    let (sx, sy) = at(0.0, R);
    let (ex, ey) = at(1.0, R);
    let (px, py) = at(f, R);
    view! {
        <figure class="cm-dial">
            <svg viewBox="0 0 200 120" role="img" aria-label=format!("{label} {pue:.2}")>
                <path d=format!("M{sx} {sy}A{R} {R} 0 0 1 {ex} {ey}") class="cm-dial-track"></path>
                <path d=format!("M{sx} {sy}A{R} {R} 0 0 1 {px} {py}") class="cm-dial-fill"></path>
                <line x1=t0x y1=t0y x2=t1x y2=t1y class="cm-dial-tick"></line>
                <line x1="100" y1="100" x2=nx y2=ny class="cm-dial-needle"></line>
                <circle cx="100" cy="100" r="4" class="cm-dial-hub"></circle>
                <text x=sx y="116" text-anchor="middle" class="cm-dial-n">"1.00"</text>
                <text x=ex y="116" text-anchor="middle" class="cm-dial-n">"1.40"</text>
                <text x=(t0x + t1x) / 2.0 y=t1y - 6.0 text-anchor="middle" class="cm-dial-n">{format!("{PUE_TARGET:.2}")}</text>
            </svg>
            <figcaption>
                <span class="cm-dial-v">{format!("{pue:.2}")}</span>
                " " {label} " "
                <span class="cm-dial-t">{target}</span>
            </figcaption>
        </figure>
    }
}

/* The drawings (`CampusDrawings.tsx`). */

/// Cabinets as small rack glyphs, ten to a glyph; a glyph fills from the bottom to its lit share.
fn rack_count(lit: u32, total: u32, label: String) -> impl IntoView {
    let t = use_t("c-rmh-datacenter");
    const PER_ROW: u32 = 34;
    const GW: u32 = 9;
    const GAP: u32 = 3;
    const GH: u32 = 22;
    let glyphs = total.div_ceil(10);
    let rows = glyphs.div_ceil(PER_ROW);
    let boxes = (0..glyphs)
        .map(|g| {
            let here = lit.saturating_sub(g * 10).min(10);
            let inside = total.saturating_sub(g * 10).min(10);
            let x = (g % PER_ROW) * (GW + GAP);
            let y = (g / PER_ROW) * (GH + GAP);
            let fill = (f64::from(here) / 10.0) * f64::from(GH - 4);
            let outline = |class: &'static str| {
                view! { <rect x=f64::from(x) + 0.5 y=f64::from(y) + 0.5 width=GW - 1 height=GH - 1 class=class></rect> }
            };
            view! {
                <g>
                    {outline("cm-rc-box")}
                    {(inside < 10).then(|| outline("cm-rc-short"))}
                    <rect x=x + 2 y=f64::from(y + GH - 2) - fill width=GW - 4 height=fill class="cm-rc-fill"></rect>
                </g>
            }
        })
        .collect_view();
    view! {
        <figure class="cm-rc">
            <svg
                viewBox=format!("0 0 {} {}", PER_ROW * (GW + GAP) - GAP, rows * (GH + GAP) - GAP)
                role="img"
                aria-label=format!("{label}: {lit} / {total}")
                class="cm-rc-svg"
            >
                {boxes}
            </svg>
            <figcaption>
                <span class="cm-mono cm-rc-n">{format!("{lit} / {total}")}</span>
                " " {label} " · " {t.s("campus-rc-key", "one glyph is ten cabinets")}
            </figcaption>
        </figure>
    }
}

/// A surveyor's scale: a ruled bar with ticks and a pointer standing on the reading.
fn rule_scale(
    at: f64,
    (from, to): (&'static str, &'static str),
    mark: Option<(f64, String)>,
    reading: String,
    hatched: bool,
    label: &'static str,
) -> impl IntoView {
    const W: f64 = 360.0;
    let x = |f: f64| 4.0 + f * (W - 8.0);
    let px = x(at.clamp(0.0, 1.0));
    let fill = if hatched {
        view! { <rect x=x(0.0) y="30" width=x(1.0) - x(0.0) height="12" fill="url(#cm-hatch)"></rect> }.into_any()
    } else {
        view! { <rect x=x(0.0) y="30" width=(px - x(0.0)).max(0.0) height="12" class="cm-rs-fill"></rect> }.into_any()
    };
    let ticks = (0..21u32)
        .map(|i| {
            let tall = if i % 2 == 0 { 8 } else { 4 };
            view! { <path d=format!("M{} 42v{tall}", x(f64::from(i) / 20.0)) class="cm-rs-tick"></path> }
        })
        .collect_view();
    let mark = mark.map(|(at, label)| {
        view! {
            <g>
                <path d=format!("M{} 24V54", x(at)) class="cm-rs-mark"></path>
                <text x=x(at) y="62" text-anchor="middle" class="cm-rs-n">{label}</text>
            </g>
        }
    });
    let anchor = if at > 0.8 {
        "end"
    } else if at < 0.2 {
        "start"
    } else {
        "middle"
    };
    let spoken = format!("{label}: {reading}");
    view! {
        <figure class="cm-rs">
            <svg viewBox="0 0 360 62" role="img" aria-label=spoken class="cm-rs-svg">
                <defs>
                    <pattern id="cm-hatch" width="6" height="6" patternUnits="userSpaceOnUse" patternTransform="rotate(45)">
                        <path d="M0 0V6" class="cm-rs-hatch"></path>
                    </pattern>
                </defs>
                <rect x=x(0.0) y="30" width=x(1.0) - x(0.0) height="12" class="cm-rs-bar"></rect>
                {fill}
                {ticks}
                {mark}
                <path d=format!("M{px} 29l-6-9h12z") class="cm-rs-ptr"></path>
                <text x=px y="14" text-anchor=anchor class="cm-rs-v">{reading}</text>
                <text x=x(0.0) y="62" text-anchor="start" class="cm-rs-n">{from}</text>
                <text x=x(1.0) y="62" text-anchor="end" class="cm-rs-n">{to}</text>
            </svg>
            <figcaption>{label}</figcaption>
        </figure>
    }
}

/// 1.00 on the left, the 1.40 floor on the right, the 1.20 target ticked.
fn pue_scale(pue: f64, label: &'static str) -> impl IntoView {
    let mark = (pue_fraction(PUE_TARGET), format!("{PUE_TARGET:.2}"));
    rule_scale(pue_fraction(pue), ("1.00", "1.40"), Some(mark), format!("{pue:.2}"), false, label)
}

/// The renewable share with a leaf at the reading; a campus on spot grid power is hatched and badged.
fn renewable_scale(share: f64, label: &'static str, grid: &'static str) -> impl IntoView {
    let none = share == 0.0;
    let reading = if none { grid.to_string() } else { format!("{}%", percent(share)) };
    let leaf = if none {
        view! {
            <g>
                <path d="M4 26h24M8 26V14l8-8 8 8v12M12 26v-8h8v8"></path>
                <path d="M3 30L29 4"></path>
            </g>
        }
        .into_any()
    } else {
        view! {
            <g>
                <path d="M6 26C6 14 14 6 27 5c0 13-8 21-19 21z"></path>
                <path d="M6 26C12 18 17 14 22 11"></path>
            </g>
        }
        .into_any()
    };
    view! {
        <div class="cm-ren" data-grid=none.then_some("true")>
            {rule_scale(share, ("0", "100%"), None, reading, none, label)}
            <svg viewBox="0 0 32 32" class="cm-leaf" aria-hidden="true">{leaf}</svg>
        </div>
    }
}

/// A dimension line with its figure over it.
fn dim(x1: u32, x2: u32, y: u32, text: &'static str) -> impl IntoView {
    view! {
        <g class="cm-m-dim">
            <path d=format!("M{x1} {y}H{x2}M{x1} {}v8M{x2} {}v8", y - 4, y - 4)></path>
            <text x=f64::from(x1 + x2) / 2.0 y=y - 5 text-anchor="middle">{text}</text>
        </g>
    }
}

fn arrow(x: f64, y: f64, dx: f64, dy: f64) -> impl IntoView {
    let a = dy.atan2(dx);
    let hx = |r: f64| x + dx + (a + r).cos() * -7.0;
    let hy = |r: f64| y + dy + (a + r).sin() * -7.0;
    let d = format!("M{x} {y}l{dx} {dy}M{} {}L{} {}L{} {}", hx(0.45), hy(0.45), x + dx, y + dy, hx(-0.45), hy(-0.45));
    view! { <path class="m-f" d=d></path> }
}

fn line(d: String, class: &'static str) -> impl IntoView {
    view! { <path d=d class=class></path> }
}

fn rect(x: u32, y: u32, width: u32, height: u32, class: &'static str) -> impl IntoView {
    view! { <rect x=x y=y width=width height=height class=class></rect> }
}

fn word(x: u32, y: u32, class: &'static str, middle: bool, text: &'static str) -> impl IntoView {
    view! { <text x=x y=y text-anchor=middle.then_some("middle") class=class>{text}</text> }
}

/// A 200 x 160 drawing of how the campus is cooled, with its parts named and one dimension.
fn motif(kind: &'static str) -> impl IntoView {
    let t = use_t("c-rmh-datacenter");
    let supply = t.s("cm-m-supply", "SUPPLY");
    let back = t.s("cm-m-return", "RETURN");
    let alt = match kind {
        "rdhx" => t.s("cm-m-alt-rdhx", "Drawing of a rack with a rear-door heat exchanger"),
        "free" => t.s("cm-m-alt-free", "Drawing of a hall cooled by outside air"),
        "dlc" => t.s("cm-m-alt-dlc", "Drawing of cold plates on a supply and return manifold"),
        "adiabatic" => t.s("cm-m-alt-adiabatic", "Drawing of a spray and wetted pad cooling the air stream"),
        "evaporative" => t.s("cm-m-alt-evaporative", "Drawing of an evaporative cooling tower"),
        _ => t.s("cm-m-alt-chilled", "Drawing of a chiller loop to an air handler"),
    };
    let body = match kind {
        "rdhx" => view! {
            <g>
                {rect(52, 22, 60, 112, "m-s")}
                {(0..14u32).map(|i| line(format!("M58 {}H106", 30.0 + f64::from(i) * 7.6), "m-f")).collect_view()}
                {line("M116 22L150 34V122L116 134Z".into(), "m-s")}
                {(0..11u32)
                    .map(|i| line(format!("M118 {}L148 {}", 30.0 + f64::from(i) * 8.4, 40.0 + f64::from(i) * 7.6), "m-f"))
                    .collect_view()}
                {line("M154 36H176".into(), "m-s")}
                {line("M154 120H176".into(), "m-s m-r")}
                {arrow(24.0, 60.0, 24.0, 0.0)}
                {arrow(24.0, 96.0, 24.0, 0.0)}
                {word(178, 32, "m-t m-t-s", false, supply)}
                {word(178, 126, "m-t", false, back)}
                {word(116, 150, "m-t", false, t.s("cm-m-rdhx", "DOOR COIL"))}
                {dim(52, 112, 150, "42U")}
            </g>
        }
        .into_any(),
        "free" => view! {
            <g>
                {line("M40 130V48L100 22L160 48V130Z".into(), "m-s")}
                {(0..7u32).map(|i| line(format!("M40 {}l14 -6", 56 + i * 10), "m-f")).collect_view()}
                {rect(74, 78, 52, 38, "m-s")}
                {(0..4u32).map(|i| line(format!("M80 {}H120", 86 + i * 8), "m-f")).collect_view()}
                {line("M92 22V8h16V22".into(), "m-s")}
                {arrow(2.0, 70.0, 32.0, 0.0)}
                {arrow(2.0, 104.0, 32.0, 0.0)}
                {arrow(100.0, 6.0, 0.0, -2.0)}
                {word(2, 62, "m-t", false, t.s("cm-m-air-in-v2", "AIR IN"))}
                {word(114, 12, "m-t", false, t.s("cm-m-exhaust", "EXHAUST"))}
                {dim(40, 160, 148, t.s("cm-m-free-dim", "NO COMPRESSOR"))}
            </g>
        }
        .into_any(),
        "dlc" => view! {
            <g>
                {line("M16 30H184".into(), "m-s")}
                {line("M16 130H184".into(), "m-s m-r")}
                {[44u32, 100, 156]
                    .map(|x| {
                        view! {
                            <g>
                                {line(format!("M{x} 30V64M{} 130V96", x + 8), "m-f")}
                                {rect(x - 22, 64, 44, 32, "m-s")}
                                {rect(x - 10, 72, 20, 16, "m-f")}
                                {line(format!("M{} 80h-5M{} 80h5", x - 22, x + 22), "m-f")}
                            </g>
                        }
                    })
                    .into_iter()
                    .collect_view()}
                {arrow(30.0, 22.0, 20.0, 0.0)}
                {arrow(170.0, 138.0, -20.0, 0.0)}
                {word(16, 20, "m-t m-t-s", false, supply)}
                {word(16, 148, "m-t", false, back)}
                {word(100, 116, "m-t", true, t.s("cm-m-coldplate", "COLD PLATE"))}
            </g>
        }
        .into_any(),
        "adiabatic" => view! {
            <g>
                {line("M16 44H184M16 116H184".into(), "m-s")}
                {line("M70 44V116".into(), "m-s")}
                {line("M70 52l14 8-14 8 14 8-14 8 14 8-14 8".into(), "m-f")}
                {[56u32, 72, 88, 104]
                    .map(|y| {
                        view! {
                            <g>
                                <circle cx="46" cy=y r="2" class="m-s"></circle>
                                {line(format!("M46 {y}l16 -5M46 {y}l17 0M46 {y}l16 5"), "m-f")}
                            </g>
                        }
                    })
                    .into_iter()
                    .collect_view()}
                {arrow(8.0, 80.0, 28.0, 0.0)}
                {arrow(140.0, 80.0, 34.0, 0.0)}
                {line("M96 52V108".into(), "m-f m-r")}
                {word(46, 36, "m-t", true, t.s("cm-m-spray", "SPRAY"))}
                {word(84, 130, "m-t", false, t.s("cm-m-pad", "WETTED PAD"))}
                {dim(70, 184, 154, t.s("cm-m-adiabatic-dim", "AIR DROPS 8 K"))}
            </g>
        }
        .into_any(),
        "evaporative" => view! {
            <g>
                {line("M52 40H148L158 118H42Z".into(), "m-s")}
                {(0..7u32)
                    .map(|i| {
                        let y = 52 + i * 10;
                        let d = f64::from((y - 40) * 10) / 78.0;
                        line(format!("M{} {y}H{}", 52.0 - d, 148.0 + d), "m-f")
                    })
                    .collect_view()}
                <circle cx="100" cy="22" r="14" class="m-s"></circle>
                {line("M100 22l10-7M100 22l-10-7M100 22v12".into(), "m-f")}
                {line("M42 122q10-8 20 0t20 0t20 0t20 0t20 0t16 0".into(), "m-s")}
                {line("M60 46v8M90 46v8M120 46v8".into(), "m-f")}
                {arrow(170.0, 90.0, -12.0, -50.0)}
                {word(162, 40, "m-t", false, t.s("cm-m-fan", "FAN"))}
                {word(2, 86, "m-t", false, t.s("cm-m-fill", "FILL"))}
                {word(2, 138, "m-t", false, t.s("cm-m-basin", "BASIN"))}
            </g>
        }
        .into_any(),
        _ => view! {
            <g>
                {rect(16, 52, 56, 56, "m-s")}
                {rect(128, 52, 56, 56, "m-s")}
                <circle cx="44" cy="80" r="14" class="m-f"></circle>
                {line("M122 60H190M122 100H190".into(), "m-f")}
                {line("M72 62H92M108 62H128".into(), "m-s")}
                {line("M72 98H128".into(), "m-s m-r")}
                <circle cx="100" cy="62" r="8" class="m-s"></circle>
                {line("M96 57L106 62L96 67Z".into(), "m-f")}
                {arrow(80.0, 98.0, -4.0, 0.0)}
                {word(100, 46, "m-t m-t-s", true, supply)}
                {word(100, 118, "m-t", true, back)}
                {word(16, 128, "m-t", false, t.s("cm-m-chiller", "CHILLER"))}
                {word(128, 128, "m-t", false, t.s("cm-m-crah", "CRAH"))}
            </g>
        }
        .into_any(),
    };
    view! {
        <svg class="cm-motif" viewBox="0 0 200 160" role="img" aria-label=alt>
            {body}
        </svg>
    }
}

fn row(key: &'static str, value: impl IntoView + 'static, mono: bool) -> impl IntoView {
    view! {
        <div>
            <dt>{key}</dt>
            <dd class=mono.then_some("cm-mono")>{value.into_view()}</dd>
        </div>
    }
}

fn stat(key: &'static str, value: String) -> impl IntoView {
    view! {
        <div>
            <dt>{key}</dt>
            <dd>{value}</dd>
        </div>
    }
}

fn section(n: u32, title: &'static str, body: impl IntoView + 'static) -> impl IntoView {
    let (id, labelled) = (format!("cm-s{n}"), format!("cm-s{n}"));
    view! {
        <section class="cm-sec" aria-labelledby=labelled>
            <h2 id=id class="cm-h2">
                <span class="cm-n">{n}</span>
                " " {title}
            </h2>
            {body.into_view()}
        </section>
    }
}

fn pager(i: usize, label: &'static str, class: &'static str) -> impl IntoView {
    view! {
        <a href=campus_href(CAMPUSES[i].id) class=class>
            <span class="dc-label cm-kicker">{label}</span>
            <span class="cm-pager-name">{names()[i]}</span>
        </a>
    }
}

fn page(i: usize) -> AnyView {
    let t = use_t("c-rmh-datacenter");
    let c = &CAMPUSES[i];
    let names = names();
    let name = names[i];
    let count = CAMPUSES.len();
    let (prev, next) = ((i + count - 1) % count, (i + 1) % count);
    let layout = racks(c);
    let pct = percent(c.committed);
    let hall_label = t
        .with(
            "fac-hall-label",
            "{{code}}: a hall {{length}} m long, {{width}} m across and {{height}} m to the roof.",
            &[("code", &c.code), ("length", &c.hall.length), ("width", &c.hall.width), ("height", &c.hall.height)],
        )
        .into_owned();
    let stretch = code_stretch(&c.hall);
    let facilities = format!("{ROOT}/facilities");
    let on_facilities = current(&campus_href(c.id), &facilities);
    let mut latency: Vec<(usize, u32)> = (0..count).filter_map(|x| Some((x, rtt(i, x)?))).collect();
    latency.sort_by_key(|&(_, ms)| ms);
    let latency = latency
        .into_iter()
        .map(|(x, ms)| {
            let other = &CAMPUSES[x];
            let width = (f64::from(ms) / 330.0 * 100.0).min(100.0);
            view! {
                <li style=format!("--cm-c:{}", accent(other.id))>
                    <a href=campus_href(other.id) class="cm-lat-row">
                        <span class="cm-mono cm-lat-code">{other.code}</span>
                        <span class="cm-lat-name">{names[x]}</span>
                        <span class="cm-lat-bar" data-dc-light="" aria-hidden="true">
                            <span class="dc-fill" style=format!("inline-size:{width}%;--n:20")></span>
                        </span>
                        <span class="cm-mono cm-lat-ms">{t.with("campus-ms", "{{ms}} ms", &[("ms", &ms)])}</span>
                    </a>
                </li>
            }
        })
        .collect_view();
    let supply = supply_label(c.supply);
    let supply = if c.renewable == 0.0 {
        view! {
            <span class="cm-grid-badge">{supply} " · " {t.s("campus-grid-badge", "not renewable")}</span>
        }
        .into_any()
    } else {
        supply.into_any()
    };
    let heat = (c.heat_export_gwh > 0).then(|| {
        view! {
            <p class="cm-heat">
                <svg viewBox="0 0 48 24" aria-hidden="true">
                    <path d="M2 12H40M40 12l-9-8M40 12l-9 8"></path>
                </svg>
                {t.with("campus-heat-export", "{{gwh}} GWh of heat exported into the district loop last year", &[("gwh", &c.heat_export_gwh)])}
            </p>
        }
    });
    let floor = view! {
        <p class="cm-body">{floors()[i]}</p>
        <dl class="cm-spec">
            {row(t.s("campus-opened", "Opened"), c.opened, true)}
            {row(t.s("spec-tier", "Design standard"), c.tier, false)}
            {row(t.s("campus-landbank", "Land banked"), format!("{} MW", c.land_bank_mw), true)}
            {row(t.s("spec-certs", "Attestations"), c.certs, false)}
            {row(t.s("spec-access", "Access"), t.s("spec-access-value", "Five layers, mantrap, biometric at the cage, escorted remote hands 24/7"), false)}
        </dl>
        {rack_count(layout.lit, layout.total, t.with("campus-rc-label", "Cabinets committed, {{pct}}%", &[("pct", &pct)]).into_owned())}
    };
    let power = view! {
        <dl class="cm-spec">
            {row(t.s("campus-supply", "Power supply"), supply, false)}
            {row(t.s("campus-wue", "WUE (TTM)"), format!("{:.2} L/kWh", c.wue), true)}
        </dl>
        {renewable_scale(c.renewable, t.s("campus-renewable", "Renewable share"), t.s("campus-grid-word", "GRID"))}
        {pue_scale(c.pue, t.s("campus-efficiency", "Efficiency against a 1.40 floor"))}
        {heat}
    };
    let cooling = view! {
        <div class="cm-cool">
            {motif(c.cooling)}
            <div>
                <p class="cm-cool-name">{cooling_label(c.cooling)}</p>
                <p class="cm-body">{cooling_lines()[i]}</p>
            </div>
        </div>
    };
    let carriers = view! {
        <p class="cm-body">
            {t.with("campus-carriers-line", "{{n}} carriers bring fibre into the meet-me room. The model shows one line for each.", &[("n", &c.carriers)])}
        </p>
    };
    let lat = view! {
        <p class="cm-body">{t.s("campus-latency-lede", "Median round trip over the backbone, from the 90-day sample on the Network page.")}</p>
        <ol class="cm-latency">{latency}</ol>
    };
    let readout = t
        .with(
            "campus-readout",
            "{{lit}} of {{total}} cabinets lit, {{pct}}% committed · {{carriers}} fibre entries",
            &[("lit", &layout.lit), ("total", &layout.total), ("pct", &pct), ("carriers", &c.carriers)],
        )
        .into_owned();
    let target = if c.pue > PUE_TARGET {
        t.s("campus-pue-over", "Above the 1.20 target, and published anyway")
    } else {
        t.s("campus-pue-under", "Inside the 1.20 target")
    };
    view! {
        <div class="cm-page" style=format!("--dcp-accent:{}", accent(c.id))>
            <div class="cm-left">
                <div class="cm-left-in">
                    {hall_model(c, hall_label)}
                    <p class="cm-readout cm-mono">{readout}</p>
                    {dial(c.pue, t.s("spec-pue", "PUE (TTM)"), target)}
                </div>
            </div>
            <div class="cm-right">
                <header class="cm-head">
                    {panel_head("campus", Some(c.code))}
                    <p class="dc-label cm-kicker">
                        <a
                            href=facilities
                            class=if on_facilities { "cm-link active" } else { "cm-link" }
                            aria-current=on_facilities.then_some("page")
                            data-status=on_facilities.then_some("active")
                        >
                            {t.s("fac-title", "Facilities")}
                        </a>
                        " · " {c.region}
                    </p>
                    <h1 class="cm-code" style=format!("font-stretch:{stretch}%;--cm-s:{}", f64::from(stretch) / 100.0)>{c.code}</h1>
                    <p class="cm-name">{name}</p>
                    <p class="cm-lede">{descriptions()[i]}</p>
                    <dl class="cm-stats">
                        {stat(t.s("fac-stat-power", "Contracted"), format!("{} MW", c.megawatts))}
                        {stat(t.s("fac-stat-halls", "Halls"), c.halls.to_string())}
                        {stat(t.s("spec-pue", "PUE (TTM)"), format!("{:.2}", c.pue))}
                        {stat(t.s("campus-stat-carriers", "Carriers"), c.carriers.to_string())}
                    </dl>
                </header>
                {section(1, t.s("campus-d1", "Floor"), floor)}
                {section(2, t.s("campus-d2", "Power"), power)}
                {section(3, t.s("spec-cooling", "Cooling"), cooling)}
                {section(4, t.s("campus-d4", "Carriers"), carriers)}
                {section(5, t.s("net-s1-kicker", "Latency"), lat)}
                <nav class="cm-pager" aria-label=t.s("campus-pager-label", "Other campuses")>
                    {pager(prev, t.s("campus-prev", "Previous campus"), "cm-pager-link")}
                    {pager(next, t.s("campus-next", "Next campus"), "cm-pager-link is-next")}
                </nav>
                <section class="cm-cta" aria-labelledby="cm-cta-h">
                    <h2 id="cm-cta-h" class="cm-h2">
                        {t.with("campus-cta-heading", "Walk {{name}} before you sign for it", &[("name", &name)])}
                    </h2>
                    <p class="cm-body">
                        {t.s("fac-cta-body", "Tours run on weekday mornings at every campus, escorted by the engineer who runs that floor rather than by a salesperson.")}
                    </p>
                    <div class="cm-actions">
                        <a href=desk_href("Site tour") class="cm-btn-link is-solid">{t.s("book-a-tour", "Book a tour")}</a>
                        <a href=format!("{ROOT}/contact") class="cm-btn-link">{t.s("request-capacity", "Request capacity")}</a>
                    </div>
                </section>
            </div>
        </div>
    }
    .into_any()
}
