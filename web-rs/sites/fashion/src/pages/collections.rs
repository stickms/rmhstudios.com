//! `/rmh-fashion/collections`, "The plan" (`CollectionsPage.tsx`).

use std::f64::consts::PI;
use std::fmt::Write;

use site_ui::i18n::use_t;

use super::copy;
use super::frame::{a, collection_path};
use super::home::picture;
use crate::data::{self, COLLECTIONS};
use crate::html::e;
use crate::plate::{self, N};

/// The walking path through the four places.
const WALK: &str = "M270 320C262 220 230 150 188 76C330 40 700 80 940 250L980 322C900 480 640 600 470 570";

/// Where each marker sits on the 1200 x 640 plan, in percent.
const MARKS: [(&str, &str, &str); 4] =
    [("22.5", "50", "end"), ("15.7", "11.9", "end"), ("81.7", "50.3", "start"), ("39.2", "89", "end")];

fn plan() -> String {
    // Seventeen arches along the Hall of Mirrors.
    let mut arches = String::new();
    for i in 0..17 {
        let y = 215.0 + (f64::from(i) + 0.5) * (210.0 / 17.0);
        let _ = write!(arches, "<path d=\"M250 {y:.1}h-9\"></path>");
    }
    let parterre: String = (0..4)
        .map(|i| {
            format!(
                "<rect x=\"{}\" y=\"{}\" width=\"120\" height=\"98\" stroke-dasharray=\"1 5\" stroke-linecap=\"round\"></rect>",
                336 + (i % 2) * 150,
                214 + (i / 2) * 114
            )
        })
        .collect();
    // A deterministic scatter of park trees.
    let mut trees = String::new();
    let kept = (0..46)
        .map(|i| {
            let a = (f64::from(i) * 2.399963) % (PI * 2.0);
            let r = f64::from(24 + (i * 37) % 90);
            (170.0 + a.cos() * r * 1.5, 84.0 + a.sin() * r * 0.55)
        })
        .filter(|&(x, y)| x > 30.0 && y > 24.0 && y < 150.0 && !(x > 160.0 && x < 215.0 && y > 56.0 && y < 98.0));
    for (i, (x, y)) in kept.enumerate() {
        let _ =
            write!(trees, "<circle cx=\"{x:.1}\" cy=\"{y:.1}\" r=\"{}\"></circle>", N(f64::from(3 + (i as u32) % 3)));
    }
    format!(
        r##"<svg class="pl-svg" viewBox="0 0 1200 640" fill="none" aria-hidden="true" focusable="false"><defs><mask id="pl-walk-mask" maskUnits="userSpaceOnUse" x="0" y="0" width="1200" height="640"><path d="{WALK}" stroke="#fff" stroke-width="14" pathLength="1" stroke-dasharray="1" stroke-dashoffset="0"></path></mask><pattern id="pl-water" width="8" height="8" patternUnits="userSpaceOnUse"><path d="M0 6Q2 4 4 6T8 6" stroke="currentColor" stroke-width=".7" opacity=".5"></path></pattern></defs><rect x="10" y="10" width="1180" height="620" stroke="currentColor" stroke-width="1.5"></rect><rect x="16" y="16" width="1168" height="608" stroke="currentColor" stroke-width=".6"></rect><g stroke="currentColor" stroke-width="1.4"><path d="M44 172H250V232H290V412H250V470H44V410H214V232H44Z"></path><rect x="250" y="215" width="40" height="210" stroke-width="2"></rect><path d="M70 196H190M70 446H190M70 330H190" stroke-width=".6" stroke-dasharray="2 4"></path></g><g stroke="currentColor" stroke-width="1">{arches}</g><g stroke="currentColor" stroke-width=".8"><rect x="320" y="200" width="300" height="240"></rect><path d="M320 320H620M470 200V440"></path>{parterre}<circle cx="400" cy="320" r="22"></circle><circle cx="540" cy="320" r="22"></circle><circle cx="470" cy="320" r="8"></circle></g><g stroke="currentColor" stroke-width="4" stroke-linecap="round" stroke-dasharray="0 11"><path d="M300 190H640M300 450H640M650 296H1160M650 348H1160"></path></g><g stroke="currentColor" stroke-width="1.4"><rect x="660" y="308" width="500" height="28"></rect><rect x="968" y="170" width="28" height="300"></rect></g><rect x="660" y="308" width="500" height="28" fill="url(#pl-water)"></rect><rect x="968" y="170" width="28" height="300" fill="url(#pl-water)"></rect><g stroke="currentColor" stroke-width="2"><path d="M310 500Q470 620 630 500"></path><path d="M322 496Q470 596 618 496" stroke-width=".8"></path><path d="M296 486l22 22M644 486l-22 22" stroke-width="1.4"></path></g><rect x="178" y="64" width="22" height="22" stroke="currentColor" stroke-width="1.5"></rect><rect x="184" y="70" width="10" height="10" stroke="currentColor" stroke-width=".8"></rect><g stroke="currentColor" stroke-width="1" opacity=".75">{trees}</g><g stroke="currentColor" stroke-width="1.2"><path d="M1130 96V56M1121 70L1130 52L1139 70"></path><path d="M1000 584H1150M1000 578V590M1075 580V588M1150 578V590"></path></g><path d="{WALK}" stroke="var(--p-accent)" stroke-width="3.5" stroke-dasharray="10 8" stroke-linecap="round" mask="url(#pl-walk-mask)"></path></svg>"##
    )
}

pub fn draw(here: &str) -> String {
    let t = use_t("c-rmhfashion");
    let open = t.s("collections.open", "Open the collection");
    let mut marks = String::new();
    let mut legend = String::new();
    let mut rooms = String::new();
    let mut strip = String::new();
    let mut n = 0;
    for (i, (c, (x, y, side))) in COLLECTIONS.iter().zip(MARKS).enumerate() {
        let w = copy::collection(c.id);
        let to = collection_path(c.id);
        let (src, width, height) = picture(c.id);
        let img =
            format!("src=\"{src}\" width=\"{width}\" height=\"{height}\" alt=\"\" loading=\"lazy\" decoding=\"async\"");
        let label = t.with(
            "collections.mark-label",
            "{{n}}. {{name}}, {{season}}: open the collection",
            &[("n", &(i + 1)), ("name", &w.name), ("season", &w.season)],
        );
        let inner = format!(
            "<span class=\"pl-n\" aria-hidden=\"true\">{}</span><span class=\"pl-mark-name\" aria-hidden=\"true\">{}</span>\
             <span class=\"pl-pop\" aria-hidden=\"true\"><img {img}><span class=\"pl-pop-season fx-caps\">{}</span>\
             <span class=\"pl-pop-motto\">{}</span></span>",
            i + 1,
            e(w.name),
            e(w.season),
            e(w.motto)
        );
        let attrs = format!(" data-side=\"{side}\" style=\"left:{x}%;top:{y}%\" aria-label=\"{}\"", e(label));
        marks.push_str(&a(here, &to, "pl-mark", &attrs, &inner));
        let _ = write!(
            legend,
            "<li><span class=\"pl-n pl-n-sm\" aria-hidden=\"true\">{}</span><div><p class=\"pl-legend-season fx-caps\">{}</p>{}\
             <p class=\"pl-legend-motto\">{}</p></div></li>",
            i + 1,
            e(w.season),
            a(here, &to, "pl-legend-name fx-link", "", &e(w.name)),
            e(w.motto)
        );
        let _ = write!(
            rooms,
            "<section class=\"vfx-fly-section pl-room\" aria-label=\"{}\" data-fly-label=\"{}\"><div class=\"vfx-fly-body\">\
             <img class=\"pl-room-plate\" {img}><div class=\"pl-room-copy\"><p class=\"fx-caps pl-room-meta\">{:02} · {}</p>\
             <h2 class=\"pl-room-name\">{}</h2><p class=\"pl-room-motto\">{}</p><p class=\"pl-room-lede\">{}</p>{}</div></div></section>",
            e(w.name),
            e(w.name),
            i + 1,
            e(w.season),
            a(here, &to, "fx-link", "", &e(w.name)),
            e(w.motto),
            e(w.lede),
            a(here, &to, "fx-btn", "", &e(open))
        );
        for l in &c.looks {
            n += 1;
            let inner = format!(
                "<span class=\"pl-look-no fx-caps\">{n:02}</span><span class=\"pl-look-frame\">{}</span>\
                 <span class=\"pl-look-name\">{}</span><span class=\"pl-look-col fx-caps\">{}</span>",
                plate::plate(&data::outfit(l.id), None, None),
                e(copy::look(l.id).0),
                e(w.name)
            );
            let _ = write!(strip, "<li>{}</li>", a(here, &format!("{to}#{}", l.id), "pl-look", "", &inner));
        }
    }
    format!(
        "<div class=\"pl\"><header class=\"pl-head fx-wrap\"><h1 class=\"pl-title fx-stitch-under\">{}</h1>\
         <p class=\"pl-lede\">{}</p></header><section class=\"fx-wrap pl-plan\" aria-label=\"{}\"><div class=\"pl-frame\">{}{marks}</div>\
         <ol class=\"pl-legend\">{legend}</ol></section><section class=\"fx-wrap pl-rooms\" aria-label=\"{}\">\
         <div class=\"vfx-fly\" data-vfx=\"flythrough\" data-enter=\"{}\" data-exit=\"{}\" data-nav=\"{}\" data-toggle=\"fx-btn pl-fly\">\
         <div class=\"vfx-fly-stage\"><div class=\"vfx-fly-world\">{rooms}</div></div></div></section>\
         <section class=\"pl-defile\" aria-labelledby=\"rmhf-runway\"><div class=\"fx-wrap\"><h2 id=\"rmhf-runway\" class=\"pl-h2\">{}</h2></div>\
         <ol class=\"pl-strip\" aria-label=\"{}\" tabindex=\"0\">{strip}</ol><div class=\"fx-wrap pl-back\">{}</div></section></div>",
        e(t.s("collections.title", "Four rooms of a palace")),
        e(t.s(
            "collections.lede",
            "Each collection is named for a room or a garden at Versailles and dressed for what happened there: a mirrored gallery, a model farm, a night of fireworks, a glasshouse in winter. Four looks each, every one dressable on the 3D figure."
        )),
        e(t.s("collections.plan-label", "Plan of the palace and its gardens, with the four collections marked")),
        plan(),
        e(t.s("collections.list-label", "The collections")),
        e(t.s("collections.fly-on", "Fly through the galleries")),
        e(t.s("collections.fly-off", "Back to the page")),
        e(t.s("collections.fly-nav", "Collections")),
        e(t.s("collections.runway-heading", "Every look, in order.")),
        e(t.s("collections.runway-label", "All sixteen looks")),
        a(here, "/rmh-fashion/studio", "fx-btn fx-btn-solid", "", &e(t.s("home.cta-studio", "Enter the studio"))),
    )
}
