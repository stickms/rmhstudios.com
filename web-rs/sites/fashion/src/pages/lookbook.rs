//! `/rmh-fashion/lookbook`, "The light table" (`LookbookPage.tsx`).

use std::fmt::Write;

use site_ui::i18n::use_t;

use super::collection::silk;
use super::copy;
use super::frame::{a, collection_path};
use super::labels;
use crate::data::{self, COLLECTIONS};
use crate::html::e;
use crate::plate;

/// The hand-drawn ring a frame is marked with: one loop that does not quite close.
const RING: &str = r#"<svg class="lb-ring" viewBox="0 0 100 130" aria-hidden="true" focusable="false" preserveAspectRatio="none"><path d="M52 5C24 3 6 30 6 66c0 40 20 60 46 59 30-1 44-26 43-62C94 30 78 8 46 6c-8-1-14 1-19 3" fill="none" stroke="currentColor" stroke-width="2.6" stroke-linecap="round"></path></svg>"#;

fn frame(here: &str, collection: &str, look: &str, n: usize) -> String {
    let t = use_t("c-rmhfashion");
    let name = copy::look(look).0;
    let outfit = data::outfit(look);
    let worn: Vec<(&str, &str, u32)> =
        outfit.layered().iter().map(|&(g, _, _)| (g, labels::garment(g).unwrap_or(g), data::mm(g))).collect();
    // What the loupe reads out, one line for each garment.
    let reads: Vec<String> = worn.iter().map(|(id, name, mm)| format!("{id}\t{name} {mm} mm")).collect();
    let thick: Vec<String> = worn
        .iter()
        .filter(|w| w.2 >= 10)
        .map(|(_, name, mm)| {
            t.with("lookbook.layer", "{{garment}} {{mm}}", &[("garment", name), ("mm", mm)]).into_owned()
        })
        .collect();
    let no = format!("{n:02}");
    format!(
        "<li class=\"lb-frame\" style=\"--i:{}\"><p class=\"lb-no\" aria-hidden=\"true\">{no}</p>\
         <button type=\"button\" class=\"lb-plate\" aria-pressed=\"false\" aria-label=\"{}\" data-reads=\"{}\">\
         <span class=\"lb-paper\">{}</span></button><div class=\"lb-cap\"><h3 class=\"lb-look\">{}</h3>\
         <p class=\"lb-mm\">{}</p><div class=\"lb-acts\">{}</div></div></li>",
        n - 1,
        e(t.with("lookbook.mark", "Mark frame {{n}}, {{name}}", &[("n", &no), ("name", &name)])),
        e(reads.join("\n")),
        plate::plate(&outfit, None, None),
        a(here, &format!("{}#{look}", collection_path(collection)), "lb-link", "", &e(name)),
        e(thick.join(" · ")),
        a(
            here,
            &format!("/rmh-fashion/studio?look={look}"),
            "lb-link lb-try",
            "",
            &e(t.s("lookbook.try", "Try it on"))
        ),
    )
}

pub fn draw(here: &str) -> String {
    let t = use_t("c-rmhfashion");
    let total: usize = COLLECTIONS.iter().map(|c| c.looks.len()).sum();
    let count = t.s("lookbook.cs.count", "Marked: {{n}} of {{total}}");
    let mut silks = String::new();
    let mut rolls = String::new();
    let mut n = 0;
    for (ci, c) in COLLECTIONS.iter().enumerate() {
        let name = copy::collection(c.id).name;
        let to = collection_path(c.id);
        let inner = format!(
            "<span class=\"lb-silk-mount\"><img src=\"{}\" width=\"256\" height=\"256\" alt=\"\" loading=\"lazy\" decoding=\"async\">\
             </span><span class=\"fx-caps\">{}</span>",
            silk(c.id),
            e(t.with("lookbook.silk-alt", "The silk of {{name}}", &[("name", &name)]))
        );
        let _ = write!(silks, "<li>{}</li>", a(here, &to, "lb-silk", "", &inner));
        let roll =
            t.with("lookbook.cs.roll", "Roll {{n}} · {{name}}", &[("n", &format!("{:02}", ci + 1)), ("name", &name)]);
        let frames: String = c
            .looks
            .iter()
            .map(|l| {
                n += 1;
                frame(here, c.id, l.id, n)
            })
            .collect();
        let _ = write!(
            rolls,
            "<section class=\"lb-roll\" aria-labelledby=\"lb-roll-{id}\"><h2 id=\"lb-roll-{id}\" class=\"lb-edge fx-caps\">{}\
             <span aria-hidden=\"true\">{}</span></h2><ol class=\"lb-strip\">{frames}</ol></section>",
            a(here, &to, "lb-edge-link", "", &e(roll)),
            e(t.s("lookbook.cs.stock", "RMH 400TX 12A")),
            id = c.id,
        );
    }
    let mut out = format!(
        "<div class=\"lb\"><header class=\"lb-head fx-wrap\"><h1 class=\"lb-title\"><span>{}</span> <span>{}</span></h1>\
         <div class=\"lb-legend-wrap\"><div class=\"lb-legend\"><p class=\"fx-caps\">{}</p><ul><li>{}</li><li>{}</li><li>{}</li></ul>\
         <p class=\"lb-count fx-caps\" role=\"status\" data-count=\"{}\" data-total=\"{total}\">{}</p></div></div>\
         <p class=\"lb-lede\">{}</p></header>",
        e(t.s("lookbook.cs.title-1", "Contact")),
        e(t.s("lookbook.cs.title-2", "sheet")),
        e(t.s("lookbook.cs.legend-title", "How to read the sheet")),
        e(t.s("lookbook.cs.legend-1", "Hover a frame: the loupe reads the garment under it.")),
        e(t.s("lookbook.cs.legend-2", "Press a frame to mark it with a grease pencil.")),
        e(t.s("lookbook.cs.legend-3", "Arrow keys move between frames.")),
        e(count),
        e(t.with("lookbook.cs.count", "Marked: {{n}} of {{total}}", &[("n", &0), ("total", &total)])),
        e(t.s(
            "lookbook.cs.lede",
            "Sixteen looks, developed on four rolls, one roll to a collection. Number under each frame is the thickness of every garment in it, in millimetres. Put a loupe on a frame to read the layers, or open a look in its collection and dress it in the studio."
        )),
    );
    let _ = write!(
        out,
        "<section class=\"lb-silks fx-wrap\" aria-labelledby=\"rmhf-silks\"><h2 id=\"rmhf-silks\" class=\"fx-caps lb-silks-h\">{}</h2>\
         <ul class=\"lb-silk-row\">{silks}</ul></section><div class=\"lb-sheet fx-wrap\" role=\"group\" aria-label=\"{}\">{rolls}</div>\
         <section class=\"lb-close fx-wrap\" aria-labelledby=\"rmhf-lb-close\"><h2 id=\"rmhf-lb-close\" class=\"lb-close-h\">{}</h2>\
         <div class=\"lb-close-acts\">{}{}</div></section>\
         <template data-ring>{RING}</template><template data-flag><span class=\"lb-flag fx-caps\">{}</span></template></div>",
        e(t.s("lookbook.cs.silks", "Four silks, mounted")),
        e(t.s("lookbook.wall-label", "All sixteen looks")),
        e(t.s("lookbook.cs.close", "Marked one?")),
        a(here, "/rmh-fashion/appointments", "fx-btn fx-btn-solid", "", &e(t.s("book-fitting", "Book a fitting"))),
        a(here, "/rmh-fashion/studio", "fx-btn", "", &e(t.s("home.cta-studio", "Enter the studio"))),
        e(t.s("lookbook.marked", "Marked")),
    );
    out
}
