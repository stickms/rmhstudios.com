//! `/rmh-fashion`, "Lights down" (`HomePage.tsx`).

use site_ui::i18n::use_t;

use super::copy;
use super::frame::{a, collection_path};
use super::labels;
use crate::data::{self, COLLECTIONS, GARMENTS, HEIGHT_MAX, HEIGHT_MIN, SWATCHES};
use crate::html::e;
use crate::plate::{self, N};

/// The garments on the thickness rule: one per layer, thinnest to thickest.
const RULE: [&str; 8] = ["leggings", "tank-top", "shirt", "jumper", "blazer", "coat", "raincoat", "parka"];

/// The pictures of each collection (`plates.ts`): file, width, height.
pub fn picture(id: &str) -> (&'static str, u32, u32) {
    match id {
        "galerie-des-glaces" => ("/rmh-fashion/plates/glaces.webp", 515, 625),
        "petit-trianon" => ("/rmh-fashion/plates/trianon.webp", 515, 625),
        "fetes-de-nuit" => ("/rmh-fashion/plates/nuit.webp", 515, 625),
        _ => ("/rmh-fashion/plates/orangerie.webp", 514, 625),
    }
}

/// One look standing in the beam, a link to it on its collection's page.
fn spot(here: &str, collection: &str, look: &str, class: &str) -> String {
    let t = use_t("c-rmhfashion");
    let name = copy::look(look).0;
    let col = copy::collection(collection).name;
    let outfit = data::outfit(look);
    let outer = outfit.layered().iter().map(|(_, _, g)| g.offset).fold(f64::MIN, f64::max);
    let label =
        t.with("home.spot.open", "{{name}}, {{collection}}: open the look", &[("name", &name), ("collection", &col)]);
    let inner = format!(
        "<span class=\"ix-pool\" aria-hidden=\"true\"></span>{}<span class=\"ix-dark\" aria-hidden=\"true\"></span>\
         <span class=\"ix-beam\" aria-hidden=\"true\"></span>",
        plate::plate(&outfit, None, None)
    );
    let link = a(
        here,
        &format!("{}#{look}", collection_path(collection)),
        "ix-spot",
        &format!(" data-spot=\"true\" aria-label=\"{}\"", e(label)),
        &inner,
    );
    format!(
        "<figure class=\"ix-fig {class}\">{link}<figcaption class=\"ix-cap\"><span class=\"fx-caps\">{}</span>\
         <bdi class=\"ix-cap-mm\">{}</bdi></figcaption></figure>",
        e(name),
        e(t.with("home.spot.mm", "{{mm}} mm off the skin", &[("mm", &N(data::round(outer * 1000.0)))]))
    )
}

fn thickness_rule() -> String {
    let t = use_t("c-rmhfashion");
    let max = RULE.iter().filter_map(|id| data::garment(id)).map(|g| g.offset).fold(f64::MIN, f64::max);
    let rows: String = RULE
        .iter()
        .map(|id| {
            let mm = data::mm(id);
            format!(
                "<li class=\"ix-rule-row\" style=\"--w:{}%\"><span class=\"ix-rule-name\">{}</span>\
                 <span class=\"ix-rule-bar\" aria-hidden=\"true\"></span><span class=\"ix-rule-mm\">{}</span></li>",
                N(f64::from(mm) / (max * 1000.0) * 100.0),
                e(labels::garment(id).unwrap_or(id)),
                e(t.with("home.thick.mm", "{{mm}} mm", &[("mm", &mm)]))
            )
        })
        .collect();
    format!("<ol class=\"ix-rule\">{rows}</ol>")
}

pub fn draw(here: &str) -> String {
    let t = use_t("c-rmhfashion");
    let link = |to: &str, class: &str, text: &str| a(here, to, class, "", &e(text));
    let index: String = COLLECTIONS
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let w = copy::collection(c.id);
            let (src, width, height) = picture(c.id);
            let inner = format!(
                "<span class=\"ix-index-n fx-caps\">{:02}</span><span class=\"ix-index-name\">{}</span>\
                 <span class=\"ix-index-motto\">{} · {}</span><img class=\"ix-index-plate\" src=\"{src}\" \
                 width=\"{width}\" height=\"{height}\" alt=\"\" loading=\"lazy\" decoding=\"async\">",
                i + 1,
                e(w.name),
                e(w.season),
                e(w.motto)
            );
            format!("<li>{}</li>", a(here, &collection_path(c.id), "ix-index-link", "", &inner))
        })
        .collect();
    let studio = t.s("home.cta-studio", "Enter the studio");
    let heights = t.with(
        "home.facts.height",
        "{{min}}–{{max}}",
        &[("min", &N(data::round(HEIGHT_MIN * 100.0))), ("max", &N(data::round(HEIGHT_MAX * 100.0)))],
    );
    let mut out = String::from("<div class=\"ix\">");
    // 1. the poster
    out.push_str(&format!(
        "<section class=\"ix-scene ix-hero fx-night\" aria-labelledby=\"rmhf-home-title\"><div class=\"fx-wrap ix-hero-grid\">\
         <div class=\"ix-hero-copy\"><h1 id=\"rmhf-home-title\" class=\"ix-poster\"><span>{}</span><span>{}</span>\
         <span><em>{}</em></span></h1></div>{}<div class=\"ix-hero-text\"><p class=\"ix-statement\">{}</p>\
         <p class=\"ix-lede\">{}</p><div class=\"ix-acts\">{}{}</div></div></div></section>",
        e(t.s("home.poster-1", "Cut from")),
        e(t.s("home.poster-2", "the body")),
        e(t.s("home.poster-3", "outward.")),
        spot(here, "galerie-des-glaces", "glaces-04", "ix-fig-hero"),
        e(t.s("home.script", "A wardrobe cut to the one who wears it")),
        e(t.s(
            "home.lede",
            "Nothing in this house has a shape of its own. Every garment is the part of the body it covers, plus its own thickness, so change the figure and the clothes change with it."
        )),
        link("/rmh-fashion/collections", "fx-btn fx-btn-solid", t.s("home.cta-collections", "See the collections")),
        link("/rmh-fashion/studio", "fx-btn", studio),
    ));
    // 2. the two rules
    out.push_str(&format!(
        "<section class=\"ix-scene ix-rules\" aria-labelledby=\"rmhf-thick\"><div class=\"fx-stitch\" aria-hidden=\"true\"></div>\
         <div class=\"fx-wrap ix-rules-grid\"><div class=\"ix-rules-copy\"><p class=\"fx-caps ix-kicker\">{}</p>\
         <p class=\"ix-big\">{}</p><h2 id=\"rmhf-thick\" class=\"ix-h2\">{}</h2><p class=\"ix-body\">{}</p>{}</div>{}</div></section>",
        e(t.s("home.rule.kicker", "The house rule")),
        e(t.s(
            "home.rule.body",
            "A coat in this house is never a coat-shaped object. It is a note that says: the torso, the top of the thighs and both arms, 46 millimetres off the skin. The figure wearing it supplies the shape. That is why the same coat fits a frame of 1.45 metres and one of 2.05 without a second pattern, and why a taller figure gets a longer coat by itself."
        )),
        e(t.s("home.thick.title", "Layering is a distance, not a stacking order.")),
        e(t.s(
            "home.thick.body",
            "Each garment knows how far it sits off the skin. That one number is its thickness and its place in the layers at once: a shirt at 15 millimetres is inside a jumper at 26, which is inside a coat at 46, so nothing can ever be drawn over a layer it is really underneath."
        )),
        thickness_rule(),
        spot(here, "fetes-de-nuit", "nuit-01", "ix-fig-rules"),
    ));
    // 3. the four collections
    out.push_str(&format!(
        "<section class=\"ix-scene ix-cols\" aria-labelledby=\"rmhf-cols\"><div class=\"fx-stitch\" aria-hidden=\"true\"></div>\
         <div class=\"fx-wrap ix-cols-grid\"><div class=\"ix-cols-copy\"><p class=\"fx-caps ix-kicker\">{}</p>\
         <h2 id=\"rmhf-cols\" class=\"ix-h2\">{}</h2><ol class=\"ix-index\">{index}</ol></div>{}</div></section>",
        e(t.s("home.cols.kicker", "Four collections, sixteen looks")),
        e(t.s("home.cols.heading", "One room of the palace each.")),
        spot(here, "orangerie", "orangerie-01", "ix-fig-cols"),
    ));
    // 4. the studio, and the fitting
    out.push_str(&format!(
        "<section class=\"ix-scene ix-studio\" aria-labelledby=\"rmhf-studio\"><div class=\"fx-stitch\" aria-hidden=\"true\"></div>\
         <div class=\"fx-wrap ix-studio-grid\"><div><h2 id=\"rmhf-studio\" class=\"ix-h2\">{}</h2><p class=\"ix-body\">{}</p>{}</div>\
         <dl class=\"ix-facts\"><div><dt class=\"fx-caps\">{}</dt><dd>{}</dd></div><div><dt class=\"fx-caps\">{}</dt><dd>{}</dd></div>\
         <div><dt class=\"fx-caps\">{}</dt><dd>{}</dd></div></dl></div><div class=\"fx-wrap ix-close\">\
         <h2 id=\"rmhf-close\" class=\"ix-close-title\">{}</h2><div class=\"ix-acts\">{}{}</div></div></section></div>",
        e(t.s("home.studio.title", "Dress a figure of your own.")),
        e(t.s(
            "home.studio.body",
            "The studio is the fitting room: a figure on a turntable you can make taller, broader or more tapered, the whole wardrobe on a rail beside it, and every dye. Turn it, drag it, and poke it to send a ripple across the outfit."
        )),
        link("/rmh-fashion/studio", "fx-btn fx-btn-solid", studio),
        e(t.s("home.facts.garments-label", "Garments and accessories")),
        GARMENTS.len(),
        e(t.s("home.facts.dyes-label", "Dyes")),
        SWATCHES.len(),
        e(t.s("home.facts.height-label", "Figure height, in centimetres")),
        e(heights),
        e(t.s("home.close.title", "Come to the salon, or bring the salon to you.")),
        link("/rmh-fashion/appointments", "fx-btn fx-btn-solid", t.s("book-fitting", "Book a fitting")),
        link("/rmh-fashion/maison", "fx-btn", t.s("home.close.maison", "Meet the maison")),
    ));
    out
}
