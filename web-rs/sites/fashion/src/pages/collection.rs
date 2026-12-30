//! `/rmh-fashion/collections/:id`, "The album sheet" (`CollectionPage.tsx`).

use std::fmt::Write;

use site_ui::i18n::use_t;

use super::copy;
use super::frame::{a, collection_path};
use super::labels;
use crate::data::{self, COLLECTIONS};
use crate::html::e;
use crate::plate::{self, N};

/// The year on each collection's Heideloff plate.
fn year(id: &str) -> u32 {
    match id {
        "galerie-des-glaces" => 1796,
        "petit-trianon" => 1795,
        "fetes-de-nuit" => 1800,
        _ => 1799,
    }
}

pub fn silk(id: &str) -> &'static str {
    match id {
        "galerie-des-glaces" => "/rmh-fashion/silk/glaces.webp",
        "petit-trianon" => "/rmh-fashion/silk/trianon.webp",
        "fetes-de-nuit" => "/rmh-fashion/silk/nuit.webp",
        _ => "/rmh-fashion/silk/orangerie.webp",
    }
}

/// Twenty-four points of rose for the fireworks of Fêtes de nuit, `grow` px larger than their own size.
fn stars(class: &str, grow: u32) -> String {
    let dots: String = (0..24u32)
        .map(|i| {
            let size = 2 + (i % 3) + grow;
            format!(
                "<i style=\"left:{}%;top:{}%;width:{size}px;height:{size}px;animation-delay:{}ms\"></i>",
                (i * 37 + 11) % 97,
                (i * 53 + 7) % 91,
                (i * 70) % 900
            )
        })
        .collect();
    format!("<span class=\"{class}\" aria-hidden=\"true\">{dots}</span>")
}

pub fn draw(here: &str, id: &str) -> String {
    let t = use_t("c-rmhfashion");
    let at = COLLECTIONS.iter().position(|c| c.id == id).unwrap_or(0);
    let c = &COLLECTIONS[at];
    let next = COLLECTIONS[(at + 1) % COLLECTIONS.len()].id;
    let words = copy::collection(c.id);
    let night = c.id == "fetes-de-nuit";
    let (src, width, height) = super::home::picture(c.id);

    // One scale for the whole album, so a look's bars can be compared with the next sheet's: its thickest layer.
    let worn: Vec<_> = c
        .looks
        .iter()
        .map(|l| l.outfit().layered().iter().map(|&(g, s, _)| (g, s, data::mm(g))).collect::<Vec<_>>())
        .collect();
    let outer: Vec<u32> = worn.iter().map(|w| w.iter().map(|w| w.2).max().unwrap_or(0)).collect();
    let scale = outer.iter().copied().max().unwrap_or(1);

    let story: String = words.story.iter().map(|p| format!("<p>{}</p>", e(p))).collect();
    let mut sheets = String::new();
    for (index, look) in c.looks.iter().enumerate() {
        let (name, note) = copy::look(look.id);
        let title = t.with("look.plate-title", "Fashion plate of {{name}}", &[("name", &name)]);
        let rows: String = worn[index]
            .iter()
            .map(|&(garment, dye, mm)| {
                let label = t.with(
                    "look.garment",
                    "{{garment}} in {{dye}}",
                    &[
                        ("garment", &labels::garment(garment).unwrap_or(garment)),
                        ("dye", &labels::swatch(dye).unwrap_or(dye).to_lowercase()),
                    ],
                );
                format!(
                    "<tr><th scope=\"row\">{}</th><td class=\"al-track\"><span class=\"al-bar\" style=\"--w:{}%;\
                     --dye:var(--rmhfash-swatch-{dye})\"></span></td><td class=\"al-mm\">{}</td></tr>",
                    e(label),
                    N(f64::from(mm) / f64::from(scale) * 100.0),
                    e(t.with("home.thick.mm", "{{mm}} mm", &[("mm", &mm)]))
                )
            })
            .collect();
        let figure = t.with(
            "look.figure",
            "Figure {{height}} cm · outermost layer {{mm}} mm off the skin",
            &[("height", &N(data::round(look.height() * 100.0))), ("mm", &outer[index])],
        );
        let _ = write!(
            sheets,
            "<article id=\"{}\" class=\"al-sheet\" style=\"--scale:{scale}\"><div class=\"al-plate-col\">\
             <span class=\"al-no\" aria-hidden=\"true\">{:02}</span><div class=\"al-plate-wrap\">{}{}</div></div>\
             <div class=\"al-tech\"><p class=\"fx-caps al-plate-no\">{} / {}</p><h3 class=\"al-look\">{}</h3>\
             <p class=\"al-note\">{}</p><table class=\"al-ladder\"><caption class=\"fx-caps\">{}</caption><tbody>{rows}</tbody></table>\
             <p class=\"al-fig\">{}</p>{}</div></article>",
            look.id,
            index + 1,
            plate::plate(&look.outfit(), Some(&title), None),
            if night { stars("al-stars", 0) } else { String::new() },
            e(t.with("look.number", "Look {{n}}", &[("n", &(index + 1))])),
            c.looks.len(),
            e(name),
            e(note),
            e(t.s("look.garments-label", "Worn, innermost first")),
            e(figure),
            a(
                here,
                &format!("/rmh-fashion/studio?look={}", look.id),
                "fx-btn fx-btn-solid",
                "",
                &e(t.s("look.dress", "Dress this look in 3D"))
            ),
        );
    }

    let next_words = copy::collection(next);
    let next_to = collection_path(next);
    let mut out = format!(
        "<div class=\"al\" data-album=\"{}\"><div class=\"al-band{}\">{}<header class=\"al-head fx-wrap\">\
         <div class=\"al-head-copy\"><p class=\"fx-caps al-season\">{}</p><h1 class=\"al-title\">{}</h1>\
         <p class=\"al-motto\">{}</p><p class=\"al-lede\">{}</p><p class=\"al-silk fx-caps\">\
         <img src=\"{}\" width=\"40\" height=\"40\" alt=\"\" decoding=\"async\"><span>{}</span></p></div>",
        c.id,
        if night { " fx-night" } else { "" },
        if night { stars("al-stars al-stars-band", 1) } else { String::new() },
        e(words.season),
        e(words.name),
        e(words.motto),
        e(words.lede),
        silk(c.id),
        e(t.with("album.silk", "The silk of {{name}}", &[("name", &words.name)])),
    );
    let _ = write!(
        out,
        "<figure class=\"al-print fx-mount\"><div class=\"al-print-pair fx-mount-frame\"><img src=\"{src}\" width=\"{width}\" \
         height=\"{height}\" alt=\"{}\" decoding=\"async\" fetchpriority=\"high\"></div>\
         <figcaption class=\"al-print-cap\">{}</figcaption></figure></header></div>",
        e(t.s("album.print-alt", "A hand-coloured fashion plate from the 1790s, a lady in a long white dress")),
        e(t.with(
            "album.print-cap",
            "Fashion plate by Nicolaus Heideloff, {{year}}. The Metropolitan Museum of Art, Open Access.",
            &[("year", &year(c.id))]
        )),
    );
    let _ = write!(
        out,
        "<section class=\"al-story fx-wrap\" aria-labelledby=\"rmhf-story\"><h2 id=\"rmhf-story\" class=\"fx-caps al-kicker\">{}</h2>\
         <div class=\"al-story-cols\">{story}</div></section><div class=\"al-sheets\" aria-label=\"{}\" role=\"group\">{sheets}</div>\
         <section class=\"al-next fx-wrap\" aria-labelledby=\"rmhf-next\"><p class=\"fx-caps al-kicker\">{}</p>\
         <h2 id=\"rmhf-next\" class=\"al-next-name\">{}</h2><p class=\"al-motto\">{}</p><div class=\"al-acts\">{}{}</div></section></div>",
        e(t.s("collection.story", "The story")),
        e(t.s("collection.looks-label", "The looks")),
        e(t.s("collection.next", "Next collection")),
        a(here, &next_to, "fx-link", "", &e(next_words.name)),
        e(next_words.motto),
        a(here, &next_to, "fx-btn fx-btn-solid", "", &e(t.s("collections.open", "Open the collection"))),
        a(here, "/rmh-fashion/lookbook", "fx-btn", "", &e(t.s("collection.all-looks", "All sixteen looks"))),
    );
    out
}
