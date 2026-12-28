//! The globe that opens the navigation (`GlobeNav`, `GlobeBezel`, `GlobeFirstPaint`, `GlobeBar`), as its first frame
//! draws it. With no script it cannot open, so a link to the page of sections lies over it.

use std::f64::consts::PI;
use std::fmt::Write;
use std::sync::LazyLock;

use leptos::prelude::*;

use crate::i18n::use_t;
use crate::icons::{Icon, icon};
use crate::link::{Link, current_path, link_state, localized};
use crate::nav::{Access, PLACES, Place, SECTIONS, Section};

/// The places a signed-out reader's globe carries.
fn pins() -> impl Iterator<Item = &'static Place> {
    PLACES.iter().filter(|p| p.access == Access::Everyone)
}

#[component]
pub fn GlobeNav() -> impl IntoView {
    let t = use_t("feed");
    let path = current_path();
    let open = t.s("shell-globe-open", "Open navigation");
    let current = pins().position(|p| p.is_current(path));
    // The sections either side of this page's, which a swipe on the docked globe steps to.
    let ring = SECTIONS.iter().copied().filter(|s| *s != Section::You).collect::<Vec<_>>();
    let here = ring.iter().position(|s| Some(*s) == Section::of(path));
    let previous = here.and_then(|i| i.checked_sub(1)).map(|i| ring[i]);
    let next = ring.get(here.map_or(0, |i| i + 1)).copied();
    view! {
        <div class="globe-nav" data-floating="hub">
            <div class="globe-nav__veil" aria-hidden="true"></div>
            <div class="globe-nav__dock">
                <svg
                    class="globe-nav__bezel"
                    viewBox="-100 -100 200 200"
                    aria-hidden="true"
                    focusable="false"
                    inner_html=BEZEL.as_str()
                ></svg>
                <button
                    type="button"
                    class="globe-nav__globe"
                    style="--d:var(--globe-d)"
                    data-chrome="ball"
                    data-globe-button=""
                    aria-expanded="false"
                    aria-controls="globe-pins"
                    aria-label=open
                >
                    <span class="globe-nav__first" aria-hidden="true">
                        <svg viewBox="-61 -61 122 122" focusable="false" inner_html=PLANET.as_str()></svg>
                    </span>
                </button>
                <span class="globe-nav__peek" aria-hidden="true">
                    {previous
                        .map(|s| view! { <span data-side="prev">{icon(Icon::ChevronLeft, "")} {s.word(t)}</span> })}
                    {next.map(|s| view! { <span data-side="next">{s.word(t)} {icon(Icon::ChevronRight, "")}</span> })}
                </span>
                <a class="globe-nav__fallback" href="/sections">
                    {open}
                </a>
            </div>
            <nav id="globe-pins" class="globe-nav__pins" inert="" aria-label=t.s("shell-sections-label", "Sections")>
                <span class="globe-nav__reticle" aria-hidden="true"></span>
                {pins()
                    .enumerate()
                    .map(|(i, place)| {
                        let here = current == Some(i);
                        let (class, status) = link_state(place.href, "globe-nav__pin");
                        view! {
                            <a
                                class=class
                                data-status=status
                                data-pin=if here { "current" } else { "" }
                                draggable="false"
                                aria-current=here.then_some("page")
                                href=localized(place.href)
                            >
                                <span class="globe-nav__pin-dot">
                                    {icon(place.icon, "")}
                                    <svg class="globe-nav__pin-ring" viewBox="0 0 44 44" aria-hidden="true">
                                        <circle cx="22" cy="22" r="20.5" pathLength="1"></circle>
                                    </svg>
                                </span>
                                <span class="globe-nav__pin-name">{place.globe_word(t)}</span>
                            </a>
                        }
                    })
                    .collect_view()}
                <span class="sr-only" aria-live="polite"></span>
            </nav>
            <GlobeBar />
        </div>
    }
}

/// The account's row under the open globe.
#[component]
fn GlobeBar() -> impl IntoView {
    let t = use_t("feed");
    let (sign_in, search, settings) =
        (t.s("shell-sign-in", "Sign in"), t.s("search", "Search"), t.s("settings", "Settings"));
    view! {
        <div class="globe-nav__bar" role="group" aria-label=t.s("shell-account-menu-label", "Account") inert="">
            <Link to="/login" class="globe-nav__bar-item" {..} data-globe-stop="" title=sign_in>
                {icon(Icon::LogIn, "")}
                <span class="globe-nav__bar-label">{sign_in}</span>
            </Link>
            <button type="button" class="globe-nav__bar-item" data-globe-stop="" title=search>
                {icon(Icon::Search, "")}
                <span class="globe-nav__bar-label">{search}</span>
            </button>
            <Link to="/settings" class="globe-nav__bar-item" {..} data-globe-stop="" title=settings>
                {icon(Icon::Settings, "")}
                <span class="globe-nav__bar-label">{settings}</span>
            </Link>
        </div>
    }
}

/// JavaScript's `toFixed`, which writes a negative number that rounds to nothing as `-0.00`, as Rust does.
struct Fixed<const N: usize>(f64);
impl<const N: usize> std::fmt::Display for Fixed<N> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:.*}", N, self.0)
    }
}

/// Fine ticks every 5 degrees, longer every 30, longest at the quarters.
static BEZEL: LazyLock<String> = LazyLock::new(|| {
    let ticks = |major: bool, outer: f64| {
        let mut d = String::new();
        for deg in (0..360).step_by(5).filter(|deg| (deg % 30 == 0) == major) {
            let (sin, cos) = (f64::from(deg) * PI / 180.0).sin_cos();
            let inner = match (major, deg % 90 == 0) {
                (false, _) => 88.0,
                (true, false) => 83.0,
                (true, true) => 78.0,
            };
            let at = |r: f64| (Fixed::<1>(sin * r), Fixed::<1>(-cos * r));
            let ((x0, y0), (x1, y1)) = (at(inner), at(outer));
            let _ = write!(d, "M{x0} {y0}L{x1} {y1}");
        }
        d
    };
    format!(
        r#"<path class="globe-nav__bezel-minor" d="{}"></path><path class="globe-nav__bezel-major" d="{}"></path>"#,
        ticks(false, 95.0),
        ticks(true, 98.0)
    )
});

/// The planet before its WebGL body draws, and for good without script: halftone dots, the graticule, a dot per place
/// where the body will put it (lib/globe/points.ts), and the orbit ring with its far half behind.
static PLANET: LazyLock<String> = LazyLock::new(|| {
    const R: f64 = 50.0;
    let ring_r = R * 1.12;
    let ring = |front: u8| {
        format!(
            r#"<path class="globe-nav__first-ring" transform="rotate({})" d="M{} 0A{} {} 0 0 {} {} 0"></path>"#,
            Fixed::<2>(-0.36 * 180.0 / PI),
            Fixed::<2>(-ring_r),
            Fixed::<2>(ring_r),
            Fixed::<2>(ring_r * 1.2_f64.cos()),
            1 - front,
            Fixed::<2>(ring_r)
        )
    };
    let mut out = String::from(
        r#"<defs><radialGradient id="globe-body" cx="0.36" cy="0.3" r="0.78"><stop offset="0" class="globe-nav__first-lit"></stop><stop offset="1" class="globe-nav__first-shade"></stop></radialGradient><pattern id="globe-dots" width="3.4" height="3.4" patternUnits="userSpaceOnUse"><circle cx="1.7" cy="1.7" r="0.62"></circle></pattern></defs>"#,
    );
    out += &ring(0);
    out += r#"<circle class="globe-nav__first-body" r="50" fill="url(#globe-body)"></circle><circle class="globe-nav__first-dots" r="50" fill="url(#globe-dots)"></circle><g class="globe-nav__first-cage" fill="none">"#;
    for deg in [-60.0_f64, -30.0, 0.0, 30.0, 60.0] {
        // `0 - y` and not `-y`: the equator is `0.00`, as JavaScript has it.
        let y = 0.0 - deg.to_radians().sin() * R;
        let half = (R * R - y * y).sqrt();
        let (y, x0, x1) = (Fixed::<2>(y), Fixed::<2>(-half), Fixed::<2>(half));
        let _ = write!(out, r#"<line x1="{x0}" x2="{x1}" y1="{y}" y2="{y}"></line>"#);
    }
    out += r#"<line x1="0" x2="0" y1="-50" y2="50"></line>"#;
    for deg in [30.0_f64, 60.0] {
        let _ =
            write!(out, r#"<ellipse cx="0" cy="0" rx="{}" ry="50"></ellipse>"#, Fixed::<2>(deg.to_radians().sin() * R));
    }
    out += "</g>";
    let n = pins().count();
    for i in 0..n {
        // The Fibonacci sphere: the same list always puts the same place on the same face.
        let lat = (1.0 - 2.0 * (i as f64 + 0.5) / n as f64).asin();
        let lon = ((i as f64 * 180.0 * (3.0 - 5.0_f64.sqrt())) % 360.0 - 180.0).to_radians();
        let (x, y, z) = (lat.cos() * lon.sin(), -lat.sin(), lat.cos() * lon.cos());
        if z > 0.05 {
            let edge = ((z - 0.05) / 0.25).clamp(0.0, 1.0);
            let _ = write!(
                out,
                r#"<circle class="globe-nav__first-pin" r="3.4" cx="{}" cy="{}" opacity="{}"></circle>"#,
                Fixed::<2>(x * R),
                Fixed::<2>(y * R),
                Fixed::<2>(edge * edge * (3.0 - 2.0 * edge))
            );
        }
    }
    out += &ring(1);
    out
});
