//! `/rmh-fashion/studio`, "The fitting viewport" (`StudioPage.tsx` around `FashionStudio.tsx`). The script draws the
//! figure and keeps the controls to the outfit; `?look=<id>` dresses it in a collection look.

use site_ui::i18n::use_t;

use super::{copy, labels};
use crate::data::{self, COLLECTIONS, GARMENTS, Outfit, PRESETS, SWATCHES};
use crate::html::e;

/// `FIGURE_TONES`.
const TONES: [&str; 6] = ["bone", "sand", "clay", "ochre", "slate", "ink"];

/// The wardrobe by category, head down to feet.
const CATEGORIES: [(&str, &str); 10] = [
    ("headwear", "cap beanie bucket-hat headband hood"),
    ("eyewear", "glasses sunglasses"),
    ("top", "tank-top t-shirt long-sleeve-tee polo-shirt shirt blouse"),
    ("midlayer", "jumper hoodie cardigan sweatshirt"),
    ("outerwear", "jacket blazer coat parka raincoat gilet"),
    ("bottom", "trousers jeans joggers shorts skirt leggings"),
    ("onepiece", "dress jumpsuit"),
    ("footwear", "trainers boots dress-shoes sandals"),
    ("accessory", "face-mask scarf socks gloves watch belt backpack tote-bag crossbody-bag"),
    ("jewellery", "necklace chain bracelet earrings ring"),
];

/* The shared `Button`'s classes, as `cn` merges them. */
const BUTTON: &str = "relative inline-flex shrink-0 items-center justify-center whitespace-nowrap rounded-site border border-transparent text-sm font-medium transition-[background-color,border-color,color,opacity] duration-(--m1) ease-[ease] disabled:pointer-events-none disabled:opacity-45 [&_svg]:pointer-events-none [&_svg]:shrink-0 aria-invalid:border-site-danger text-site-text hover:bg-site-bg-subtle";
const SM: &str = "[&_svg:not([class*='size-'])]:size-4 h-9 gap-1.5 px-4 pointer-coarse:h-11 has-[>svg]:px-3";
const ICON_XS: &str = "gap-2 size-7 pointer-coarse:size-11 [&_svg:not([class*='size-'])]:size-3";
const ICON_SM: &str = "gap-2 [&_svg:not([class*='size-'])]:size-4 size-9 pointer-coarse:size-11";

const WEAR: &str = "min-h-11 rounded-site px-3 py-2 text-xs transition-colors";
const CHIP: &str = "rmhfash-chip hit-slop size-6 rounded-full transition-transform";

fn button(size: &str, variant_size: &str, attrs: &str, inner: &str) -> String {
    format!(
        "<button type=\"button\" data-slot=\"button\" data-variant=\"ghost\" data-size=\"{variant_size}\" \
         class=\"{}\" {attrs}>{inner}</button>",
        e(format!("{BUTTON} {size}"))
    )
}

fn icon(size: &str, paths: &str) -> String {
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"24\" height=\"24\" viewBox=\"0 0 24 24\" fill=\"none\" \
         stroke=\"currentColor\" stroke-width=\"2\" stroke-linecap=\"round\" stroke-linejoin=\"round\" \
         class=\"lucide {size}\" aria-hidden=\"true\">{paths}</svg>"
    )
}

const ROTATE_CCW: &str =
    r#"<path d="M3 12a9 9 0 1 0 9-9 9.75 9.75 0 0 0-6.74 2.74L3 8"></path><path d="M3 3v5h5"></path>"#;
const ROTATE_CW: &str =
    r#"<path d="M21 12a9 9 0 1 1-9-9c2.52 0 4.93 1 6.74 2.74L21 8"></path><path d="M21 3v5h-5"></path>"#;
const UNDO: &str =
    r#"<path d="M9 14 4 9l5-5"></path><path d="M4 9h10.5a5.5 5.5 0 0 1 5.5 5.5 5.5 5.5 0 0 1-5.5 5.5H11"></path>"#;
const CROSS: &str = r#"<path d="M18 6 6 18"></path><path d="m6 6 12 12"></path>"#;
const SPARKLES: &str = r#"<path d="M11.017 2.814a1 1 0 0 1 1.966 0l1.051 5.558a2 2 0 0 0 1.594 1.594l5.558 1.051a1 1 0 0 1 0 1.966l-5.558 1.051a2 2 0 0 0-1.594 1.594l-1.051 5.558a1 1 0 0 1-1.966 0l-1.051-5.558a2 2 0 0 0-1.594-1.594l-5.558-1.051a1 1 0 0 1 0-1.966l5.558-1.051a2 2 0 0 0 1.594-1.594z"></path><path d="M20 2v4"></path><path d="M22 4h-4"></path><circle cx="4" cy="20" r="2"></circle>"#;
const USER: &str =
    r#"<path d="M19 21v-2a4 4 0 0 0-4-4H9a4 4 0 0 0-4 4v2"></path><circle cx="12" cy="7" r="4"></circle>"#;
const SHIRT: &str = r#"<path d="M20.38 3.46 16 2a4 4 0 0 1-8 0L3.62 3.46a2 2 0 0 0-1.34 2.23l.58 3.47a1 1 0 0 0 .99.84H6v10c0 1.1.9 2 2 2h8a2 2 0 0 0 2-2V10h2.15a1 1 0 0 0 .99-.84l.58-3.47a2 2 0 0 0-1.34-2.23"></path>"#;

fn heading(paths: &str, words: &str) -> String {
    format!("<h3 class=\"site-section-label flex items-center gap-2\">{}{words}</h3>", icon("size-3.5", paths))
}

fn category(id: &str) -> &'static str {
    let t = use_t("c-rmhfashion");
    match id {
        "headwear" => t.s("category-headwear", "Headwear"),
        "eyewear" => t.s("category-eyewear", "Eyewear"),
        "top" => t.s("category-top", "Tops"),
        "midlayer" => t.s("category-midlayer", "Mid layers"),
        "outerwear" => t.s("category-outerwear", "Outerwear"),
        "bottom" => t.s("category-bottom", "Bottoms"),
        "onepiece" => t.s("category-onepiece", "One-pieces"),
        "footwear" => t.s("category-footwear", "Footwear"),
        "accessory" => t.s("category-accessory", "Accessories"),
        _ => t.s("category-jewellery", "Jewellery"),
    }
}

fn preset(id: &str) -> &'static str {
    let t = use_t("c-rmhfashion");
    match id {
        "everyday" => t.s("preset-everyday", "Everyday"),
        "layered" => t.s("preset-layered", "Layered"),
        "formal" => t.s("preset-formal", "Formal"),
        "summer" => t.s("preset-summer", "Summer"),
        _ => t.s("preset-winter", "Winter"),
    }
}

fn name(id: &str) -> &'static str {
    labels::garment(id).unwrap_or_default()
}

/// The two classes of a control that is on or off, and the one it starts with.
fn toggled(on: bool, base: &str, when_on: &str, when_off: &str) -> String {
    let (yes, no) = (format!("{base} {when_on}"), format!("{base} {when_off}"));
    format!("class=\"{}\" data-on=\"{yes}\" data-off=\"{no}\" aria-pressed=\"{on}\"", if on { &yes } else { &no })
}

fn swatches(legend: &str, shown: bool, ids: &[&str], value: &str, attr: &str, mark: &str) -> String {
    let chips: String = ids
        .iter()
        .map(|id| {
            let name = e(labels::swatch(id).unwrap_or_default());
            format!(
                "<button type=\"button\" {attr}=\"{id}\" {} title=\"{name}\" aria-label=\"{name}\" \
                 style=\"background:var(--rmhfash-swatch-{id})\"></button>",
                toggled(*id == value, CHIP, "ring-2 ring-site-accent scale-110", "hover:scale-105")
            )
        })
        .collect();
    let caption =
        if shown { format!("<span class=\"text-xs text-site-text-muted\">{legend}</span>") } else { String::new() };
    format!(
        "<div role=\"group\" aria-label=\"{legend}\" {mark} class=\"flex flex-col gap-2\">{caption}\
         <div class=\"flex flex-wrap gap-2\">{chips}</div></div>"
    )
}

/// One row of what is worn. The script fills `__ID__` and `__NAME__` into the same row for a garment put on later.
fn row(id: &str, name: &str, swatch: &str) -> String {
    let t = use_t("c-rmhfashion");
    let take_off = e(t.with("take-off", "Take off {{garment}}", &[("garment", &name)]));
    let colour = e(t.with("colour-of", "Colour of {{garment}}", &[("garment", &name)]));
    let off = button(
        ICON_XS,
        "icon-xs",
        &format!("data-take-off=\"{id}\" aria-label=\"{take_off}\""),
        &icon("size-3", CROSS),
    );
    format!(
        "<li data-garment=\"{id}\" class=\"rule-row flex flex-col gap-2 py-3\">\
         <div class=\"flex items-center justify-between gap-2\">\
         <span class=\"text-sm font-semibold text-site-text\">{}</span>{off}</div>{}</li>",
        e(name),
        swatches(&colour, false, &SWATCHES, swatch, "data-dye", "")
    )
}

fn slider(kind: &str, label: &str, value: f64, min: f64, max: f64, shown: &str) -> String {
    let percent = (value - min) / (max - min) * 100.0;
    let right = 100.0 - percent;
    let offset = 8.0 - percent / 50.0 * 8.0;
    format!(
        "<label class=\"flex flex-col gap-2\"><span class=\"flex items-center justify-between text-xs text-site-text-muted\">{label}\
         <span class=\"font-semibold text-site-text\" data-shown=\"{kind}\">{shown}</span></span>\
         <span data-figure=\"{kind}\" data-slot=\"slider\" data-orientation=\"horizontal\" class=\"relative flex h-11 w-full touch-none items-center select-none\">\
         <span data-slot=\"slider-track\" data-orientation=\"horizontal\" class=\"bg-site-border relative grow overflow-hidden rounded-full data-[orientation=horizontal]:h-1 data-[orientation=horizontal]:w-full\">\
         <span data-slot=\"slider-range\" class=\"bg-site-accent absolute\" style=\"top:0;bottom:0;left:0%;right:{right}%\"></span></span>\
         <span style=\"position:absolute;left:calc({percent}% + {offset}px);transform:translateX(-50%)\">\
         <span role=\"slider\" data-slot=\"slider-thumb\" data-orientation=\"horizontal\" tabindex=\"0\" aria-valuemin=\"{min}\" aria-valuemax=\"{max}\" aria-valuenow=\"{value}\" aria-orientation=\"horizontal\" aria-label=\"{label}\" \
         class=\"bg-site-accent block size-4 shrink-0 cursor-grab rounded-full border-2 border-site-bg shadow-sm transition-transform duration-(--m1) ease-[ease] hover:scale-110 active:cursor-grabbing motion-reduce:transition-none motion-reduce:hover:scale-100\"></span></span></span></label>"
    )
}

/// The stage, its hint and turn buttons, the looks, the figure, what is worn and the wardrobe.
fn studio(outfit: &Outfit) -> String {
    let t = use_t("c-rmhfashion");
    let worn = outfit.layered();
    let turns: String = [
        ("left", t.s("turn-left", "Turn the figure left"), ROTATE_CCW),
        ("home", t.s("reset-view", "Reset the view"), UNDO),
        ("right", t.s("turn-right", "Turn the figure right"), ROTATE_CW),
    ]
    .into_iter()
    .map(|(turn, label, paths)| {
        let label = e(label);
        let attrs = format!("data-turn=\"{turn}\" title=\"{label}\" aria-label=\"{label}\"");
        button(ICON_SM, "icon-sm", &attrs, &icon("size-4", paths))
    })
    .collect();
    let stage = format!(
        "<section aria-label=\"{}\"><div class=\"flex flex-col gap-3\"><div class=\"rmhfash-stage rounded-site\"></div>\
         <div class=\"flex flex-wrap items-center justify-between gap-x-4 gap-y-2 px-1\">\
         <p class=\"text-xs text-site-text-muted\" data-hint>{}</p>\
         <div class=\"flex items-center gap-1\" data-turns>{turns}</div></div></div></section>",
        e(t.s("stage-label", "Figure viewer")),
        e(t.s("stage-hint", "Drag to turn · tap the figure to make the fabric ripple")),
    );

    let label = |words: &str| format!("<span data-slot=\"button-label\" class=\"contents\">{words}</span>");
    let start_over = e(t.s("start-over", "Start over"));
    let mut looks: String = PRESETS
        .iter()
        .map(|(id, _)| button(SM, "sm", &format!("data-preset=\"{id}\""), &label(&e(preset(id)))))
        .collect();
    looks.push_str(&button(
        SM,
        "sm",
        &format!("data-start-over title=\"{start_over}\""),
        &format!("{}{start_over}", icon("size-3.5", ROTATE_CCW)),
    ));
    let looks = format!(
        "<section class=\"flex flex-col gap-3\">{}<div class=\"flex flex-wrap gap-2\">{looks}</div></section>",
        heading(SPARKLES, &e(t.s("looks-heading", "Looks")))
    );

    let percent = |v: f64| format!("{}%", data::round(v * 100.0));
    let height = t.with("figure-height-value", "{{cm}} cm", &[("cm", &data::round(outfit.figure.height * 100.0))]);
    let figure = format!(
        "<section class=\"flex flex-col gap-4 py-5\">{}{}{}{}{}</section>",
        heading(USER, &e(t.s("figure-heading", "Your figure"))),
        slider(
            "height",
            &e(t.s("figure-height", "Height")),
            outfit.figure.height,
            data::HEIGHT_MIN,
            data::HEIGHT_MAX,
            &e(height)
        ),
        slider("build", &e(t.s("figure-build", "Build")), outfit.figure.build, 0.0, 1.0, &percent(outfit.figure.build)),
        slider(
            "taper",
            &e(t.s("figure-taper", "Shoulders")),
            outfit.figure.taper,
            0.0,
            1.0,
            &percent(outfit.figure.taper)
        ),
        swatches(&e(t.s("figure-tone", "Tone")), true, &TONES, outfit.tone, "data-tone", "data-tones"),
    );

    let rows: String = worn.iter().map(|&(id, swatch, _)| row(id, name(id), swatch)).collect();
    let hidden = |yes: bool| if yes { " hidden" } else { "" };
    let wearing = format!(
        "<section class=\"flex flex-col gap-3\">{}<p class=\"text-sm text-site-text-muted\" data-empty{}>{}</p>\
         <ul class=\"flex flex-col\" data-worn{}>{rows}</ul><template data-row>{}</template></section>",
        heading(
            SHIRT,
            &format!(
                "{}<span class=\"ml-1 text-site-text-muted\">(<span data-count>{}</span>)</span>",
                e(t.s("wearing-heading", "Wearing")),
                worn.len()
            )
        ),
        hidden(!worn.is_empty()),
        e(t.s("wearing-empty", "Nothing on. Pick something from the wardrobe below.")),
        hidden(worn.is_empty()),
        row("__ID__", "__NAME__", "ink"),
    );

    let groups: String = CATEGORIES
        .iter()
        .map(|(id, members)| {
            let title = e(category(id));
            let buttons: String = GARMENTS
                .iter()
                .filter(|g| members.split(' ').any(|m| m == g.id))
                .map(|g| {
                    let on = outfit.worn.iter().any(|w| w.0 == g.id);
                    let name = e(name(g.id));
                    format!(
                        "<button type=\"button\" data-wear=\"{}\" data-name=\"{name}\" {}>{name}</button>",
                        g.id,
                        toggled(
                            on,
                            WEAR,
                            "text-site-accent ring-2 ring-site-accent",
                            "text-site-text-muted hover:text-site-text"
                        )
                    )
                })
                .collect();
            format!(
                "<div class=\"flex flex-col gap-2\"><h4 class=\"text-xs font-medium text-site-text-muted\">{title}</h4>\
                 <div role=\"group\" aria-label=\"{title}\" class=\"flex flex-wrap gap-2\">{buttons}</div></div>"
            )
        })
        .collect();
    let wardrobe = format!(
        "<section class=\"flex flex-col gap-4\">{}{groups}</section>",
        heading(SHIRT, &e(t.s("wardrobe-heading", "Wardrobe")))
    );

    let unavailable = format!(
        "<template data-unavailable><div class=\"flex size-full items-center justify-center p-6 text-center text-sm text-site-text-muted\">{}</div></template>",
        e(t.s(
            "stage-unavailable",
            "This device can’t draw the figure, but everything you choose below is still saved to the outfit."
        ))
    );
    format!(
        "<div class=\"flex flex-col gap-6\"><header class=\"flex flex-col gap-2\">\
         <p class=\"max-w-prose text-site-text-muted\">{}</p></header>\
         <div class=\"grid gap-4 lg:grid-cols-[minmax(0,1fr)_minmax(0,1.05fr)]\">{stage}\
         <div class=\"flex flex-col gap-4\">{looks}{figure}{wearing}{wardrobe}</div></div>{unavailable}</div>",
        e(t.s(
            "lede-fit",
            "A wardrobe built around the person wearing it. Nothing here has a shape of its own: every garment is the part of the body it covers, plus its own thickness, so change the figure and the clothes change with it. Dress it, dye it, turn it, and poke it to send a wave across the whole outfit."
        ))
    )
}

/// The sentences the script fills in, with `__…__` where it puts a number or a name.
fn says() -> String {
    let t = use_t("c-rmhfashion");
    let cm: &str = "__CM__";
    let named = |key: &str, english: &'static str| t.with(key, english, &[("name", &"__NAME__"), ("mm", &"__MM__")]);
    [
        (
            "description",
            t.with(
                "stage-description",
                "A {{height}} cm figure on a turntable, wearing {{outfit}}.",
                &[("height", &cm), ("outfit", &"__OUTFIT__")],
            ),
        ),
        ("nothing", t.s("nothing", "nothing yet").into()),
        // The stage's read-outs and the slider say a height the same way.
        ("height", t.with("studio.dim-height", "{{cm}} cm", &[("cm", &cm)])),
        ("layer", named("studio.dim-layer", "{{name}}, {{mm}} mm")),
        ("outer", named("studio.stat-outer-value", "{{name}}, {{mm}} mm")),
        ("bare", t.s("studio.dim-bare", "bare, 0 mm").into()),
        ("none", t.s("studio.stat-none", "none").into()),
        ("hint-reduced", t.s("stage-hint-reduced", "Drag the stage to turn the figure.").into()),
        (
            "hint-static",
            t.s("stage-hint-static", "Your browser can’t show the 3D model, so the wardrobe below still works.").into(),
        ),
    ]
    .iter()
    .map(|(key, words)| format!(" data-say-{key}=\"{}\"", e(words)))
    .collect()
}

pub fn draw(look: Option<&str>) -> String {
    let t = use_t("c-rmhfashion");
    let look = look.and_then(data::find_look);
    let outfit = look.map_or_else(data::default_outfit, data::Look::outfit);
    let id = look.map(|l| l.id).unwrap_or_default();
    let (title, sub) = match look {
        Some(look) => {
            let name = copy::look(look.id).0;
            (e(name), e(t.with("studio.script-look", "Dressed in {{name}}", &[("name", &name)])))
        }
        None => (
            e(t.s("studio.title", "The fitting room")),
            e(t.s("studio.hud-free", "Free fitting: dress the figure from the wardrobe")),
        ),
    };

    let worn = outfit.layered();
    let outer = worn.last().map_or_else(
        || e(t.s("studio.stat-none", "none")),
        |w| {
            let name = name(w.0).to_lowercase();
            let mm = data::mm(w.0);
            e(t.with("studio.stat-outer-value", "{{name}}, {{mm}} mm", &[("name", &name), ("mm", &mm)]))
        },
    );
    let cm = data::round(outfit.figure.height * 100.0);
    let stats = format!(
        "<dl class=\"fx-caps sv-stats\"><div><dt>{}</dt><dd data-stat=\"height\">{}</dd></div>\
         <div><dt>{}</dt><dd data-stat=\"layers\">{}</dd></div><div><dt>{}</dt><dd data-stat=\"outer\">{outer}</dd></div></dl>",
        e(t.s("studio.stat-height", "Height")),
        e(t.with("studio.dim-height", "{{cm}} cm", &[("cm", &cm)])),
        e(t.s("studio.stat-layers", "Layers")),
        worn.len(),
        e(t.s("studio.stat-outer", "Outer layer")),
    );

    let rails: String = COLLECTIONS
        .iter()
        .map(|c| {
            let chips: String = c
                .looks
                .iter()
                .map(|l| {
                    let current = l.id == id;
                    let inner = format!(
                        "<svg class=\"sv-hook\" viewBox=\"0 0 24 14\" aria-hidden=\"true\" focusable=\"false\">\
                         <path d=\"M12 0v3.4a3 3 0 1 1-3 3M12 3.4L1 13h22L12 3.4\"></path></svg><span>{}{}</span>",
                        if current { "<span aria-hidden=\"true\">✓ </span>" } else { "" },
                        e(copy::look(l.id).0)
                    );
                    let mark = if current { " aria-current=\"true\"" } else { "" };
                    format!("<li><a href=\"/rmh-fashion/studio?look={}\" class=\"sv-chip\"{mark}>{inner}</a></li>", l.id)
                })
                .collect();
            format!(
                "<div class=\"sv-hang\"><h3 class=\"fx-caps sv-hang-name\">{}</h3><ul class=\"sv-hang-list\">{chips}</ul></div>",
                e(copy::collection(c.id).name)
            )
        })
        .collect();

    format!(
        "<div class=\"sv\" data-studio=\"{id}\"{}><header class=\"sv-head fx-wrap\"><h1 class=\"sv-title\">{title}</h1>\
         <p class=\"fx-caps sv-sub\">{sub}</p></header>\
         <section class=\"sv-viewport fx-wrap\" aria-label=\"{}\"><div class=\"sv-frame\"><div class=\"rmhf-studio\">{}</div></div>{stats}</section>\
         <section class=\"sv-rail fx-wrap\" aria-labelledby=\"rmhf-picker\"><h2 id=\"rmhf-picker\" class=\"sv-h2\">{}</h2>\
         <p class=\"sv-note\">{}</p><div class=\"sv-rails\">{rails}</div></section></div>",
        says(),
        e(t.s("studio.label", "The 3D studio")),
        studio(&outfit),
        e(t.s("studio.picker-title", "Start from a look")),
        e(t.s(
            "studio.picker-body",
            "Each opens the studio dressed in that look, on that look’s figure. Everything stays yours to change."
        )),
    )
}
