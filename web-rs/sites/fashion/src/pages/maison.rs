//! `/rmh-fashion/maison`, "The house paper" (`MaisonPage.tsx`).

use std::collections::BTreeSet;

use site_ui::i18n::use_t;

use super::frame::a;
use super::labels;
use crate::data::{COLLECTIONS, GARMENTS, SWATCHES};
use crate::html::e;

/// The house's lining for each dye.
fn lining(dye: &str) -> &'static str {
    match dye {
        "ink" => "sand",
        "bone" => "indigo",
        "slate" => "rose",
        "sand" => "ink",
        "clay" => "sky",
        "moss" => "bone",
        "sky" => "clay",
        "indigo" => "ochre",
        "plum" => "sand",
        "rose" => "moss",
        "ochre" => "plum",
        _ => "bone",
    }
}

fn dye_book() -> String {
    let t = use_t("c-rmhfashion");
    let name = |s: &'static str| labels::swatch(s).unwrap_or(s);
    let lined =
        |s: &'static str| t.with("maison.fan-lining", "Lined in {{dye}}.", &[("dye", &name(lining(s)).to_lowercase())]);
    let fan: String = SWATCHES
        .iter()
        .enumerate()
        .map(|(i, &s)| {
            let rose = s == "rose";
            format!(
                "<li style=\"--i:{i}\"><button type=\"button\" class=\"mf-sw\" style=\"--dye:var(--rmhfash-swatch-{s});\
                 --lining:var(--rmhfash-swatch-{})\" aria-pressed=\"{rose}\" aria-label=\"{}\" tabindex=\"{}\" \
                 data-lined=\"{}\"></button></li>",
                lining(s),
                e(name(s)),
                if rose { 0 } else { -1 },
                e(lined(s))
            )
        })
        .collect();
    let ledger: String = SWATCHES
        .iter()
        .map(|&s| {
            format!(
                "<li><span class=\"mf-chip\" aria-hidden=\"true\" style=\"background:var(--rmhfash-swatch-{s})\"></span>\
                 <span>{}</span><span class=\"mf-leader\" aria-hidden=\"true\"></span><span class=\"mf-lined\">{}</span></li>",
                e(name(s)),
                e(name(lining(s)))
            )
        })
        .collect();
    format!(
        "<div class=\"mf-book\"><ul class=\"mf-fan\" aria-label=\"{}\">{fan}</ul><p class=\"mf-caption\" aria-live=\"polite\">\
         <span class=\"mf-cap-name\">{}</span><span class=\"mf-cap-hex fx-caps\"></span><span class=\"mf-cap-lining\">{}</span></p>\
         <ul class=\"mf-ledger\" aria-label=\"{}\">{ledger}</ul></div>",
        e(t.s("maison.dyes-list", "The twelve house dyes")),
        e(name("rose")),
        e(lined("rose")),
        e(t.s("maison.fan-ledger", "Each dye and its lining")),
    )
}

pub fn draw(here: &str) -> String {
    let t = use_t("c-rmhfashion");
    // Every place on the body that holds one thing.
    let slots = GARMENTS.iter().flat_map(|g| g.slots.split(' ')).collect::<BTreeSet<_>>().len();
    let rules = [
        (
            "I",
            t.s("maison.rule-1.title", "The body comes first."),
            t.s(
                "maison.rule-1.body",
                "A garment here is a list of the body parts it covers and how far along each one: a short sleeve is the upper arm to 48 per cent of its length, a skirt is the top half of the thigh widened to one and a half times itself and flared 50 millimetres at the hem. The figure is drawn to classical seven-and-a-half-head proportions, and the clothes take their shape from it.",
            )
            .into(),
        ),
        (
            "II",
            t.s("maison.rule-2.title", "Thickness is the order of dressing."),
            t.s(
                "maison.rule-2.body",
                "Every garment carries one number, its distance off the skin, from 4 millimetres for a ring to 60 for a backpack. The layers are sorted by it. Nobody keeps a list of what goes over what; the millimetres decide.",
            )
            .into(),
        ),
        (
            "III",
            t.s("maison.rule-3.title", "One place holds one thing."),
            t.with(
                "maison.rule-3.body",
                "The body has {{slots}} places a garment can claim: the head, the neck, the base layer, the outer layer, the feet and the rest. Putting a coat on takes the jacket off, because both want the outer layer. A dress claims two places, the body and the legs, so it sends the skirt and the shirt back to the rail.",
                &[("slots", &slots)],
            ),
        ),
    ];
    let rules: String = rules
        .iter()
        .map(|(n, title, body)| {
            format!(
                "<li><span class=\"mf-num\" aria-hidden=\"true\">{n}</span><h3 class=\"mf-rule-title\">{}</h3>\
                 <p class=\"mf-text\">{}</p></li>",
                e(title),
                e(body)
            )
        })
        .collect();
    let numbers: String = [
        (GARMENTS.len(), t.s("maison.num.garments", "garments and accessories on the rail")),
        (SWATCHES.len(), t.s("maison.num.dyes", "dyes in the dye book")),
        (slots, t.s("maison.num.slots", "places on the body that hold one thing")),
        (COLLECTIONS.len(), t.s("maison.num.collections", "collections")),
        (COLLECTIONS.iter().map(|c| c.looks.len()).sum(), t.s("maison.num.looks", "looks, each one dressable in 3D")),
        (3, t.s("maison.num.controls", "controls: the figure, the wardrobe, the dye")),
    ]
    .iter()
    .map(|(value, label)| format!("<div><dt>{}</dt><dd>{value}</dd></div>", e(label)))
    .collect();
    let room = |to: &str, name: &str, text: &str| {
        let inner = format!("<span class=\"mf-room-name\">{}</span><span>{}</span>", e(name), e(text));
        format!("<li>{}</li>", a(here, to, "mf-room", "", &inner))
    };
    let rooms = [
        room(
            "/rmh-fashion/atelier",
            t.s("nav.atelier", "Atelier"),
            t.s("maison.room-atelier", "How a garment is made from a body, in six steps."),
        ),
        room(
            "/rmh-fashion/studio",
            t.s("nav.studio", "Studio"),
            t.s("maison.room-studio", "The fitting room: a figure you design and the whole wardrobe, in 3D."),
        ),
        room(
            "/rmh-fashion/lookbook",
            t.s("nav.lookbook", "Lookbook"),
            t.s("maison.room-lookbook", "All sixteen looks hung salon-style, floor to ceiling."),
        ),
        room(
            "/rmh-fashion/appointments",
            t.s("footer.appointments", "Salons and appointments"),
            t.s("maison.room-salons", "Three salons and a fitting book."),
        ),
    ]
    .concat();
    let mut out = format!(
        "<div class=\"mf\"><header class=\"mf-mast fx-wrap\"><h1 class=\"mf-headline\">{}</h1><div class=\"mf-intro\">\
         <p class=\"mf-lede\">{}</p><p class=\"mf-sign\" aria-hidden=\"true\">RMH Fashion</p></div></header>\
         <section class=\"mf-rules fx-wrap\" aria-labelledby=\"rmhf-rules\"><h2 id=\"rmhf-rules\" class=\"fx-caps mf-kicker\">{}</h2>\
         <ol class=\"mf-cols\">{rules}</ol></section>",
        e(t.s("maison.title", "A house with three rules")),
        e(t.s(
            "maison.lede",
            "RMH Fashion is the couture house of RMH Studios. It makes clothes the way a tailor measures: the person first, then the cloth, then the thickness of the cloth. Everything else on this site follows from three rules."
        )),
        e(t.s("maison.rules-title", "The rules of the house")),
    );
    out.push_str(&format!(
        "<section class=\"mf-numbers fx-wrap\" aria-labelledby=\"rmhf-numbers\"><div class=\"mf-numbers-copy\">\
         <h2 id=\"rmhf-numbers\" class=\"mf-h2\">{}</h2><dl class=\"mf-sheet\">{numbers}</dl></div>\
         <figure class=\"mf-ancestor fx-mount\"><div class=\"fx-mount-frame\"><img src=\"/rmh-fashion/specimen/robe-francaise.webp\" \
         width=\"455\" height=\"625\" alt=\"{}\" loading=\"lazy\" decoding=\"async\"></div><figcaption>\
         <span class=\"fx-caps\">{}</span>{}</figcaption></figure></section>",
        e(t.s("maison.numbers-title", "Counted from the wardrobe itself.")),
        e(t.s("maison.ancestor-alt", "A robe à la française of the 1760s on a dress form, in pale silk with ruffled trim")),
        e(t.s("maison.ancestor-kicker", "The ancestor")),
        e(t.s(
            "maison.ancestor-cap",
            "A robe whose bodice is also a list of parts. Robe à la française, 1760–70, The Metropolitan Museum of Art, Open Access."
        )),
    ));
    out.push_str(&format!(
        "<section class=\"mf-dyes fx-wrap\" aria-labelledby=\"rmhf-dyes\"><div class=\"mf-dyes-copy\">\
         <h2 id=\"rmhf-dyes\" class=\"mf-h2\">{}</h2><p class=\"mf-text\">{}</p><div class=\"mf-lining\">\
         <h3 class=\"mf-rule-title\">{}</h3><p class=\"mf-text\">{}</p></div></div>{}</section>",
        e(t.s("maison.dyes-title", "The dye book")),
        e(t.s(
            "maison.dyes-body-rose",
            "Un rouge reste rouge: a red coat is red in every light. The house dyes are fixed colours, not a theme, so the swatch you choose in the studio and the cloth on the figure are the same value, and turning the lights down never re-dyes anybody’s clothes. The twelfth dye is the house rose, the colour of the house itself."
        )),
        e(t.s("maison.lining-title", "Every outer layer has a second colour underneath.")),
        e(t.s(
            "maison.lining-note",
            "Press a dye to see its lining. In the studio each layer is dyed on its own, so a rose coat can be lined in another colour and the lining shows wherever the coat opens."
        )),
        dye_book(),
    ));
    out.push_str(&format!(
        "<section class=\"mf-rooms fx-wrap\" aria-labelledby=\"rmhf-rooms\"><h2 id=\"rmhf-rooms\" class=\"mf-h2\">{}</h2>\
         <ul class=\"mf-room-list\">{rooms}</ul>{}</section></div>",
        e(t.s("maison.rooms-title", "The rooms of the house")),
        a(here, "/rmh-fashion/collections", "fx-btn fx-btn-solid", "", &e(t.s("home.cta-collections", "See the collections"))),
    ));
    out
}
