//! `components/toolbox/{color,contrast,css}`.

use crate::calc::toolbox::colour::HARMONIES;
use crate::icons::Icon;
use crate::pages::tool::*;

pub fn color(f: &mut Form) -> String {
    let harmony = |kind: &str| match kind {
        "complementary" => ("color-harmony-complementary", "Complementary"),
        "analogous" => ("color-harmony-analogous", "Analogous"),
        "triadic" => ("color-harmony-triadic", "Triadic"),
        "tetradic" => ("color-harmony-tetradic", "Tetradic"),
        _ => ("color-harmony-split", "Split complementary"),
    };
    let schemes: Vec<(&str, String)> = HARMONIES
        .iter()
        .map(|&(kind, _)| {
            let (key, english) = harmony(kind);
            (kind, f.t.s(key, english).to_owned())
        })
        .collect();
    let fields = section(
        "",
        "",
        &format!(
            r#"<div class="tl-pair">{}{}</div>{}"#,
            input(
                "text",
                &f.s("color-input", "Colour"),
                "text",
                "#2563eb",
                r##"placeholder="#2563eb, rgb(37 99 235), hsl(221, 83%, 53%), oklch(55% 0.2 262)""##
            ),
            input("pick", &f.s("color-pick", "Pick"), "color", "#2563eb", ""),
            error("error", &f.s("color-error", "Use a hex colour, rgb(), hsl() or oklch().")),
        ),
    );
    let formats: String =
        ["HEX", "RGB", "HSL", "OKLCH"].iter().map(|name| row(name, name, &copy_button(f, name))).collect();
    let formats = section(&f.s("color-formats", "Formats"), "", &format!("<div>{formats}</div>"));
    let shades = section(&f.s("color-shades", "Shades"), "", r#"<ul class="tl-swatches" data-o="shades"></ul>"#);
    let matching = section(
        &f.s("color-harmony", "Matching colours"),
        "",
        &[
            select("scheme", &f.s("color-harmony-kind", "Scheme"), "triadic", &schemes),
            r#"<ul class="tl-swatches" data-o="matching"></ul>"#.to_owned(),
        ]
        .concat(),
    );
    [fields, when("result", &[io(&formats, &matching), shades].concat())].concat()
}

pub fn contrast(f: &mut Form) -> String {
    f.say("ratio", f.t.s("contrast-ratio", "{{ratio}}:1"));
    f.say("pass", f.t.s("contrast-pass", "Pass"));
    f.say("fail", f.t.s("contrast-fail", "Fail"));
    let picker = f.t.s("contrast-picker", "{{label}} picker").to_owned();
    let invalid = f.s("contrast-invalid", "Enter a colour as #rrggbb, rgb(…) or hsl(…).");
    let colour = |name: &str, label: String, value: &str| {
        let pick = bare(
            &format!("{name}-pick"),
            "color",
            value,
            &format!(r#"aria-label="{}""#, picker.replace("{{label}}", &label)),
        );
        let text = bare(name, "text", value, r#"spellcheck="false" dir="ltr""#);
        [
            field(name, &label, &format!(r#"<div class="tl-colour">{pick}{text}</div>"#), ""),
            error(&format!("{name}-error"), &invalid),
        ]
        .concat()
    };
    let fields = grid(
        2,
        &[
            format!("<div>{}</div>", colour("fg", f.s("contrast-foreground", "Text colour"), "#222222")),
            format!("<div>{}</div>", colour("bg", f.s("contrast-background", "Background colour"), "#ffffff")),
        ]
        .concat(),
    );
    let swap = format!(
        r#"<div class="tl-buttons">{}</div>"#,
        button("swap", &f.s("contrast-swap", "Swap colours"), Some(Icon::ArrowLeftRight), Look::Default, "")
    );
    let sample = format!(
        r#"<div class="tl-sample" data-sample><p class="t-heading">{}</p><p class="t-body">{}</p></div>"#,
        f.s("contrast-sample-large", "Large text sample"),
        f.s("contrast-sample-body", "Body text sample. The quick brown fox jumps over the lazy dog."),
    );
    let checks: String = [
        ("aa-normal", "contrast-aa-normal", "AA, body text", "4.5"),
        ("aa-large", "contrast-aa-large", "AA, large text", "3"),
        ("aaa-normal", "contrast-aaa-normal", "AAA, body text", "7"),
        ("aaa-large", "contrast-aaa-large", "AAA, large text", "4.5"),
        ("ui", "contrast-ui", "Controls and graphics", "3"),
    ]
    .iter()
    .map(|&(id, key, english, ratio)| row(&format!("{} ({ratio}:1)", f.s(key, english)), id, ""))
    .collect();
    let results = section(
        &f.s("contrast-results", "Results"),
        "",
        &format!(r#"{}<div class="tl-checks">{checks}</div>"#, big("ratio", "")),
    );
    let suggestion = section(
        &f.s("contrast-suggestion", "Nearest passing text colour"),
        "",
        &format!(
            r#"<p class="t-body text-site-text-muted">{}</p><div class="tl-buttons"><span aria-hidden="true" class="tl-chip" data-chip></span><span class="font-mono text-sm" dir="ltr" data-o="near"></span>{}{}</div>"#,
            f.s(
                "contrast-suggestion-body",
                "The same hue at the closest lightness that reaches 4.5:1 on this background."
            ),
            copy_button(f, "near"),
            button("use", &f.s("contrast-use-suggestion", "Use this colour"), None, Look::Default, ""),
        ),
    );
    [
        section("", "", &[fields, swap].concat()),
        when("result", &[sample, when("suggestion", &suggestion), results].concat()),
    ]
    .concat()
}

pub fn css(f: &mut Form) -> String {
    f.say("layer", f.t.s("css-layer", "Layer {{n}}"));
    f.say("remove-layer", f.t.s("css-remove-layer", "Remove layer {{n}}"));
    f.say("stop-color", f.t.s("css-stop-color", "Colour {{n}}"));
    f.say("stop-position", f.t.s("css-stop-position", "Position {{n}} (%)"));
    f.say("remove-stop", f.t.s("css-remove-stop", "Remove colour {{n}}"));
    let preview =
        |name: &str| format!(r#"<div class="tl-preview" aria-hidden="true"><div data-preview="{name}"></div></div>"#);
    let label = f.s("css-output", "CSS");
    let output = |f: &Form, name: &str, rows: u8| area(f, name, &label, "", rows, "readonly", "");
    let remove = |act: &str| {
        format!(
            r#"<button type="button" data-slot="button" data-variant="ghost" data-size="icon-sm" class="{}" data-act="{act}">{}</button>"#,
            crate::ui::button::GHOST_ICON_SM,
            crate::icons::markup(Icon::Trash2, "")
        )
    };
    let in_row = |key: &str, label: String, kind: &str, attrs: &str| {
        format!(
            r#"<label class="tl-field"><span class="text-sm font-medium" data-label="{key}">{label}</span><input data-slot="input" class="h-10 w-full rounded-site border border-site-border bg-site-surface px-3 text-base sm:text-sm text-site-text" type="{kind}" data-k="{key}" dir="ltr" {attrs}></label>"#
        )
    };
    let layer = format!(
        r#"<li class="tl-part"><div class="flex min-h-9 items-center justify-between gap-3"><h2 class="t-label" data-label="layer"></h2>{}</div><div class="tl-grid">{}{}{}{}{}{}</div><div class="flex min-h-11 items-center gap-3"><button type="button" role="switch" aria-checked="false" data-k="inset" data-slot="switch" class="{}"><span aria-hidden="true" class="{}"></span></button><span class="t-body">{}</span></div></li>"#,
        remove("remove-layer"),
        in_row("x", f.s("css-x", "Across (px)"), "number", r#"step="1""#),
        in_row("y", f.s("css-y", "Down (px)"), "number", r#"step="1""#),
        in_row("blur", f.s("css-blur", "Blur (px)"), "number", r#"min="0" step="1""#),
        in_row("spread", f.s("css-spread", "Spread (px)"), "number", r#"step="1""#),
        in_row("color", f.s("css-color", "Colour"), "color", ""),
        in_row("opacity", f.s("css-opacity", "Opacity (%)"), "number", r#"min="0" max="100" step="1""#),
        crate::ui::history::switch_class(false),
        crate::ui::history::thumb_class(false),
        f.s("css-inset", "Inset"),
    );
    let shadow = io(
        &format!(
            r#"<template data-t="layer">{layer}</template><ul class="tl-layers" data-o="layers"></ul><div class="tl-buttons" data-if="more-layers">{}</div>"#,
            button("add-layer", &f.s("css-add-layer", "Add a layer"), Some(Icon::Plus), Look::Default, "")
        ),
        &[preview("shadow"), output(f, "shadow-css", 3)].concat(),
    );
    let own = |key: &str, english| f.t.s(key, english).to_owned();
    let kinds = [
        ("linear", own("css-linear", "Linear")),
        ("radial", own("css-radial", "Radial")),
        ("conic", own("css-conic", "Conic")),
    ];
    let stop = format!(
        r#"<li class="tl-stop">{}{}{}</li>"#,
        in_row("color", String::new(), "color", ""),
        in_row("position", String::new(), "number", r#"min="0" max="100" step="1""#),
        remove("remove-stop"),
    );
    let gradient = io(
        &format!(
            r#"{}<template data-t="stop">{stop}</template><ul class="tl-layers" data-o="stops"></ul><div class="tl-buttons" data-if="more-stops">{}</div>"#,
            grid(
                2,
                &[
                    select("gradient", &f.s("css-gradient-kind", "Type"), "linear", &kinds),
                    when("angle", &number("angle", &f.s("css-angle", "Angle (degrees)"), "135", r#"step="1""#)),
                ]
                .concat()
            ),
            button("add-stop", &f.s("css-add-stop", "Add a colour"), Some(Icon::Plus), Look::Default, "")
        ),
        &[preview("gradient"), output(f, "gradient-css", 3)].concat(),
    );
    let units = [("px", "px".to_owned()), ("%", "%".to_owned())];
    let radius = io(
        &grid(
            2,
            &[
                number("tl", &f.s("css-tl", "Top left"), "24", r#"min="0" step="1""#),
                number("tr", &f.s("css-tr", "Top right"), "24", r#"min="0" step="1""#),
                number("br", &f.s("css-br", "Bottom right"), "4", r#"min="0" step="1""#),
                number("bl", &f.s("css-bl", "Bottom left"), "4", r#"min="0" step="1""#),
                select("unit", &f.s("css-unit", "Unit"), "px", &units),
            ]
            .concat(),
        ),
        &[preview("radius"), output(f, "radius-css", 2)].concat(),
    );
    let same = |list: &[&'static str]| list.iter().map(|d| (*d, (*d).to_owned())).collect::<Vec<_>>();
    let flex = io(
        &grid(
            2,
            &[
                select(
                    "direction",
                    "flex-direction",
                    "row",
                    &same(&["row", "row-reverse", "column", "column-reverse"]),
                ),
                select("wrap", "flex-wrap", "nowrap", &same(&["nowrap", "wrap", "wrap-reverse"])),
                select(
                    "justify",
                    "justify-content",
                    "space-between",
                    &same(&["flex-start", "center", "flex-end", "space-between", "space-around", "space-evenly"]),
                ),
                select(
                    "align",
                    "align-items",
                    "center",
                    &same(&["stretch", "flex-start", "center", "flex-end", "baseline"]),
                ),
                number("gap", &f.s("css-gap", "Gap (px)"), "8", r#"min="0" step="1""#),
                number("items", &f.s("css-items", "Items in the preview"), "4", r#"min="1" max="12" step="1""#),
            ]
            .concat(),
        ),
        &[
            r#"<div class="tl-flex" aria-hidden="true"><div data-preview="flex"></div></div>"#.to_owned(),
            output(f, "flex-css", 6),
        ]
        .concat(),
    );
    let widths: String = ["320", "480", "768", "1024", "1280", "1920"]
        .iter()
        .map(|w| row(&format!(r#"<bdi dir="ltr">{w}px</bdi>"#), &format!("at-{w}"), ""))
        .collect();
    let fluid = io(
        &grid(
            2,
            &[
                number("min", &f.s("css-fluid-min", "Smallest size (px)"), "16", r#"min="0""#),
                number("max", &f.s("css-fluid-max", "Largest size (px)"), "24", r#"min="0""#),
                number("min-vp", &f.s("css-fluid-min-vp", "At viewport width (px)"), "320", r#"min="0""#),
                number("max-vp", &f.s("css-fluid-max-vp", "Up to viewport width (px)"), "1280", r#"min="0""#),
                number("root", &f.s("css-fluid-root", "Root font size (px)"), "16", r#"min="1""#),
            ]
            .concat(),
        ),
        &[
            when(
                "fluid",
                &[
                    output(f, "fluid-css", 2),
                    section(&f.s("css-fluid-table", "Size at common widths"), "", &format!("<div>{widths}</div>")),
                ]
                .concat(),
            ),
            error("fluid-error", &f.s("css-fluid-error", "The larger width must be greater than the smaller one.")),
        ]
        .concat(),
    );
    let tab = [
        ("shadow", f.s("css-tab-shadow", "Shadow")),
        ("gradient", f.s("css-tab-gradient", "Gradient")),
        ("radius", f.s("css-tab-radius", "Corners")),
        ("flex", f.s("css-tab-flex", "Flexbox")),
        ("fluid", f.s("css-tab-fluid", "Fluid size")),
    ];
    let panels: String =
        [("shadow", shadow), ("gradient", gradient), ("radius", radius), ("flex", flex), ("fluid", fluid)]
            .into_iter()
            .map(|(id, body)| panel("mode", id, id == "shadow", &body))
            .collect();
    [tabs("mode", &f.s("css-mode", "Generator"), "shadow", &tab), panels].concat()
}
