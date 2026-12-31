//! The restaurant's frame around every page (`Layout.tsx`, `Chrome.tsx`, `shared.tsx`), as React's server draws it:
//! the motion tier `still`, the menu closed, no splash. `browser/shell.rs` adds what moves.

use leptos::prelude::*;
use site_ui::Address;
use site_ui::i18n::{Locale, T, use_t};

use crate::collage::{CollageBox, collage};
use crate::data::chrome_facts::{menu_sphere_grams, sphere_gram_range};
use crate::data::chrome_pics::chrome_pic;
use crate::data::hours::{self, Status, Ymd, clock_text, status_at};
use crate::data::intl;
use crate::data::menu::{MAX_DIAMETER_MM, MIN_DIAMETER_MM};
use crate::data::pages::{PAGE_GROUNDS, PageGlyph, PageKey, collage_key_for};
use crate::organic::{Arrow, Blob, Torn, Wobble, arrow_path, blob_path, rng, torn_rect_path, wobble_line};

const PIC: &str = "/rebar-rutabaga/collage/chrome";

/// Kronor as the reader's locale writes them (`useKronor`).
pub fn kronor(amount: i64) -> String {
    intl::kronor(Locale::current().code, amount)
}

/// A number with at most one decimal, as the reader's locale writes it.
pub fn one_decimal(value: f64) -> String {
    intl::one_decimal(Locale::current().code, value)
}

/// "Wednesday 18 March" for a date, in the reader's language (British order for English).
pub fn day_name(date: Ymd) -> String {
    intl::day_name(Locale::current().code, hours::day_of_week(date), date.d, date.m)
}

/// The instant the page is drawn at, in milliseconds since the epoch.
pub fn now_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |since| since.as_millis() as i64)
}

/* ── the mark ── */

/// The mark: a wandering bar with uneven ribs, and a lumpy pearl resting on it.
pub fn mark(class_name: &str, pearl_x: i32) -> impl IntoView + use<> {
    let bar = wobble_line(Wobble {
        seed: 3,
        x1: 0.0,
        y1: 11.25,
        x2: 48.0,
        y2: 11.25,
        amp: Some(1.8),
        step: Some(2.0),
        ..Default::default()
    });
    let ribs: String = (0..8_u32)
        .map(|i| {
            let x = f64::from(i) * 6.0;
            wobble_line(Wobble {
                seed: 11 + i,
                x1: 1.0 + x,
                y1: 13.5,
                x2: 4.0 + x,
                y2: 9.5,
                amp: Some(0.6),
                ..Default::default()
            })
        })
        .collect();
    let pearl = blob_path(Blob {
        seed: 9,
        cx: 0.0,
        cy: 6.0,
        r: 4.5,
        roughness: 0.28,
        spikes: 0.08,
        points: 96,
        ..Default::default()
    });
    view! {
        <svg
            class=format!("rrx-mark {class_name}").trim().to_string()
            viewBox="0 0 48 14"
            width="48"
            height="14"
            aria-hidden="true"
            focusable="false"
        >
            <path d=bar fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round"></path>
            <path d=ribs fill="none" stroke="currentColor" stroke-width="1" opacity=".7"></path>
            <g transform=format!("translate({pearl_x} 0)")>
                <path class="rrx-pearl" d=pearl fill="var(--rr-candle)"></path>
            </g>
        </svg>
    }
}

/// The wordmark: the name with the ampersand in blackletter.
pub fn wordmark() -> impl IntoView {
    view! {
        <span class="rrx-wordmark">"Rebar "<span class="rrx-amp">"&"</span>" Rutabaga"</span>
    }
}

/* ── the glyphs ── */

struct GlyphDraw {
    lines: &'static [&'static [(f64, f64)]],
    /// cx, cy, r, aspect.
    blobs: &'static [(f64, f64, f64, f64)],
}

const GLYPHS: [(PageGlyph, GlyphDraw); 9] = [
    (
        PageGlyph::Candle,
        GlyphDraw {
            lines: &[&[(8.0, 24.0), (20.0, 24.0)], &[(14.0, 24.0), (14.0, 13.0)]],
            blobs: &[(14.0, 8.0, 3.6, 0.7)],
        },
    ),
    (PageGlyph::Disc, GlyphDraw { lines: &[], blobs: &[(14.0, 14.0, 9.0, 1.0), (14.0, 14.0, 3.0, 1.0)] }),
    (
        PageGlyph::Docket,
        GlyphDraw {
            lines: &[
                &[(5.0, 6.0), (23.0, 6.0)],
                &[(8.0, 6.0), (8.0, 23.0), (11.0, 21.0), (14.0, 23.0), (17.0, 21.0), (20.0, 23.0), (20.0, 6.0)],
                &[(11.0, 11.0), (17.0, 11.0)],
                &[(11.0, 15.0), (17.0, 15.0)],
            ],
            blobs: &[],
        },
    ),
    (
        PageGlyph::Bottle,
        GlyphDraw {
            lines: &[&[
                (12.0, 3.0),
                (16.0, 3.0),
                (16.0, 9.0),
                (19.0, 11.0),
                (20.0, 16.0),
                (20.0, 24.0),
                (8.0, 24.0),
                (8.0, 16.0),
                (9.0, 11.0),
                (12.0, 9.0),
                (12.0, 3.0),
            ]],
            blobs: &[],
        },
    ),
    (
        PageGlyph::Hook,
        GlyphDraw {
            lines: &[
                &[(14.0, 3.0), (14.0, 12.0)],
                &[(14.0, 12.0), (11.0, 13.0), (10.0, 16.0), (12.0, 19.0), (15.0, 20.0), (18.0, 18.0), (18.0, 15.0)],
                &[(5.0, 3.0), (23.0, 3.0)],
            ],
            blobs: &[],
        },
    ),
    (
        PageGlyph::Plan,
        GlyphDraw {
            lines: &[
                &[(5.0, 23.0), (5.0, 5.0), (23.0, 5.0)],
                &[(5.0, 14.0), (13.0, 14.0), (13.0, 23.0)],
                &[(13.0, 14.0), (13.0, 9.0), (19.0, 9.0)],
            ],
            blobs: &[],
        },
    ),
    (
        PageGlyph::Setting,
        GlyphDraw {
            lines: &[&[(4.0, 5.0), (4.0, 23.0)], &[(24.0, 5.0), (24.0, 23.0)]],
            blobs: &[(14.0, 14.0, 6.0, 1.0)],
        },
    ),
    (
        PageGlyph::Tally,
        GlyphDraw {
            lines: &[
                &[(6.0, 5.0), (6.0, 23.0)],
                &[(11.0, 5.0), (11.0, 23.0)],
                &[(16.0, 5.0), (16.0, 23.0)],
                &[(21.0, 5.0), (21.0, 23.0)],
                &[(4.0, 21.0), (23.0, 7.0)],
            ],
            blobs: &[],
        },
    ),
    (
        PageGlyph::Arrow,
        GlyphDraw { lines: &[&[(4.0, 14.0), (23.0, 14.0)], &[(16.0, 7.0), (23.0, 14.0), (16.0, 21.0)]], blobs: &[] },
    ),
];

fn glyph_path(name: PageGlyph) -> String {
    let Some((at, (_, glyph))) = GLYPHS.iter().enumerate().find(|(_, (glyph, _))| *glyph == name) else {
        return String::new();
    };
    let mut seed = 1000 + at as u32 * 50;
    let mut out = String::new();
    for line in glyph.lines {
        for pair in line.windows(2) {
            out.push_str(&wobble_line(Wobble {
                seed,
                x1: pair[0].0,
                y1: pair[0].1,
                x2: pair[1].0,
                y2: pair[1].1,
                amp: Some(0.55),
                step: Some(1.1),
                ..Default::default()
            }));
            seed += 1;
        }
    }
    for &(cx, cy, r, aspect) in glyph.blobs {
        out.push_str(&blob_path(Blob {
            seed,
            cx,
            cy,
            r,
            roughness: 0.14,
            spikes: 0.04,
            aspect,
            points: 96,
            ..Default::default()
        }));
        seed += 1;
    }
    out
}

fn glyph(name: PageGlyph) -> impl IntoView {
    view! {
        <span class="rrx-glyph" aria-hidden="true">
            <svg
                viewBox="0 0 28 28"
                fill="none"
                stroke="currentColor"
                stroke-width="1.6"
                stroke-linejoin="round"
                stroke-linecap="round"
            >
                <path d=glyph_path(name)></path>
            </svg>
        </span>
    }
}

/// A decorative cut-out of the chrome's own.
fn cutout(name: &str, class_name: &str, sizes: &'static str, eager: bool) -> impl IntoView + use<> {
    let (w, h, big) = chrome_pic(name);
    view! {
        <span class=format!("rrx-cut {class_name}") aria-hidden="true">
            <img
                src=format!("{PIC}/{name}-{w}.webp")
                srcset=format!("{PIC}/{name}-{w}.webp {w}w, {PIC}/{name}-{big}.webp {big}w")
                sizes=sizes
                width=w
                height=h
                alt=""
                loading=(!eager).then_some("lazy")
                decoding="async"
            />
        </span>
    }
}

fn pin(name: &str, class_name: &str) -> impl IntoView + use<> {
    cutout(name, class_name, "160px", false)
}

const FOOT_BGS: [&str; 4] = ["bg-herring-net", "bg-rainy-paris", "bg-harbor", "bg-spring-rain"];

fn foot_pic(name: &str, class_name: String, style: Option<String>) -> impl IntoView + use<> {
    let (w, h, big) = chrome_pic(name);
    view! {
        <span class=format!("rrx-fbg {class_name}") style=style>
            <img
                src=format!("{PIC}/{name}-{w}.webp")
                srcset=format!("{PIC}/{name}-{w}.webp {w}w, {PIC}/{name}-{big}.webp {big}w")
                sizes="(max-width: 640px) 220vw, 70vw"
                width=w
                height=h
                alt=""
                loading="lazy"
                decoding="async"
            />
        </span>
    }
}

/// Every page of the house, in the order a guest meets it, with its name, its line and a teaser.
pub struct RoomPage {
    pub path: &'static str,
    pub glyph: PageGlyph,
    pub pic: &'static str,
    pub name: &'static str,
    pub line: &'static str,
    pub teaser: &'static str,
}

/// `useRebarPages`.
pub fn pages(t: T) -> Vec<RoomPage> {
    PAGE_GROUNDS
        .iter()
        .map(|page| {
            let (name, line, teaser) = match page.key {
                PageKey::Index => (
                    t.s("site.menu.index", "Front of the house"),
                    t.s("site.menu.indexLine", "Nine spheres in a foundry at nine per cent light."),
                    t.s("chrome.max.teaseIndex", "The whole house on one long page, from the hall to the book."),
                ),
                PageKey::Menu => (
                    t.s("site.nav.menu", "The menu"),
                    t.s("site.menu.menuLine", "Nine courses laid on a millimetre plate."),
                    t.s("chrome.max.teaseMenu", "Every sphere drawn at true size, with its price and its pairing."),
                ),
                PageKey::Kitchen => (
                    t.s("site.nav.kitchen", "The kitchen"),
                    t.s("site.menu.kitchenLine", "Nine cooks, six ways to set a liquid, eleven producers."),
                    t.s("chrome.max.teaseKitchen", "The brigade, the baths and the producers, station by station."),
                ),
                PageKey::Cellar => (
                    t.s("site.nav.cellar", "The cellar"),
                    t.s("site.menu.cellarLine", "Eight pours, 1,400 bottles at eleven degrees."),
                    t.s("chrome.max.teaseCellar", "The pairings, the juice flight and the bottles under the hall."),
                ),
                PageKey::House => (
                    t.s("site.nav.house", "The house"),
                    t.s("site.menu.houseLine", "Poured in 1963, closed in 1998, lit again in 2021."),
                    t.s("chrome.max.teaseHouse", "The building year by year, from the first pour to tonight."),
                ),
                PageKey::Rooms => (
                    t.s("site.nav.rooms", "The rooms"),
                    t.s("site.menu.roomsLine", "The weighbridge, the hall, the bath, the pattern shop."),
                    t.s("chrome.max.teaseRooms", "A floor plan, and what every room is made of."),
                ),
                PageKey::PrivateDining => (
                    t.s("site.nav.private", "Private dining"),
                    t.s("site.menu.privateLine", "The pattern shop for six to ten, the hall on Tuesdays."),
                    t.s("chrome.max.teasePrivate", "One table, one party, and the whole hall if you ask."),
                ),
                PageKey::Reservations => (
                    t.s("site.footer.reservations", "Reservations"),
                    t.s("site.menu.bookLine", "Two seatings a night, Wednesday to Saturday."),
                    t.s("chrome.max.teaseBook", "Choose a night and a seating, and read the house rules first."),
                ),
                PageKey::Visit => (
                    t.s("site.nav.visit", "Visit"),
                    t.s("site.menu.visitLine", "Verkstadsgatan 4. Doors at quarter past five."),
                    t.s("chrome.max.teaseVisit", "The way to the door, and whether it is open now."),
                ),
            };
            RoomPage { path: page.path, glyph: page.glyph, pic: page.pic, name, line, teaser }
        })
        .collect()
}

fn is_current(path: &str, to: &str) -> Option<&'static str> {
    let rest = path.strip_prefix(to)?;
    let on =
        if to == "/rebar-rutabaga" { rest.is_empty() || rest == "/" } else { rest.is_empty() || rest.starts_with('/') };
    on.then_some("page")
}

/* ── nav and the scrapbook menu ── */

const SCRAP_FIELD: [&str; 9] = ["acid", "hot", "cyan", "lilac", "tang", "lemon", "candy", "cobalt", "acid"];

fn menu_overlay(path: &str) -> impl IntoView + use<> {
    let t = use_t("c-rebar-rutabaga");
    let items = pages(t)
        .into_iter()
        .enumerate()
        .map(|(i, p)| {
            view! {
                <li class="rrx-scrap" data-field=SCRAP_FIELD[i] style=format!("--i:{i}")>
                    <a href=p.path class="rrx-menu-link" aria-current=is_current(path, p.path)>
                        <span class="rrx-scrap-paper" aria-hidden="true"></span>
                        {cutout(p.pic, "rrx-scrap-pic", "(max-width: 640px) 34vw, 180px", false)}
                        {glyph(p.glyph)}
                        <span class="rrx-menu-name">{p.name}</span>
                        <span class="rrx-menu-line">{p.line}</span>
                        <span class="rrx-menu-teaser">{p.teaser}</span>
                    </a>
                </li>
            }
        })
        .collect_view();
    view! {
        <div id="rrx-menu" class="rrx-menu" hidden=true>
            <div class="rrx-menu-debris" aria-hidden="true">
                <span class="rrx-slab rrx-slab-1"></span>
                <span class="rrx-slab rrx-slab-2"></span>
                <span class="rrx-slab rrx-slab-3"></span>
                {cutout("crab-nebula", "rrx-deb rrx-deb-nebula", "40vw", false)}
                {cutout("cloud", "rrx-deb rrx-deb-cloud", "30vw", false)}
                {pin("stag-beetle", "rrx-deb rrx-deb-beetle")}
                {pin("pearl-tray", "rrx-deb rrx-deb-tray")}
            </div>
            <nav class="rrx-menu-inner" aria-label=t.s("site.nav.menuLabel", "Site menu")>
                <p class="rrx-menu-shout" aria-hidden="true">{t.s("chrome.max.menuShout", "Nine rooms, one pearl")}</p>
                <ol class="rrx-menu-list">{items}</ol>
            </nav>
        </div>
    }
}

const STRIP_W: f64 = 1200.0;

fn strip(seed: u32, h: f64, tear: f64, per_side: usize) -> String {
    torn_rect_path(Torn { seed, w: STRIP_W, h, tear: Some(tear), per_side, t: 0.0 })
}

fn nav(path: &str) -> impl IntoView + use<> {
    let t = use_t("c-rebar-rutabaga");
    let ticker = t.s(
        "chrome.max.ticker",
        "Doors 17:15 and 20:30 · Wednesday to Saturday · Verkstadsgatan 4, Göteborg · Nine courses, every one a sphere · Two stars ·",
    );
    view! {
        <header class="rrx-nav">
            <svg class="rrx-strip" viewBox="0 -24 1200 104" preserveAspectRatio="none" aria-hidden="true" focusable="false">
                <g transform="translate(0 -26)">
                    <path class="rrx-strip-back" d=strip(402, 112.0, 16.0, 44)></path>
                </g>
                <g transform="translate(0 -30)">
                    <path class="rrx-strip-front" d=strip(401, 96.0, 11.0, 56)></path>
                </g>
            </svg>
            {cutout("green-beetle", "rrx-nav-beetle", "56px", true)}
            <a class="rrx-brand" href="/rebar-rutabaga" aria-label=t.s("site.nav.home", "Rebar & Rutabaga, the front page")>
                <span class="rrx-patch rrx-patch-1" aria-hidden="true"></span>
                {mark("", 30)}
                {wordmark()}
            </a>
            <div class="rrx-ticker" aria-hidden="true">
                <span class="rrx-ticker-run">{format!("{ticker} {ticker}")}</span>
            </div>
            <div class="rrx-nav-end">
                <a class="rrx-reserve" href="/rebar-rutabaga/reservations">
                    <span class="rrx-patch rrx-patch-2" aria-hidden="true"></span>
                    <span class="rrx-label">{t.s("site.nav.reserveShort", "Reserve")}</span>
                </a>
                <button type="button" class="rrx-toggle" aria-expanded="false" aria-controls="rrx-menu">
                    <span class="rrx-patch rrx-patch-3" aria-hidden="true"></span>
                    <span
                        class="rrx-label"
                        data-open=t.s("site.nav.open", "Menu")
                        data-close=t.s("site.nav.close", "Close")
                    >
                        {t.s("site.nav.open", "Menu")}
                    </span>
                </button>
            </div>
        </header>
        {menu_overlay(path)}
    }
}

/* ── footer: the mill certificate, stamped over ── */

/// Tonight at the house in one or two sentences, and the sentences the script picks from later.
fn tonight_stamp() -> impl IntoView {
    let t = use_t("c-rebar-rutabaga");
    let before = t.s("chrome.max.tonightBefore", "Open tonight. Doors at {{time}}.");
    let doors1 = t.s("chrome.max.tonightDoors1", "Doors are open. The first seating sits at {{time}}.");
    let doors2 = t.s("chrome.max.tonightDoors2", "Doors are open. The second seating sits at {{time}}.");
    let seating1 = t.s("chrome.max.tonightSeating1", "The first seating is at the table.");
    let seating2 = t.s("chrome.max.tonightSeating2", "The second seating is at the table.");
    let done = t.s("chrome.max.tonightDone", "Done for tonight. Next doors {{day}} at {{time}}.");
    let private =
        t.s("chrome.max.tonightPrivate", "Tonight belongs to a private party. Next doors {{day}} at {{time}}.");
    let shut = t.s("chrome.max.tonightShut", "Shut today. Next doors {{day}} at {{time}}.");
    let filled = |text: &str, day: Option<Ymd>, time: u32| {
        let text = text.replace("{{time}}", &clock_text(time));
        match day {
            Some(day) => text.replace("{{day}}", &day_name(day)),
            None => text,
        }
    };
    let words = match status_at(now_ms()) {
        Status::Before { doors } => filled(before, None, doors),
        Status::Doors { seating, start } => filled(if seating == 0 { doors1 } else { doors2 }, None, start),
        Status::Seating { seating, .. } => if seating == 0 { seating1 } else { seating2 }.to_string(),
        Status::Done { next, doors } => filled(done, Some(next), doors),
        Status::Private { next, doors } => filled(private, Some(next), doors),
        Status::Closed { next, doors, .. } => filled(shut, Some(next), doors),
    };
    view! {
        <span
            class="rrx-stamp-words"
            data-before=before
            data-doors1=doors1
            data-doors2=doors2
            data-seating1=seating1
            data-seating2=seating2
            data-done=done
            data-private=private
            data-shut=shut
        >
            {words}
        </span>
    }
}

/// The words of a line, each set as its own cutting.
fn ransom(text: &str) -> impl IntoView + use<> {
    let words = text
        .split_whitespace()
        .enumerate()
        .map(|(i, word)| {
            view! { <span><span class=format!("rrx-rw rrx-rw-{}", i % 7)>{word.to_string()}</span>" "</span> }
        })
        .collect_view();
    view! { <span class="rrx-ransom">{words}</span> }
}

/// A passage broken at its sentences (and semicolons).
fn fragments(text: &str) -> impl IntoView + use<> {
    let mut parts: Vec<String> = Vec::new();
    let mut part = String::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        part.push(c);
        if matches!(c, '.' | ';' | '؛') && chars.peek().is_some_and(|next| next.is_whitespace()) {
            while chars.peek().is_some_and(|next| next.is_whitespace()) {
                chars.next();
            }
            parts.push(std::mem::take(&mut part));
        }
    }
    parts.push(part);
    let parts = parts
        .into_iter()
        .filter(|part| !part.is_empty())
        .enumerate()
        .map(|(i, part)| view! { <span class=format!("rrx-frag rrx-frag-{}", i % 4)>{format!("{part} ")}</span> })
        .collect_view();
    view! { <span class="rrx-frags">{parts}</span> }
}

fn doors_wave() -> String {
    let mut r = rng(431);
    let points: Vec<String> = (0..)
        .map(|i| 4 + i * 6)
        .take_while(|x| *x <= 396)
        .map(|x| format!("{x} {:.1}", 46.0 + (f64::from(x) / 58.0).sin() * 16.0 + (r.next() - 0.5) * 2.4))
        .collect();
    format!("M{}", points.join("L"))
}

fn paper(name: &str) -> impl IntoView + use<> {
    cutout(name, "rrx-paper", "(max-width: 640px) 100vw, 480px", false)
}

fn tile(name: &str, class_name: &str, sizes: &'static str) -> impl IntoView + use<> {
    cutout(name, class_name, sizes, false)
}

/// The cells of the certificate from the name to the booking card.
fn certificate_first() -> impl IntoView {
    let t = use_t("c-rebar-rutabaga");
    let tag_eye = format!(
        "{}{}",
        blob_path(Blob {
            seed: 441,
            cx: 20.0,
            cy: 20.0,
            r: 15.0,
            roughness: 0.16,
            spikes: 0.05,
            points: 60,
            ..Default::default()
        }),
        blob_path(Blob {
            seed: 442,
            cx: 20.0,
            cy: 20.0,
            r: 7.0,
            roughness: 0.2,
            spikes: 0.04,
            points: 40,
            ..Default::default()
        }),
    );
    let tag_string = wobble_line(Wobble {
        seed: 443,
        x1: 20.0,
        y1: 20.0,
        x2: 120.0,
        y2: -60.0,
        amp: Some(7.0),
        step: Some(6.0),
        ..Default::default()
    });
    let rim_out = torn_rect_path(Torn { seed: 451, w: 400.0, h: 150.0, tear: Some(5.0), per_side: 40, t: 0.0 });
    let rim_in = torn_rect_path(Torn { seed: 452, w: 384.0, h: 134.0, tear: Some(4.0), per_side: 36, t: 0.0 });
    let card_rule = wobble_line(Wobble {
        seed: 471,
        x1: 2.0,
        y1: 0.0,
        x2: 2.0,
        y2: 400.0,
        amp: Some(1.4),
        step: Some(8.0),
        ..Default::default()
    });
    view! {
        <div class="rrx-cell rrx-c-name" data-field="hot">
            {paper("paper-sheet-music")}
            {mark("", 30)}
            {wordmark()}
        </div>
        {tile("pocket-watch", "rrx-tile rrx-t-watch", "(max-width: 640px) 34vw, 180px")}
        <address class="rrx-cell rrx-c-address rrx-tag" data-field="lemon">
            {paper("paper-snails")}
            <svg class="rrx-tag-eye" viewBox="0 -64 130 100" aria-hidden="true" focusable="false">
                <path class="rrx-tag-string" d=tag_string></path>
                <path class="rrx-tag-ring" d=tag_eye fill-rule="evenodd"></path>
            </svg>
            <span class="rrx-k">{t.s("site.foot.address", "Address")}</span>
            {t.s("site.footer.street", "Verkstadsgatan 4, 417 07 Göteborg, Sverige")}
            {pin("compass-sundial", "rrx-pin rrx-pin-a")}
        </address>
        <p class="rrx-cell rrx-c-doors" data-field="cyan">
            {paper("paper-sketches")}
            <span class="rrx-k">{t.s("site.foot.doors", "Doors")}</span>
            <svg class="rrx-wave" viewBox="0 0 400 80" focusable="false">
                <path id="rrx-doors-wave" class="rrx-wave-line" d=doors_wave()></path>
                <text class="rrx-wave-text" direction="ltr">
                    <textPath href="#rrx-doors-wave" startOffset="3%">"17:15 · 20:30"</textPath>
                </text>
            </svg>
            <span class="rrx-vert">{t.s("site.foot.nights", "Wednesday to Saturday")}</span>
            {pin("lighthouse-clock", "rrx-pin rrx-pin-b")}
        </p>
        <p class="rrx-cell rrx-c-tonight" data-field="cobalt">
            {paper("paper-sketches")}
            <span class="rrx-k">{t.s("chrome.max.tonight", "Tonight")}</span>
            <span class="rrx-stamp">
                <svg class="rrx-stamp-rim" viewBox="-8 -8 416 166" preserveAspectRatio="none" aria-hidden="true" focusable="false">
                    <path d=rim_out></path>
                    <path d=rim_in transform="translate(8 8)"></path>
                </svg>
                {tonight_stamp()}
            </span>
            {pin("barometer", "rrx-pin rrx-pin-c")}
        </p>
        <p class="rrx-cell rrx-c-seatings" data-field="candy">
            <span class="rrx-k">{t.s("site.footer.seatings", "Seatings")}</span>
            <bdi class="rrx-price">"17:30 · 20:45"</bdi>
            {t.s("site.foot.covers", "22 covers each")}
        </p>
        {tile("friendship-quilt", "rrx-tile rrx-t-quilt", "(max-width: 640px) 34vw, 180px")}
        <p class="rrx-cell rrx-c-phone" data-field="tang">
            {paper("paper-sheet-music")}
            <span class="rrx-k rrx-k-vert">{t.s("book.telephone", "Telephone")}</span>
            <span class="rrx-phone-body">
                <a href="tel:+4631181463" class="rrx-phone"><bdi>"+46 31 18 14 63"</bdi></a>
                <br/>
                <a href="mailto:bord@rebarochrutabaga.se">"bord@rebarochrutabaga.se"</a>
            </span>
            {pin("teapot", "rrx-pin rrx-pin-d")}
        </p>
        <p class="rrx-cell rrx-c-booking rrx-card" data-field="mint">
            {paper("paper-sheet-music")}
            <svg class="rrx-card-rule" viewBox="0 0 4 400" preserveAspectRatio="none" aria-hidden="true" focusable="false">
                <path d=card_rule></path>
            </svg>
            <span class="rrx-k rrx-card-tab">{t.s("site.foot.booking", "Booking")}</span>
            <span class="rrx-typed">
                {t.s("book.opens", "Bookings open on the first of each month at 09:00 CET, for the month after next.")}
            </span>
            {pin("door-key", "rrx-pin rrx-pin-e")}
        </p>
    }
}

/// The cells from the closures to the links.
fn certificate_last(path: &str) -> impl IntoView + use<> {
    let t = use_t("c-rebar-rutabaga");
    let (small, big) = sphere_gram_range();
    let grams_line = t.with(
        "chrome.max.gramsLine",
        "One sphere of each course at the size it is served, {{min}} to {{max}} mm across, weighed as if it were water. The rutabaga alone is {{big}} g; a birch sap pearl is {{small}} g.",
        &[("min", &MIN_DIAMETER_MM), ("max", &MAX_DIAMETER_MM), ("big", &big), ("small", &small)],
    );
    let note_arrow = arrow_path(Arrow { seed: 461, x1: 10.0, y1: 70.0, x2: 92.0, y2: 10.0, w: 5.0, head: 3.4 });
    let credits = format!("/rebar-rutabaga/collage/{}/CREDITS.md", collage_key_for(path));
    let links = pages(t).into_iter().map(|p| view! { <a href=p.path>{p.name}</a> }).collect_view();
    view! {
        <p class="rrx-cell rrx-c-closed" data-field="lemon">
            {paper("paper-snails")}
            <span class="rrx-k">{t.s("chrome.max.closures", "Shut")}</span>
            {ransom(t.s(
                "chrome.max.closuresLine",
                "Shut all of July, the week of midsummer and 22 December to 7 January. Tuesdays belong to private dining.",
            ))}
            {pin("snail", "rrx-pin rrx-pin-f")}
        </p>
        {tile("umbrella", "rrx-tile rrx-t-umbrella", "(max-width: 640px) 24vw, 120px")}
        <p class="rrx-cell rrx-c-grams" data-field="acid">
            {paper("paper-sketches")}
            <span class="rrx-k">{t.s("chrome.max.grams", "The nine spheres, weighed")}</span>
            <span class="rrx-filled"><bdi>{format!("{} g", one_decimal(menu_sphere_grams()))}</bdi></span>
            {fragments(&grams_line)}
            {pin("scale", "rrx-pin rrx-pin-g")}
        </p>
        {tile("seven-sleepers", "rrx-tile rrx-t-sleepers", "(max-width: 640px) 40vw, 200px")}
        <blockquote class="rrx-cell rrx-c-proverb rrx-balloon" data-field="candy">
            {paper("paper-butterfly")}
            <span class="rrx-k">{t.s("chrome.max.proverb", "Weather, as the almanac has it")}</span>
            <span class="rrx-shout" lang="sv">
                {t.s("chrome.max.proverbSv", "Regn på sjusovaredagen betyder regn i sju veckor framåt.")}
            </span>
            {t.s(
                "chrome.max.proverbEn",
                "Rain on Seven Sleepers’ Day, 27 July, means rain for seven weeks. The house is shut all July, so it never finds out.",
            )}
            " "
            <a href="https://sv.wikipedia.org/wiki/Sjusovaredagen" lang="sv" rel="noopener">
                {t.s("chrome.max.proverbSource", "Sjusovaredagen, Swedish Wikipedia")}
            </a>
            {pin("owl", "rrx-pin rrx-pin-h")}
        </blockquote>
        <p class="rrx-cell rrx-c-credits rrx-note" data-field="peach">
            {paper("paper-snails")}
            <svg class="rrx-note-arrow" viewBox="0 0 100 80" aria-hidden="true" focusable="false">
                <path d=note_arrow></path>
            </svg>
            <span class="rrx-k">{t.s("chrome.max.credits", "Pictures")}</span>
            <a href=credits>{t.s("chrome.max.creditsPage", "Credits for the pictures on this page")}</a>
            <br/>
            <a href="/rebar-rutabaga/collage/chrome/CREDITS.md">
                {t.s("chrome.max.creditsChrome", "Credits for the nav, menu and footer")}
            </a>
            {pin("frog-pendant", "rrx-pin rrx-pin-i")}
        </p>
        {tile("compass-quilt", "rrx-tile rrx-t-compass", "(max-width: 640px) 34vw, 180px")}
        <nav class="rrx-cell rrx-c-links" data-field="acid" aria-label=t.s("site.footer.pages", "The house")>
            {paper("paper-sketches")}
            {pin("coin-athena", "rrx-pin rrx-pin-j")}
            {pin("ace-spades", "rrx-pin rrx-pin-k")}
            {links}
        </nav>
    }
}

fn footer(path: &str) -> impl IntoView + use<> {
    let t = use_t("c-rebar-rutabaga");
    let edge = torn_rect_path(Torn { seed: 421, w: 1200.0, h: 120.0, tear: Some(18.0), per_side: 60, t: 0.0 });
    let pieces = collage(
        1811,
        FOOT_BGS.len(),
        CollageBox { w: 1270.0, h: 1425.0, screen: 800.0 },
        CollageBox { w: 380.0, h: 3569.0, screen: 844.0 },
    )
    .into_iter()
    .map(|piece| {
        let class_name = format!(
            "rrx-fcl{}{}",
            if piece.wide_only { " rrx-fcl-w" } else { "" },
            if piece.narrow_only { " rrx-fcl-n" } else { "" },
        );
        let style = format!("{};clip-path:{}", piece.vars, piece.clip);
        foot_pic(FOOT_BGS[piece.pic % FOOT_BGS.len()], class_name, Some(style))
    })
    .collect_view();
    view! {
        <footer class="rrx-footer">
            <svg class="rrx-foot-edge" viewBox="0 0 1200 60" preserveAspectRatio="none" aria-hidden="true" focusable="false">
                <path d=edge></path>
            </svg>
            <div class="rrx-foot-bgs" aria-hidden="true">
                {foot_pic("bg-harbor", String::new(), None)}
                {pieces}
            </div>
            <div class="rrx-foot-debris" aria-hidden="true">
                {pin("rutabaga", "rrx-fdeb rrx-fdeb-rutabaga")}
                {tile("cloud", "rrx-fdeb rrx-fdeb-cloud", "(max-width: 640px) 60vw, 320px")}
                {pin("stag-beetle", "rrx-fdeb rrx-fdeb-stag")}
                {tile("crab-nebula", "rrx-fdeb rrx-fdeb-nebula", "(max-width: 640px) 70vw, 360px")}
                {pin("green-beetle", "rrx-fdeb rrx-fdeb-beetle")}
                {pin("moon-jar", "rrx-fdeb rrx-fdeb-jar")}
                {pin("frog-vessel", "rrx-fdeb rrx-fdeb-frog")}
            </div>
            <div class="rrx-cert">
                {certificate_first()}
                {certificate_last(path)}
            </div>
            <div class="rrx-rule">
                {cutout("bg-harbor", "rrx-rule-bg", "(max-width: 640px) 100vw, 1280px", false)}
                {mark("rrx-rule-mark", 42)}
                <span>{t.s("site.foot.colophon", "A kitchen by RMH Studios. Two stars. Nine spheres.")}</span>
                <a href="/">{t.s("site.footer.studios", "← RMH Studios")}</a>
            </div>
        </footer>
    }
}

/// The page inside the chrome: skip link, nav, menu, `<main>`, footer. The splash is the script's.
pub fn framed(address: &Address, content: impl IntoView + 'static) -> AnyView {
    let t = use_t("c-rebar-rutabaga");
    let path: &str = &address.path;
    view! {
        <div class="rr-root" data-rr-tier="still">
            <a class="rr-skip" href="#main">{t.s("site.skip", "Skip to the page")}</a>
            {nav(path).into_any()}
            <main id="main">{content}</main>
            {footer(path).into_any()}
        </div>
    }
    .into_any()
}
