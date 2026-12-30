//! The frame every chart is in (`ui/charts/ChartFrame.tsx`): the card, the legend, the drawing in three geometries
//! (CSS shows one) with its crosshair, zoom and pan, and the native table. The drawing is in the server's HTML.
//!
//! [`frame`] is the card, [`plot`] the drawing; [`y_axis`], [`x_axis`], [`empty_note`], [`swatch`], [`legend`] and
//! [`table`] are the pieces inside them.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use leptos::prelude::*;
use site_ui::i18n::use_t;
use site_ui::icons::{Icon, icon};

pub use super::geometry::{GEOMETRIES, Geometry};
use super::geometry::{ZOOM_STEP, zoom_view};

/// The part of the x axis on show. None is all of it.
pub type Window = Option<(f64, f64)>;

/// A height in plot pixels, which each geometry has its own of.
pub type Height = Box<dyn Fn(&Geometry) -> f64>;
/// A series in the key: label, colour, dash, width.
pub type Key = (String, &'static str, Option<&'static str>, f64);

/// One line of the crosshair's readout.
pub struct Row {
    pub name: String,
    pub color: &'static str,
    pub dash: Option<&'static str>,
    pub text: String,
    /// Where the series' dot goes at this stop.
    pub y: Option<Height>,
}

pub type StopX = Arc<dyn Fn(&Geometry, usize, Window) -> f64 + Send + Sync>;
pub type StopAt = Arc<dyn Fn(usize) -> (String, Vec<Row>) + Send + Sync>;
/// What is drawn inside the `<svg>`: the geometry, the id of its clip path, the window.
pub type Draw = Arc<dyn Fn(&'static Geometry, &str, Window) -> AnyView + Send + Sync>;

/// What the crosshair can land on: `count` stops.
#[derive(Clone)]
pub struct Probe {
    pub count: usize,
    /// The stop shown when the plot gets keyboard focus; the last when None.
    pub initial: Option<usize>,
    pub x: StopX,
    pub at: StopAt,
}

pub struct Plot {
    /// The drawing's accessible name.
    pub summary: String,
    /// What the keyboard does on it.
    pub hint: String,
    pub probe: Option<Probe>,
    /// The whole x axis, when it can zoom and pan.
    pub domain: Option<(f64, f64)>,
    /// The zoomed window. The caller keeps it so a toggle does not lose it.
    pub zoom: RwSignal<Window>,
    pub draw: Draw,
}

/// A short stroke of the series colour with its dash.
pub fn swatch(color: &'static str, dash: Option<&'static str>, width: f64, dim: bool) -> impl IntoView {
    view! {
        <svg
            width="22"
            height="8"
            viewBox="0 0 22 8"
            aria-hidden="true"
            focusable="false"
            class="shrink-0"
            opacity=if dim { "0.45" } else { "1" }
        >
            <line
                x1="1"
                x2="21"
                y1="4"
                y2="4"
                stroke=color
                stroke-width=width.to_string()
                stroke-dasharray=dash
                stroke-linecap="butt"
            ></line>
        </svg>
    }
}

/// The wave mark's key.
pub fn wave_key(label: &'static str) -> impl IntoView {
    view! {
        <span class="medapp-legend__item">
            <svg width="22" height="8" viewBox="0 0 22 8" aria-hidden="true" focusable="false" class="shrink-0">
                <line x1="11" x2="11" y1="0" y2="8" stroke="var(--app-text-muted)" stroke-width="1"></line>
            </svg>
            <span>{label}</span>
        </span>
    }
}

/// Colour key above the plot, for two or more series.
pub fn legend(items: Vec<Key>) -> Option<AnyView> {
    (items.len() > 1).then(|| {
        view! {
            <ul class="medapp-legend">
                {items
                    .into_iter()
                    .map(|(label, color, dash, width)| {
                        view! {
                            <li class="medapp-legend__item">
                                {swatch(color, dash, width, false)} <span>{label}</span>
                            </li>
                        }
                    })
                    .collect_view()}
            </ul>
        }
        .into_any()
    })
}

/// The card: caption, legend, drawing, table.
pub fn frame(
    title: String,
    unit: &str,
    sources: &str,
    legend: Option<AnyView>,
    table: AnyView,
    plot: AnyView,
) -> AnyView {
    let sub = format!("{unit} \u{b7} {sources}");
    view! {
        <figure class="medapp-chart">
            <figcaption>
                <span class="medapp-chart__title">{title}</span>
                <span class="medapp-chart__sub">{sub}</span>
            </figcaption>
            {legend.map(|legend| view! { <div class="medapp-chart__legend">{legend}</div> })}
            // The time axis reads left to right in every language.
            <div dir="ltr" class="medapp-chart__plot">
                {plot}
            </div>
            <details class="medapp-chart__details">
                <summary>{use_t("medschools").s("chart-show-data", "Show data")}</summary>
                {table}
            </details>
        </figure>
    }
    .into_any()
}

/// The text alternative: every number the drawing shows.
pub fn table(head: Vec<String>, rows: Vec<Vec<String>>) -> AnyView {
    view! {
        <table class="medapp-table medapp-table--chart">
            <thead>
                <tr>{head.into_iter().map(|h| view! { <th scope="col">{h}</th> }).collect_view()}</tr>
            </thead>
            <tbody>
                {rows
                    .into_iter()
                    .map(|row| view! { <tr>{row.into_iter().map(|c| view! { <td>{c}</td> }).collect_view()}</tr> })
                    .collect_view()}
            </tbody>
        </table>
    }
    .into_any()
}

/// The plot rectangle as a clip.
pub fn clip(id: &str, g: &Geometry) -> impl IntoView + use<> {
    view! {
        <defs>
            <clipPath id=id.to_owned()>
                <rect
                    x=(g.left - 2.0).to_string()
                    y=(g.top - 2.0).to_string()
                    width=(g.right - g.left + 4.0).to_string()
                    height=(g.bottom - g.top + 4.0).to_string()
                ></rect>
            </clipPath>
        </defs>
    }
}

pub fn y_axis(ticks: Vec<(String, f64)>, g: &Geometry) -> impl IntoView + use<> {
    let g = *g;
    view! {
        <g>
            {ticks
                .into_iter()
                .map(|(label, y)| {
                    view! {
                        <g>
                            <line
                                x1=g.left.to_string()
                                x2=g.right.to_string()
                                y1=y.to_string()
                                y2=y.to_string()
                                stroke="var(--app-border)"
                                stroke-width="1"
                            ></line>
                            <text
                                x=(g.left - 6.0).to_string()
                                y=y.to_string()
                                dy="0.32em"
                                text-anchor="end"
                                font-size=g.font.to_string()
                                fill="var(--app-text-muted)"
                            >
                                {label}
                            </text>
                        </g>
                    }
                })
                .collect_view()}
        </g>
    }
}

pub fn x_axis(ticks: Vec<(f64, String)>, g: &Geometry) -> impl IntoView + use<> {
    let g = *g;
    view! {
        <g>
            {ticks
                .into_iter()
                .map(|(x, label)| {
                    // Labels near an edge hang inward.
                    let anchor = if x - g.left < 18.0 {
                        "start"
                    } else if g.right - x < 18.0 {
                        "end"
                    } else {
                        "middle"
                    };
                    view! {
                        <text
                            x=x.to_string()
                            y=(g.bottom + 17.0).to_string()
                            text-anchor=anchor
                            font-size=g.font.to_string()
                            fill="var(--app-text-muted)"
                        >
                            {label}
                        </text>
                    }
                })
                .collect_view()}
        </g>
    }
}

pub fn empty_note(text: &'static str, g: &Geometry) -> impl IntoView + use<> {
    view! {
        <text
            x=((g.left + g.right) / 2.0).to_string()
            y=((g.top + g.bottom) / 2.0).to_string()
            text-anchor="middle"
            dy="0.32em"
            font-size=g.font.to_string()
            fill="var(--app-text-muted)"
        >
            {text}
        </text>
    }
}

/// The 1px tick at a wave day, rising from the x axis.
pub fn wave_tick(x: f64, g: &Geometry) -> impl IntoView + use<> {
    view! {
        <line
            x1=x.to_string()
            x2=x.to_string()
            y1=g.bottom.to_string()
            y2=(g.bottom - 8.0).to_string()
            stroke="var(--app-text-muted)"
            stroke-width="1"
            fill="none"
            data-wave=""
        ></line>
    }
}

static IDS: AtomicUsize = AtomicUsize::new(0);

/// The drawing in every geometry, with the zoom buttons over it.
pub fn plot(plot: Plot) -> AnyView {
    let t = use_t("medschools");
    let Plot { summary, mut hint, probe, domain, zoom, draw } = plot;
    let uid = IDS.fetch_add(1, Ordering::Relaxed);
    // The buttons are only of use where script runs.
    let client = RwSignal::new(false);
    Effect::new(move || client.set(true));
    // A changed domain keeps the zoomed range where it still fits.
    let window = move || domain.and_then(|full| zoom_view(zoom.get(), full, 1.0, 0.5));
    if domain.is_some() {
        hint.push(' ');
        hint.push_str(t.s("chart-zoom-hint", "Plus and minus zoom; zero shows the whole cycle."));
    }
    let buttons = domain.map(|full| {
        let by = move |factor: f64| zoom.update(|z| *z = zoom_view(*z, full, factor, 0.5));
        let button = move |label: &'static str, mark: Icon, off: bool, act: Box<dyn Fn() + Send + Sync>| {
            view! {
                <button
                    type="button"
                    class="medapp-zoom__btn"
                    aria-label=label
                    title=label
                    disabled=move || off && window().is_none()
                    on:click=move |_| act()
                >
                    {icon(mark, "size-4")}
                </button>
            }
        };
        move || {
            client.get().then(|| {
                view! {
                    <div class="medapp-zoom" role="group" aria-label=t.s("chart-zoom-label", "Zoom")>
                        {button(t.s("chart-zoom-in", "Zoom in"), Icon::ZoomIn, false, Box::new(move || by(ZOOM_STEP)))}
                        {button(
                            t.s("chart-zoom-out", "Zoom out"),
                            Icon::ZoomOut,
                            true,
                            Box::new(move || by(1.0 / ZOOM_STEP)),
                        )}
                        {button(
                            t.s("chart-zoom-reset", "Show the whole cycle"),
                            Icon::RotateCcw,
                            true,
                            Box::new(move || zoom.set(None)),
                        )}
                    </div>
                }
            })
        }
    });
    let drawings = GEOMETRIES
        .iter()
        .map(|g| {
            drawing(
                g,
                format!("medchart{uid}-{}", g.id),
                summary.clone(),
                hint.clone(),
                probe.clone(),
                domain,
                zoom,
                draw.clone(),
            )
        })
        .collect_view();
    view! {
        {buttons}
        {drawings}
    }
    .into_any()
}

#[allow(clippy::too_many_arguments)]
fn drawing(
    g: &'static Geometry,
    id: String,
    summary: String,
    hint: String,
    probe: Option<Probe>,
    domain: Option<(f64, f64)>,
    zoom: RwSignal<Window>,
    draw: Draw,
) -> impl IntoView {
    let active = RwSignal::new(None::<usize>);
    let by_key = RwSignal::new(false);
    let wrap = NodeRef::<leptos::html::Div>::new();
    let window = move || domain.and_then(|full| zoom_view(zoom.get(), full, 1.0, 0.5));
    let zoom_by = move |factor: f64, anchor: f64| {
        if let Some(full) = domain {
            zoom.update(|z| *z = zoom_view(*z, full, factor, anchor));
        }
    };
    let probed = probe.is_some();
    let count = probe.as_ref().map_or(0, |p| p.count);
    let first = probe.as_ref().and_then(|p| p.initial).unwrap_or(count.saturating_sub(1));
    let readout = probe.clone();
    let cross = probe.clone();
    let stop = move || active.get().filter(|i| *i < count);
    let hint_id = format!("{id}-hint");
    let clip_id = id;

    #[cfg(feature = "hydrate")]
    let pointers = pointer::handlers(g, wrap, active, by_key, probe.clone(), domain, zoom);
    let keys = move |e: leptos::ev::KeyboardEvent| {
        if !probed || count == 0 {
            return;
        }
        let at = active.get_untracked().unwrap_or(first);
        let next = match e.key().as_str() {
            "ArrowRight" | "ArrowUp" => (at + 1).min(count - 1),
            "ArrowLeft" | "ArrowDown" => at.saturating_sub(1),
            "Home" => 0,
            "End" => count - 1,
            "PageUp" => (at + 7).min(count - 1),
            "PageDown" => at.saturating_sub(7),
            "Escape" => return active.set(None),
            "+" | "=" if domain.is_some() => {
                e.prevent_default();
                return zoom_by(ZOOM_STEP, 0.5);
            }
            "-" | "_" if domain.is_some() => {
                e.prevent_default();
                return zoom_by(1.0 / ZOOM_STEP, 0.5);
            }
            "0" if domain.is_some() => {
                e.prevent_default();
                return zoom.set(None);
            }
            _ => return,
        };
        e.prevent_default();
        by_key.set(true);
        active.set(Some(next));
    };
    let body = {
        let clip_id = clip_id.clone();
        move || draw(g, &clip_id, window())
    };
    let crosshair = move || {
        let probe = cross.as_ref()?;
        let i = stop()?;
        let x = (probe.x)(g, i, window());
        let (_, rows) = (probe.at)(i);
        Some(view! {
            <g pointer-events="none">
                <line
                    x1=x.to_string()
                    x2=x.to_string()
                    y1=g.top.to_string()
                    y2=g.bottom.to_string()
                    stroke="var(--app-text-muted)"
                    stroke-width="1"
                ></line>
                {rows
                    .into_iter()
                    .filter_map(|row| {
                        let y = (row.y?)(g);
                        Some(
                            view! {
                                <circle
                                    cx=x.to_string()
                                    cy=y.to_string()
                                    r="4"
                                    fill=row.color
                                    stroke="var(--app-surface)"
                                    stroke-width="2"
                                ></circle>
                            },
                        )
                    })
                    .collect_view()}
            </g>
        })
    };
    let tip = move || {
        let probe = readout.as_ref()?;
        let i = stop()?;
        let (label, rows) = (probe.at)(i);
        // Past the middle the readout sits on the other side of the line, so it stays in the card.
        let at = (probe.x)(g, i, window()) / g.w * 100.0;
        let side = if at > 50.0 {
            format!("right: calc({}% + 12px)", 100.0 - at)
        } else {
            format!("left: calc({at}% + 12px)")
        };
        let style = format!("top: {}%; {side}", g.top / g.h * 100.0);
        Some(view! {
            <div role=move || by_key.get().then_some("status") class="medapp-tip" style=style>
                <div class="medapp-tip__label">{label}</div>
                <ul class="medapp-tip__rows">
                    {rows
                        .into_iter()
                        .map(|row| {
                            view! {
                                <li class="medapp-tip__row">
                                    {swatch(row.color, row.dash, 2.0, false)} <span class="me-auto">{row.name}</span>
                                    <span class="medapp-tip__value">{row.text}</span>
                                </li>
                            }
                        })
                        .collect_view()}
                </ul>
            </div>
        })
    };
    let class = move || {
        let zoomed = if window().is_some() { " medapp-plot--zoomed" } else { "" };
        format!("{} relative touch-pan-y medapp-plot{zoomed}", g.shown)
    };
    let node = view! {
        <div
            node_ref=wrap
            role=probed.then_some("group")
            aria-label=probed.then(|| summary.clone())
            aria-describedby=probed.then(|| hint_id.clone())
            tabindex=probed.then_some("0")
            class=class
            on:focus=move |_| {
                if probed && count > 0 && active.get_untracked().is_none() {
                    active.set(Some(first));
                }
            }
            on:blur=move |_| active.set(None)
            on:keydown=keys
        >
            <svg
                viewBox=format!("0 0 {} {}", g.w, g.h)
                class="block h-auto w-full"
                role=(!probed).then_some("img")
                aria-label=(!probed).then(|| summary.clone())
                aria-hidden=probed.then_some("true")
                focusable="false"
            >
                {body}
                {crosshair}
            </svg>
            {probed.then(|| view! { <span id=hint_id.clone() class="sr-only">{hint}</span> })}
            {tip}
        </div>
    };
    #[cfg(feature = "hydrate")]
    pointers.attach();
    node
}

/// The pointer: it moves the crosshair; a mouse drag or two fingers pan and pinch a zoomed axis; ctrl or cmd with the
/// wheel zooms.
#[cfg(feature = "hydrate")]
mod pointer {
    use std::collections::HashMap;

    use wasm_bindgen::JsCast;

    use super::super::geometry::{nearest, pan_view};
    use super::*;

    #[derive(Default)]
    struct State {
        /// Pointers down on the plot: where, and whether a mouse.
        down: HashMap<i32, (f64, bool)>,
        /// The gesture under way: the spread of two fingers, the middle, whether it has panned.
        gesture: Option<(f64, f64, bool)>,
    }

    pub struct Handlers {
        g: &'static Geometry,
        wrap: NodeRef<leptos::html::Div>,
        active: RwSignal<Option<usize>>,
        by_key: RwSignal<bool>,
        probe: Option<Probe>,
        domain: Option<(f64, f64)>,
        zoom: RwSignal<Window>,
    }

    pub fn handlers(
        g: &'static Geometry,
        wrap: NodeRef<leptos::html::Div>,
        active: RwSignal<Option<usize>>,
        by_key: RwSignal<bool>,
        probe: Option<Probe>,
        domain: Option<(f64, f64)>,
        zoom: RwSignal<Window>,
    ) -> Handlers {
        Handlers { g, wrap, active, by_key, probe, domain, zoom }
    }

    impl Handlers {
        pub fn attach(self) {
            let Handlers { g, wrap, active, by_key, probe, domain, zoom } = self;
            let held = StoredValue::new_local(Vec::new());
            Effect::new(move || {
                let Some(el) = wrap.get() else { return };
                let el: web_sys::Element = el.into();
                let state = std::rc::Rc::new(std::cell::RefCell::new(State::default()));
                let window = move || domain.and_then(|full| zoom_view(zoom.get_untracked(), full, 1.0, 0.5));
                let rect = {
                    let el = el.clone();
                    move || {
                        let r = el.get_bounding_client_rect();
                        (r.left(), r.width())
                    }
                };
                // A client x as a fraction of the plot area, and the plot's width in pixels.
                let fraction = {
                    let rect = rect.clone();
                    move |client: f64| {
                        let (left, width) = rect();
                        if width == 0.0 {
                            return 0.5;
                        }
                        (((client - left) / width * g.w - g.left) / (g.right - g.left)).clamp(0.0, 1.0)
                    }
                };
                let plot_width = {
                    let rect = rect.clone();
                    move || (rect().1 * (g.right - g.left) / g.w).max(1.0)
                };
                let zoom_by = move |factor: f64, anchor: f64| {
                    if let Some(full) = domain {
                        zoom.update(|z| *z = zoom_view(*z, full, factor, anchor));
                    }
                };
                let pan_by = move |by: f64| {
                    if let Some(full) = domain {
                        zoom.set(pan_view(window(), full, by));
                    }
                };
                let pick = {
                    let probe = probe.clone();
                    let rect = rect.clone();
                    move |client: f64| {
                        let Some(probe) = &probe else { return };
                        let (left, width) = rect();
                        if width == 0.0 {
                            return;
                        }
                        let at = (client - left) / width * g.w;
                        let view = window();
                        if let Some(i) = nearest((0..probe.count).map(|i| (probe.x)(g, i, view)), at) {
                            by_key.set(false);
                            active.set(Some(i));
                        }
                    }
                };
                let on = |name: &'static str, act: Box<dyn Fn(web_sys::Event)>| {
                    let listener = site_ui::browser::dom::on(&el, name, act);
                    held.update_value(|held| held.push(listener));
                };
                {
                    let (state, pick, el) = (state.clone(), pick.clone(), el.clone());
                    on(
                        "pointerdown",
                        Box::new(move |e| {
                            let Some(e) = e.dyn_ref::<web_sys::PointerEvent>() else { return };
                            let x = f64::from(e.client_x());
                            let mouse = e.pointer_type() == "mouse";
                            let mut state = state.borrow_mut();
                            state.down.insert(e.pointer_id(), (x, mouse));
                            let xs: Vec<f64> = state.down.values().map(|p| p.0).collect();
                            if domain.is_some() && xs.len() == 2 {
                                state.gesture = Some(((xs[0] - xs[1]).abs(), (xs[0] + xs[1]) / 2.0, false));
                                active.set(None);
                                return;
                            }
                            if mouse && window().is_some() {
                                state.gesture = Some((0.0, x, false));
                                let _ = el.set_pointer_capture(e.pointer_id());
                            }
                            pick(x);
                        }),
                    );
                }
                {
                    let (state, pick) = (state.clone(), pick.clone());
                    let (fraction, plot_width) = (fraction.clone(), plot_width.clone());
                    on(
                        "pointermove",
                        Box::new(move |e| {
                            let Some(e) = e.dyn_ref::<web_sys::PointerEvent>() else { return };
                            let x = f64::from(e.client_x());
                            let mut state = state.borrow_mut();
                            let was = state.down.get(&e.pointer_id()).map(|p| p.1);
                            if let Some(mouse) = was {
                                state.down.insert(e.pointer_id(), (x, mouse));
                            }
                            let xs: Vec<f64> = state.down.values().map(|p| p.0).collect();
                            if let Some((spread, mid, panned)) = state.gesture {
                                if xs.len() == 2 && domain.is_some() {
                                    let (now, middle) = ((xs[0] - xs[1]).abs(), (xs[0] + xs[1]) / 2.0);
                                    let mut next = (spread, mid, panned);
                                    if spread > 0.0 && now > 0.0 && (now - spread).abs() > 4.0 {
                                        zoom_by(spread / now, fraction(middle));
                                        next.0 = now;
                                    }
                                    if (middle - mid).abs() > 2.0 {
                                        pan_by(-(middle - mid) / plot_width());
                                        next.1 = middle;
                                    }
                                    state.gesture = Some(next);
                                    return;
                                }
                                if xs.len() == 1 && was == Some(true) && window().is_some() {
                                    let dx = x - mid;
                                    if dx.abs() > 3.0 || panned {
                                        state.gesture = Some((spread, x, true));
                                        pan_by(-dx / plot_width());
                                        active.set(None);
                                        return;
                                    }
                                }
                            }
                            pick(x);
                        }),
                    );
                }
                for name in ["pointerup", "pointercancel", "pointerleave"] {
                    let (state, el) = (state.clone(), el.clone());
                    on(
                        name,
                        Box::new(move |e| {
                            let Some(e) = e.dyn_ref::<web_sys::PointerEvent>() else { return };
                            let mut state = state.borrow_mut();
                            state.down.remove(&e.pointer_id());
                            if state.down.len() < 2 && state.gesture.is_some_and(|g| g.0 > 0.0) || state.down.is_empty()
                            {
                                state.gesture = None;
                            }
                            let focused = leptos::prelude::document().active_element().as_ref() == Some(&el);
                            if name == "pointerleave" && e.pointer_type() == "mouse" && !focused {
                                active.set(None);
                            }
                        }),
                    );
                }
                if domain.is_some() {
                    let fraction = fraction.clone();
                    on(
                        "wheel",
                        Box::new(move |e| {
                            let Some(wheel) = e.dyn_ref::<web_sys::WheelEvent>() else { return };
                            // A plain wheel scrolls the page.
                            if !(wheel.ctrl_key() || wheel.meta_key()) || wheel.delta_y() == 0.0 {
                                return;
                            }
                            e.prevent_default();
                            let factor = if wheel.delta_y() < 0.0 { ZOOM_STEP } else { 1.0 / ZOOM_STEP };
                            zoom_by(factor, fraction(f64::from(wheel.client_x())));
                        }),
                    );
                }
            });
            on_cleanup(move || held.dispose());
        }
    }
}
