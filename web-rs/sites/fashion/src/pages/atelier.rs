//! `/rmh-fashion/atelier`, "The cutting mat" (`AtelierPage.tsx`). Six worksheets are drawn inline, one per step; the
//! script copies the one the reader is at into the panel beside them.

use std::fmt::Write;

use site_ui::i18n::use_t;

use super::frame::a;
use crate::data::{self, DEFAULT_FIGURE, HEIGHT_MAX, HEIGHT_MIN, Outfit};
use crate::html::e;
use crate::plate::{self, Body, N};

const DYES: [[&str; 3]; 3] = [["rose", "sky", "bone"], ["sky", "bone", "rose"], ["bone", "rose", "sky"]];

/// The plate at each step: bare, then a shirt, a jumper, a coat, a parka that evicts the coat, then re-dyed.
fn step_outfits(dyes: usize) -> [Outfit; 6] {
    let bare = Outfit { figure: DEFAULT_FIGURE, tone: "sand", worn: Vec::new() };
    let shirt = bare.clone().wear("shirt").wear("trousers").wear("dress-shoes");
    let jumper = shirt.clone().wear("jumper");
    let coat = jumper.clone().wear("coat");
    let parka = coat.clone().wear("parka");
    let [x, y, z] = DYES[dyes];
    let dyed = parka.clone().dye("parka", x).dye("jumper", y).dye("trousers", z);
    [bare, shirt, jumper, coat, parka, dyed]
}

/// Shared defs: the chalk grain and the pencil hatch.
const DEFS: &str = concat!(
    r##"<svg class="at-defs" width="0" height="0" aria-hidden="true" focusable="false" style="position:absolute"><defs>"##,
    r##"<filter id="at-chalk" x="-5%" y="-5%" width="110%" height="110%" color-interpolation-filters="sRGB">"##,
    r##"<feTurbulence type="fractalNoise" baseFrequency="0.55" numOctaves="2" seed="3" result="n"></feTurbulence>"##,
    r##"<feDisplacementMap in="SourceGraphic" in2="n" scale="2.4" xChannelSelector="R" yChannelSelector="G" result="d"></feDisplacementMap>"##,
    r##"<feTurbulence type="fractalNoise" baseFrequency="1.4" numOctaves="1" seed="9" result="g"></feTurbulence>"##,
    r##"<feColorMatrix in="g" type="matrix" values="0 0 0 0 0  0 0 0 0 0  0 0 0 0 0  0 0 0 2.6 -0.55" result="grain"></feColorMatrix>"##,
    r##"<feComposite in="d" in2="grain" operator="in"></feComposite></filter>"##,
    r##"<pattern id="at-hatch" width="5" height="5" patternUnits="userSpaceOnUse" patternTransform="rotate(40)">"##,
    r##"<path d="M0 0V5" stroke="#22141c" stroke-width="0.7" opacity="0.5"></path></pattern></defs></svg>"##,
);

fn text(x: f64, y: f64, anchor: &str, words: impl AsRef<str>) -> String {
    format!(
        "<text x=\"{}\" y=\"{}\" text-anchor=\"{anchor}\" font-size=\"12\" class=\"at-ctext\">{}</text>",
        N(x),
        N(y),
        e(words)
    )
}

/// The chalk on the mat, in plate coordinates. One group per step; CSS shows the live one.
fn chalk_marks(outfit: &Outfit) -> String {
    let t = use_t("c-rmhfashion");
    let b = Body::new(outfit);
    let (top, floor) = (30.4, 417.5);
    let cm = data::round(outfit.figure.height * 100.0);
    let per = ((floor - top) / cm) * 5.0;
    let mut tape = String::new();
    let mut nums = String::new();
    let mut i = 0;
    while f64::from(i) * per <= floor - top + 0.1 {
        let y = floor - f64::from(i) * per;
        let long = i % 5 == 0;
        let _ = write!(tape, "<path d=\"M{} {y:.1}H-20\"></path>", -20 - if long { 9 } else { 5 });
        if long && i > 0 {
            nums.push_str(&text(-33.0, y + 3.4, "end", (i * 5).to_string()));
        }
        i += 1;
    }
    let mm = |id| data::mm(id);
    let (shirt, jumper, coat) = (mm("shirt"), mm("jumper"), mm("coat"));
    let sc = 2.4;
    let l = 194.0;
    let ln = N(l);
    let at = |dx: f64, y: f64, words: &str| text(l + dx, y, "start", words);
    let with = |key, english, var: &str, value: &dyn std::fmt::Display| t.with(key, english, &[(var, value)]);
    // One step's marks: strokes through the grain filter, lettering clean beside them.
    let group = |n: u32, strokes: String, texts: Vec<String>| {
        format!(
            "<g class=\"at-cs\" data-cs=\"{n}\"><g filter=\"url(#at-chalk)\" fill=\"none\" stroke=\"var(--at-chalk)\" \
             stroke-width=\"1.7\" stroke-linecap=\"round\" stroke-linejoin=\"round\">{strokes}</g>{}</g>",
            texts.concat()
        )
    };
    let path = |d: String| format!("<path d=\"{d}\"></path>");
    let shoulder = b.tx(-1.0, 100.0, 0.0)[1];
    let mut out = format!(
        "<g transform=\"{}\"><g filter=\"url(#at-chalk)\" fill=\"none\" stroke=\"var(--at-chalk)\" stroke-width=\"1.7\" \
         stroke-linecap=\"round\"><path d=\"M-20 {top}V{floor}\"></path>{tape}<path d=\"M-20 {top}H12M-20 {floor}H12\" \
         stroke-dasharray=\"1 5\"></path></g>{nums}{}",
        plate::transform(plate::scale(outfit)),
        text(-20.0, top - 8.0, "end", with("atelier.ws.height", "{{cm}} cm", "cm", &N(cm)))
    );
    out.push_str(&group(
        0,
        path(format!("M{ln} {top}h20M{ln} {}h20M{ln} 170h20M{ln} 214h20M{ln} 304h20", N(shoulder))),
        vec![
            at(28.0, top + 4.0, t.s("atelier.ws.head", "head")),
            at(28.0, 104.0, t.s("atelier.ws.shoulder", "shoulder")),
            at(28.0, 174.0, t.s("atelier.ws.waist", "waist")),
            at(28.0, 218.0, t.s("atelier.ws.hip", "hip")),
            at(28.0, 308.0, t.s("atelier.ws.knee", "knee")),
            at(0.0, 352.0, &with("atelier.ws.build", "build {{n}}", "n", &format!("{:.2}", outfit.figure.build))),
            at(0.0, 370.0, &with("atelier.ws.taper", "taper {{n}}", "n", &format!("{:.2}", outfit.figure.taper))),
        ],
    ));
    out.push_str(&group(
        1,
        path(format!("M{ln} {}q8 0 8 8V206q0 8 -8 8", N(shoulder - 2.0)))
            + &path(format!("M{ln} 220q8 0 8 8v156q0 8 -8 8")),
        vec![
            at(16.0, 146.0, t.s("atelier.ws.shirt", "shirt")),
            at(16.0, 162.0, t.s("atelier.ws.torso-arms", "torso + arms")),
            at(16.0, 178.0, &with("atelier.ws.mm", "{{mm}} mm", "mm", &shirt)),
            at(16.0, 296.0, t.s("atelier.ws.trousers", "trousers")),
            at(16.0, 312.0, t.s("atelier.ws.legs", "thighs + shins")),
        ],
    ));
    let (s, j) = (f64::from(shirt) * sc, f64::from(jumper) * sc);
    out.push_str(&group(
        2,
        format!(
            "<path d=\"M{ln} 218h{}M{ln} 244h{}\" stroke-width=\"5\"></path><path d=\"M{} 258v14M{} 258v14M{} 265H{}\"></path>",
            N(s),
            N(j),
            N(l + s),
            N(l + j),
            N(l + s),
            N(l + j)
        ),
        vec![
            at(0.0, 210.0, &with("atelier.ws.shirt-mm", "shirt {{mm}} mm", "mm", &shirt)),
            at(0.0, 236.0, &with("atelier.ws.jumper-mm", "jumper {{mm}} mm", "mm", &jumper)),
            at(0.0, 292.0, &with("atelier.ws.diff", "{{diff}} mm", "diff", &(jumper - shirt))),
            at(0.0, 308.0, t.s("atelier.ws.between", "between them")),
        ],
    ));
    out.push_str(&group(
        3,
        format!("<path d=\"M{ln} 218h{}\" stroke-width=\"5\"></path>", N(f64::from(coat) * 1.5)),
        vec![
            at(0.0, 210.0, &with("atelier.ws.coat-mm", "coat {{mm}} mm", "mm", &coat)),
            at(0.0, 246.0, t.s("atelier.ws.stations", "8 to 26 stations")),
            at(0.0, 261.0, t.s("atelier.ws.per-segment", "a segment,")),
            at(0.0, 276.0, t.s("atelier.ws.loft", "lofted through")),
            at(0.0, 291.0, t.s("atelier.ws.rings", "the rings")),
        ],
    ));
    out.push_str(&group(
        4,
        format!("<path d=\"M{ln} 128l30 30M{} 128l-30 30\" stroke-width=\"2.4\"></path>", N(l + 30.0)),
        vec![
            at(0.0, 176.0, t.s("atelier.ws.coat-off", "coat")),
            at(0.0, 192.0, t.s("atelier.ws.rail", "back on the rail")),
            at(0.0, 236.0, t.s("atelier.ws.parka-on", "parka")),
            at(0.0, 252.0, t.s("atelier.ws.outer", "outer layer")),
            at(0.0, 286.0, t.s("atelier.ws.slot", "one place,")),
            at(0.0, 301.0, t.s("atelier.ws.thing", "one thing")),
        ],
    ));
    let circles: String = (0..3)
        .map(|i| format!("<circle cx=\"{}\" cy=\"150\" r=\"11\"></circle>", N(l + 10.0 + f64::from(i) * 28.0)))
        .collect();
    out.push_str(&group(
        5,
        circles,
        vec![
            at(0.0, 190.0, t.s("atelier.ws.dyes", "twelve fixed dyes,")),
            at(0.0, 206.0, t.s("atelier.ws.same-shape", "the shape unchanged")),
        ],
    ));
    out.push_str("</g>");
    out
}

/// Pencil on the paper, in plate coordinates.
fn pencil_marks(outfits: &[Outfit; 6], step: usize) -> String {
    let outfit = &outfits[step];
    let b = Body::new(outfit);
    let pencil = "fill=\"none\" stroke=\"#22141c\" stroke-width=\"0.7\" stroke-linecap=\"round\" opacity=\"0.75\"";
    let paths = |ds: Vec<String>, extra: &str| -> String {
        ds.iter().map(|d| format!("<path d=\"{d}\"{extra}></path>")).collect()
    };
    match step {
        0 => format!(
            "<g {pencil} stroke-dasharray=\"2 3\"><path d=\"M24 30.4H178M24 100H178M24 170H178M24 214H178M24 304H178\"></path></g>"
        ),
        1 => {
            let hatch = " fill=\"url(#at-hatch)\"";
            format!(
                "<g>{}{}</g>",
                paths(plate::outline(outfit, "shirt"), hatch),
                paths(plate::outline(outfit, "trousers"), hatch)
            )
        }
        2 => {
            let y = 190.0;
            let inner = b.tx(-1.0, y, 1.8);
            let c = b.tx(-1.0, y, 4.4);
            format!(
                "<g fill=\"none\" stroke=\"#22141c\" stroke-width=\"0.7\" stroke-linecap=\"round\" opacity=\"0.9\">\
                 <path d=\"M{} {}H{}\" stroke-width=\"1.2\"></path><path d=\"M{} {}V{}M{} {}V{}\"></path></g>",
                N(c[0] - 7.0),
                N(c[1]),
                N(inner[0] + 0.5),
                N(c[0] - 7.0),
                N(c[1] - 4.0),
                N(c[1] + 4.0),
                N(inner[0] + 0.5),
                N(c[1] - 4.0),
                N(c[1] + 4.0)
            )
        }
        3 => {
            let mut rows = String::new();
            let mut y: f64 = 108.0;
            while y < 300.0 {
                let o = 5.2 + (11.0 * (y - 190.0).max(0.0)) / 116.0;
                let (l, r) = (b.tx(-1.0, y, o), b.tx(1.0, y, o));
                let _ = write!(
                    rows,
                    "<path d=\"M{} {}Q{} {} {} {}\"></path>",
                    N(l[0]),
                    N(l[1]),
                    N((l[0] + r[0]) / 2.0),
                    N(l[1] + 6.0),
                    N(r[0]),
                    N(r[1])
                );
                y += 16.0;
            }
            format!("<g {pencil} stroke-dasharray=\"1.5 2.5\">{rows}</g>")
        }
        // The coat that went back on the rail, as a ghost.
        4 => format!(
            "<g fill=\"none\" stroke=\"#22141c\" stroke-width=\"0.9\" stroke-linecap=\"round\" opacity=\"0.75\" \
             stroke-dasharray=\"4 3\">{}</g>",
            paths(plate::outline(&outfits[3], "coat"), "")
        ),
        _ => String::new(),
    }
}

fn captions() -> [&'static str; 6] {
    let t = use_t("c-rmhfashion");
    [
        t.s("atelier.s1.caption", "The figure, bare: 175 cm, build and taper at the middle."),
        t.s("atelier.s2.caption", "A shirt, trousers and shoes go on."),
        t.s("atelier.s3.caption", "A jumper, outside the shirt by the difference in their thickness."),
        t.s("atelier.s4.caption", "A coat to the knee, lofted over everything beneath it."),
        t.s("atelier.s5.caption", "The parka goes on; the coat goes back on the rail."),
        t.s("atelier.s6.caption", "The same outfit in rose, sky and bone."),
    ]
}

fn sheet_plate(outfits: &[Outfit; 6], step: usize) -> String {
    plate::plate(&outfits[step], Some(captions()[step]), Some(&pencil_marks(outfits, step)))
}

fn worksheet(outfits: &[Outfit; 6], step: usize, class: &str) -> String {
    format!(
        "<figure class=\"at-ws{class}\" data-step=\"{step}\"><div class=\"at-mat\"><div class=\"at-paper\">{}</div>\
         <svg class=\"at-chalk\" viewBox=\"-56 0 350 440\" aria-hidden=\"true\" focusable=\"false\">{}</svg></div>\
         <figcaption class=\"at-cap fx-caps\">{}</figcaption></figure>",
        sheet_plate(outfits, step),
        chalk_marks(&outfits[step]),
        e(captions()[step])
    )
}

/// A roman numeral as chalk strokes.
fn numeral(n: usize) -> String {
    const STROKES: [&[&str]; 6] = [
        &["30 8V52"],
        &["22 8V52", "38 8V52"],
        &["16 8V52", "30 8V52", "44 8V52"],
        &["10 8V52", "24 8L36 52L48 8"],
        &["16 8L30 52L44 8"],
        &["10 8L22 52L34 8", "46 8V52"],
    ];
    let paths: String = STROKES[n].iter().map(|d| format!("<path d=\"M{d}\" pathLength=\"1\"></path>")).collect();
    format!(
        "<svg class=\"at-num\" viewBox=\"0 0 60 60\" aria-hidden=\"true\" focusable=\"false\"><g filter=\"url(#at-chalk)\" \
         fill=\"none\" stroke=\"var(--at-chalk)\" stroke-width=\"4.5\" stroke-linecap=\"round\" stroke-linejoin=\"round\">{paths}</g></svg>"
    )
}

const UNDERLINE: &str = r#"<svg class="at-rule" viewBox="0 0 300 12" preserveAspectRatio="none" aria-hidden="true" focusable="false"><path d="M2 7C60 3 120 9 180 5S270 6 298 4" pathLength="1" fill="none" stroke="var(--at-chalk)" stroke-width="3" stroke-linecap="round" filter="url(#at-chalk)"></path></svg>"#;

const STRIKE: &str = r#"<svg class="at-strike" viewBox="0 0 40 40" aria-hidden="true" focusable="false"><path d="M6 8L34 34M34 8L6 34" fill="none" stroke="var(--at-chalk)" stroke-width="4.5" stroke-linecap="round" filter="url(#at-chalk)"></path></svg>"#;

fn steps() -> [(&'static str, String); 6] {
    let t = use_t("c-rmhfashion");
    let (min, max) = (N(data::round(HEIGHT_MIN * 100.0)), N(data::round(HEIGHT_MAX * 100.0)));
    [
        (
            t.s("atelier.s1.title", "Take the measure"),
            t.with(
                "atelier.s1.body",
                "Three numbers make the figure: height from {{min}} to {{max}} centimetres, build, and taper, which widens the shoulders and narrows the waist about their midpoint. Every landmark, from the chin to the knee, is a fraction of the height, in the seven-and-a-half-head proportions figure drawing has used for centuries, so the whole body moves together.",
                &[("min", &min), ("max", &max)],
            )
            .into_owned(),
        ),
        (
            t.s("atelier.s2.title", "Name what it covers"),
            t.with(
                "atelier.s2.body",
                "A pattern here is a sentence, not a drawing. A shirt is the torso from 14 per cent of its length up, and both arms to 92 per cent of the forearm, {{mm}} millimetres off the skin. Trousers are the lower third of the torso, the thighs, and the shins to 96 per cent of their length. Nothing says what the shirt looks like; the body it is put on says that.",
                &[("mm", &data::mm("shirt"))],
            )
            .into_owned(),
        ),
        (
            t.s("atelier.s3.title", "Give it a thickness"),
            t.with(
                "atelier.s3.body",
                "The jumper sits {{jumper}} millimetres off the skin, the shirt {{shirt}}. That gap is the whole of the layering system: the jumper is drawn outside the shirt because it is outside the shirt, and no list anywhere says so.",
                &[("jumper", &data::mm("jumper")), ("shirt", &data::mm("shirt"))],
            )
            .into_owned(),
        ),
        (
            t.s("atelier.s4.title", "Loft the cloth"),
            t.with(
                "atelier.s4.body",
                "Along each body segment the atelier sets between 8 and 26 stations, takes the body’s cross-section at each, pushes it out by the garment’s thickness and lofts a surface through the rings. A coat is that, at {{mm}} millimetres, over the torso, both arms and the top of the thighs widened and flared for the skirt of the coat.",
                &[("mm", &data::mm("coat"))],
            )
            .into_owned(),
        ),
        (
            t.s("atelier.s5.title", "One place, one thing"),
            t.s(
                "atelier.s5.body",
                "The coat and the parka both claim the outer layer, so putting the parka on takes the coat off. It is the rule every dressing room already has, and it is the only rule: everything else the wardrobe does follows from it and from the millimetres.",
            )
            .to_owned(),
        ),
        (
            t.s("atelier.s6.title", "Dye it, then poke it"),
            t.s(
                "atelier.s6.body",
                "Twelve fixed dyes, re-applied to any worn piece without changing its shape. Then the ripple: every surface on the figure measures its distance from the same point on the chest, so one poke sends one wave across the body and everything on it, instead of each garment ringing on its own.",
            )
            .to_owned(),
        ),
    ]
}

/// The sewing notions of the tray: the script's shapes, in this order, and their colours.
const NOTION_COLOURS: [&str; 6] = ["#d98c98", "#d3e4d9", "#a5624a", "#fffaf3", "#a5624a", "#94414f"];

pub fn draw(here: &str) -> String {
    let t = use_t("c-rmhfashion");
    let outfits = step_outfits(0);
    let dye_name = |dye: &str| match dye {
        "rose" => t.s("atelier.dye-rose", "Rose"),
        "sky" => t.s("atelier.dye-sky", "Sky"),
        _ => t.s("atelier.dye-bone", "Bone"),
    };
    let dyes: String = DYES
        .iter()
        .enumerate()
        .map(|(k, set)| {
            format!(
                "<button type=\"button\" class=\"at-dye\" aria-pressed=\"{}\"><span class=\"at-dye-chip\" aria-hidden=\"true\" \
                 style=\"background:var(--rmhfash-swatch-{})\"></span>{}</button>",
                k == 0,
                set[0],
                e(t.with("atelier.dye-set", "Parka in {{dye}}", &[("dye", &dye_name(set[0]).to_lowercase())]))
            )
        })
        .collect();
    // The dyed step's plate in each dye set, for the script to put in.
    let dyed: String = (0..DYES.len())
        .map(|k| format!("<template data-dye=\"{k}\">{}</template>", sheet_plate(&step_outfits(k), 5)))
        .collect();
    let items: String = steps()
        .iter()
        .enumerate()
        .map(|(i, (title, body))| {
            let group = if i == 5 {
                format!(
                    "<div class=\"at-dyes\" role=\"group\" aria-label=\"{}\">{dyes}</div>{dyed}",
                    e(t.s("atelier.dye-group", "Dye the outfit"))
                )
            } else {
                String::new()
            };
            format!(
                "<li class=\"at-step\" data-step-i=\"{i}\"{}>{}<div class=\"at-step-copy\"><h2 class=\"at-step-title\">{}</h2>\
                 <p class=\"at-step-body\">{}</p>{group}</div>{}</li>",
                if i == 0 { " data-on=\"true\"" } else { "" },
                numeral(i),
                e(title),
                e(body),
                worksheet(&outfits, i, " at-inline")
            )
        })
        .collect();
    let notions = [
        t.s("atelier.notion-spool", "Spool of rose silk"),
        t.s("atelier.notion-thimble", "Celadon thimble"),
        t.s("atelier.notion-ring", "Gilt tape ring"),
        t.s("atelier.notion-pearl", "Pearl button"),
        t.s("atelier.notion-stud", "Gold stud"),
        t.s("atelier.notion-needle", "Needle case"),
    ];
    let fallback: String = notions.iter().map(|n| format!("<li>{}</li>", e(n))).collect();
    let legend: String = notions
        .iter()
        .zip(NOTION_COLOURS)
        .map(|(n, colour)| format!("<li style=\"--vfx-mom-c:{colour}\">{}</li>", e(n)))
        .collect();
    let role = |name: &str, what: &str| format!("<li><h3>{}</h3><p>{}</p></li>", e(name), e(what));
    let roles = [
        role(
            t.s("atelier.agent-cutter", "Cutter"),
            t.s("atelier.role-cutter", "Writes the sentence: which parts of the body, how far off the skin."),
        ),
        role(
            t.s("atelier.agent-fitter", "Fitter"),
            t.s("atelier.role-fitter", "Puts it on the figure and lets the figure decide how it hangs."),
        ),
        role(
            t.s("atelier.agent-dyer", "Dyer"),
            t.s("atelier.role-dyer", "Picks one of twelve fixed dyes and never touches the shape."),
        ),
    ]
    .concat();
    let refusals: String = [
        (
            t.s("atelier.craft-1.title", "No second pattern for a second size."),
            t.s(
                "atelier.craft-1.body",
                "One entry per garment fits every figure from the shortest to the tallest, because the entry never mentions a size.",
            ),
        ),
        (
            t.s("atelier.craft-2.title", "No drawing order to maintain."),
            t.s(
                "atelier.craft-2.body",
                "Layers sort by their thickness. A new garment finds its own place in the stack the moment it has a number.",
            ),
        ),
        (
            t.s("atelier.craft-3.title", "No colour that changes with the lights."),
            t.s(
                "atelier.craft-3.body",
                "The dyes are fixed values, read by the swatch and the cloth alike, so what you picked is what you get.",
            ),
        ),
    ]
    .iter()
    .map(|(h, p)| format!("<li>{STRIKE}<div><h3>{}</h3><p>{}</p></div></li>", e(h), e(p)))
    .collect();
    let mut out = format!(
        "<div class=\"at\" data-active=\"0\">{DEFS}<header class=\"at-head fx-wrap\"><h1 class=\"at-title\">{}</h1>{UNDERLINE}\
         <p class=\"at-lede\">{}</p></header><section class=\"at-work fx-wrap\" aria-label=\"{}\">\
         <div class=\"at-panel\" aria-hidden=\"true\">{}</div><ol class=\"at-steps\">{items}</ol></section>",
        e(t.s("atelier.title", "From a body to a garment")),
        e(t.s(
            "atelier.lede",
            "There is no garment geometry anywhere in this house, only body geometry with an offset. Here is how a figure is measured, covered, thickened, lofted, dressed and dyed, one step at a time."
        )),
        e(t.s("atelier.steps-label", "Six steps")),
        worksheet(&outfits, 0, ""),
    );
    let _ = write!(
        out,
        "<section class=\"at-trays fx-wrap\" aria-labelledby=\"rmhf-notions\"><div class=\"at-trays-head\">\
         <h2 id=\"rmhf-notions\" class=\"at-h2\">{}</h2></div><div class=\"vfx-mom at-tray\" role=\"group\" aria-label=\"{}\" \
         data-vfx=\"momentum\"><div class=\"vfx-mom-stage\"><div class=\"vfx-mom-fallback\"><ul class=\"at-notions\">{fallback}</ul>\
         </div></div><ul class=\"vfx-mom-legend vfx-sr-only\">{legend}</ul></div></section>",
        e(t.s("atelier.notions-title", "Pick them up, throw them, watch them settle.")),
        e(t.s("atelier.notions-label", "A tray of sewing notions you can drag and throw")),
    );
    let _ = write!(
        out,
        "<section class=\"at-roles fx-wrap\" aria-labelledby=\"rmhf-roles\"><h2 id=\"rmhf-roles\" class=\"at-h2\">{}</h2>\
         <ul class=\"at-role-list\">{roles}</ul></section><section class=\"at-refuse fx-wrap\" aria-labelledby=\"rmhf-craft\">\
         <h2 id=\"rmhf-craft\" class=\"at-h2\">{}</h2><ul class=\"at-refusals\">{refusals}</ul>{}</section></div>",
        e(t.s("atelier.roles-title", "Three pairs of hands")),
        e(t.s("atelier.craft-title", "What the studio refuses to do")),
        a(here, "/rmh-fashion/studio", "fx-btn fx-btn-solid at-go", "", &e(t.s("home.cta-studio", "Enter the studio"))),
    );
    out
}
