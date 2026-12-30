//! The colour converter, the contrast checker and the CSS generators at work.

use leptos::prelude::window;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Element, HtmlInputElement, HtmlTemplateElement};

use super::kit::{self, Did, Tool, plain, written};
use crate::browser::dom::{all, find, set_attr};
use crate::calc::html::esc;
use crate::calc::toolbox::colour::{self as calc, Shadow};
use crate::icons::{Icon, markup};

pub fn attach() {
    if let Some(tool) = kit::tool("color") {
        color(&tool);
    }
    if let Some(tool) = kit::tool("contrast") {
        contrast(&tool);
    }
    if let Some(tool) = kit::tool("css") {
        css(&tool);
    }
}

fn swatch(hex: &str, label: &str) -> String {
    format!(
        r#"<li><span aria-hidden="true" style="background-color:{hex}"></span><span class="t-meta" dir="ltr">{}</span><span class="font-mono text-xs" dir="ltr">{hex}</span></li>"#,
        esc(label)
    )
}

fn html(tool: &Tool, name: &str, html: &str) {
    if let Some(element) = tool.get::<Element>(&["[data-o='", name, "']"].concat()) {
        element.set_inner_html(html);
    }
}

fn color_draw(tool: &Tool) {
    let text = tool.text("text");
    let rgb = calc::parse_any_color(&text);
    tool.put("pick", &rgb.map_or_else(|| "#000000".to_owned(), calc::to_hex));
    tool.invalid("text", rgb.is_none() && !text.trim().is_empty());
    tool.show("error", rgb.is_none());
    tool.show("result", rgb.is_some());
    let Some(rgb) = rgb else { return };
    let hex = calc::to_hex(rgb);
    let formats = [
        ("HEX", hex),
        ("RGB", calc::rgb_string(rgb)),
        ("HSL", calc::hsl_string(rgb)),
        ("OKLCH", calc::oklch_string(rgb)),
    ];
    for (name, value) in formats {
        tool.out(name, &value);
        tool.copies(name, Some(&value));
    }
    let shades: String =
        calc::shades(rgb).into_iter().map(|(step, c)| swatch(&calc::to_hex(c), &step.to_string())).collect();
    html(tool, "shades", &shades);
    let kind = tool.text("scheme");
    let scheme = tool
        .get::<Element>("[data-f='scheme']")
        .and_then(|e| e.get_attribute("data-options"))
        .and_then(|list| serde_json::from_str::<Vec<(String, String)>>(&list).ok())
        .and_then(|list| list.into_iter().find(|(v, _)| *v == kind))
        .map(|(_, label)| label)
        .unwrap_or_default();
    let matching: String = calc::harmony(rgb, &kind).into_iter().map(|c| swatch(&calc::to_hex(c), &scheme)).collect();
    html(tool, "matching", &matching);
}

fn color(tool: &Tool) {
    color_draw(tool);
    tool.hear(|tool, did| {
        if did.field("pick") {
            tool.put("text", &tool.text("pick"));
        }
        color_draw(tool);
    });
}

/// `name` of the page's address.
fn query(name: &str) -> Option<String> {
    let search = window().location().search().ok()?;
    web_sys::UrlSearchParams::new_with_str(&search).ok()?.get(name)
}

fn contrast_draw(tool: &Tool) {
    let read = |name: &str| {
        let parsed = calc::parse_color(&tool.text(name));
        tool.invalid(name, parsed.is_none());
        tool.show(&[name, "-error"].concat(), parsed.is_none());
        tool.put(&[name, "-pick"].concat(), &parsed.map_or_else(|| "#ffffff".to_owned(), calc::to_hex));
        parsed
    };
    let (fg, bg) = (read("fg"), read("bg"));
    tool.show("result", fg.is_some() && bg.is_some());
    let (Some(fg), Some(bg)) = (fg, bg) else { return };
    if let Some(sample) = tool.get::<Element>("[data-sample]") {
        let style = format!("color:{};background-color:{}", calc::to_hex(fg), calc::to_hex(bg));
        set_attr(&sample, "style", Some(&style));
    }
    let ratio = calc::contrast_ratio(fg, bg);
    tool.out("ratio", &tool.fill("ratio", &[("ratio", &calc::format_ratio(ratio))]));
    for (check, asked) in calc::CHECKS {
        let ok = ratio >= asked;
        if let Some(out) = tool.get::<Element>(&["[data-o='", check, "']"].concat()) {
            let (icon, word, colour) =
                if ok { (Icon::Check, "pass", "text-site-success") } else { (Icon::X, "fail", "text-site-danger") };
            set_attr(&out, "class", Some(colour));
            out.set_inner_html(&[markup(icon, "size-4"), esc(&tool.say(word))].concat());
        }
    }
    let near = (ratio < 4.5).then(|| calc::suggest_foreground(fg, bg, 4.5)).flatten().map(calc::to_hex);
    tool.show("suggestion", near.is_some());
    let Some(near) = near else { return };
    tool.out("near", &near);
    tool.copies("near", Some(&near));
    if let Some(chip) = tool.get::<Element>("[data-chip]") {
        set_attr(&chip, "style", Some(&["background-color:", &near].concat()));
    }
}

/// A pair that can be read is kept in the address, to be sent on.
fn keep(tool: &Tool) {
    let hex =
        |name: &str| calc::parse_color(&tool.text(name)).map(|c| calc::to_hex(c).trim_start_matches('#').to_owned());
    let (Some(fg), Some(bg), Ok(history)) = (hex("fg"), hex("bg"), window().history()) else { return };
    let address = format!("?fg={fg}&bg={bg}");
    let state = history.state().unwrap_or(JsValue::NULL);
    let _ = history.replace_state_with_url(&state, "", Some(&address));
}

fn contrast(tool: &Tool) {
    for name in ["fg", "bg"] {
        let shared = query(name).filter(|raw| raw.len() <= 64).and_then(|raw| calc::parse_color(&raw));
        if let Some(shared) = shared {
            tool.put(name, &calc::to_hex(shared));
        }
    }
    contrast_draw(tool);
    tool.hear(|tool, did: &Did| {
        let changed = ["fg", "bg"].iter().any(|name| {
            let picked = did.field(&[name, "-pick"].concat());
            if picked {
                tool.put(name, &tool.text(&[name, "-pick"].concat()));
            }
            picked || did.field(name)
        });
        if did.act("swap") {
            let (fg, bg) = (tool.text("fg"), tool.text("bg"));
            tool.put("fg", &bg);
            tool.put("bg", &fg);
        } else if did.act("use") {
            let near = tool.get::<Element>("[data-o='near']").and_then(|e| e.text_content()).unwrap_or_default();
            tool.put("fg", &near);
        }
        contrast_draw(tool);
        if changed || did.act {
            keep(tool);
        }
    });
}

fn number(text: &str) -> f64 {
    let n = kit::to_number(text);
    if n.is_nan() { 0.0 } else { n }
}

fn entry(row: &Element, key: &str) -> Option<HtmlInputElement> {
    find(row, &["[data-k='", key, "']"].concat())
}

fn value(row: &Element, key: &str) -> String {
    entry(row, key).map(|input| input.value()).unwrap_or_default()
}

/// What a row holds, kept within its bounds.
fn bounded(row: &Element, key: &str, min: f64, max: f64) -> f64 {
    let typed = number(&value(row, key));
    let kept = typed.clamp(min, max);
    if kept != typed
        && let Some(input) = entry(row, key)
    {
        input.set_value(&plain(kept));
    }
    kept
}

/// Another row of the list `name`, from its template.
fn row(tool: &Tool, template: &str, name: &str, values: &[(&str, &str)]) {
    let template = tool.get::<HtmlTemplateElement>(&["template[data-t='", template, "']"].concat());
    let list = tool.get::<Element>(&["[data-o='", name, "']"].concat());
    let (Some(template), Some(list)) = (template, list) else { return };
    let item = template.content().first_element_child().and_then(|row| row.clone_node_with_deep(true).ok());
    let Some(item) = item.map(JsCast::unchecked_into::<Element>) else { return };
    for &(key, value) in values {
        if let Some(input) = entry(&item, key) {
            input.set_value(value);
        }
    }
    let _ = list.append_child(&item);
}

fn rows(tool: &Tool, name: &str) -> Vec<Element> {
    all(&tool.root, &["[data-o='", name, "'] > li"].concat())
}

fn style(tool: &Tool, preview: &str, style: &str) {
    if let Some(element) = tool.get::<Element>(&["[data-preview='", preview, "']"].concat()) {
        set_attr(&element, "style", Some(style));
    }
}

fn output(tool: &Tool, name: &str, css: &str) {
    tool.put(name, css);
    tool.copies(name, Some(css));
}

fn label(row: &Element, selector: &str, text: &str) {
    if let Some(element) = find::<Element>(row, selector) {
        element.set_text_content(Some(text));
    }
}

fn shadows(tool: &Tool) {
    let list = rows(tool, "layers");
    let alone = list.len() < 2;
    let layers: Vec<Shadow> = list
        .iter()
        .enumerate()
        .map(|(i, item)| {
            let n = (i + 1).to_string();
            label(item, "[data-label='layer']", &tool.fill("layer", &[("n", &n)]));
            if let Some(remove) = find::<Element>(item, "[data-act='remove-layer']") {
                set_attr(&remove, "aria-label", Some(&tool.fill("remove-layer", &[("n", &n)])));
                set_attr(&remove, "hidden", alone.then_some(""));
            }
            Shadow {
                x: number(&value(item, "x")),
                y: number(&value(item, "y")),
                blur: bounded(item, "blur", 0.0, f64::INFINITY),
                spread: number(&value(item, "spread")),
                color: value(item, "color"),
                opacity: bounded(item, "opacity", 0.0, 100.0),
                inset: find::<Element>(item, "[role=switch]")
                    .is_some_and(|s| s.get_attribute("aria-checked").as_deref() == Some("true")),
            }
        })
        .collect();
    tool.show("more-layers", layers.len() < 4);
    let css = calc::box_shadow(&layers);
    style(tool, "shadow", &format!("box-shadow:{css};border-radius:12px"));
    output(tool, "shadow-css", &format!("box-shadow: {css};"));
}

fn gradients(tool: &Tool) {
    let list = rows(tool, "stops");
    let alone = list.len() < 3;
    let stops: Vec<(String, f64)> = list
        .iter()
        .enumerate()
        .map(|(i, item)| {
            let n = (i + 1).to_string();
            label(item, "[data-label='color']", &tool.fill("stop-color", &[("n", &n)]));
            label(item, "[data-label='position']", &tool.fill("stop-position", &[("n", &n)]));
            if let Some(remove) = find::<Element>(item, "[data-act='remove-stop']") {
                set_attr(&remove, "aria-label", Some(&tool.fill("remove-stop", &[("n", &n)])));
                set_attr(&remove, "hidden", alone.then_some(""));
            }
            (value(item, "color"), bounded(item, "position", 0.0, 100.0))
        })
        .collect();
    tool.show("more-stops", stops.len() < 6);
    let kind = tool.text("gradient");
    tool.show("angle", kind != "radial");
    let css = calc::gradient(&kind, number(&tool.text("angle")), &stops);
    style(tool, "gradient", &format!("background:{css};border-radius:12px"));
    output(tool, "gradient-css", &format!("background: {css};"));
}

fn corners(tool: &Tool) {
    let corners = ["tl", "tr", "br", "bl"].map(|name| number(&tool.text(name)));
    let css = calc::border_radius(corners, &tool.text("unit"));
    style(tool, "radius", &["border-radius:", &css].concat());
    output(tool, "radius-css", &format!("border-radius: {css};"));
}

fn flex(tool: &Tool) {
    let read = |name: &str| tool.text(name);
    let (direction, wrap, justify, align) = (read("direction"), read("wrap"), read("justify"), read("align"));
    let gap = number(&read("gap")).max(0.0);
    let count = number(&read("items")).floor();
    let count = if count == 0.0 { 1.0 } else { count }.clamp(1.0, 12.0) as u32;
    let boxes: String = (0..count)
        .map(|i| format!(r#"<div style="height:{}px;width:{}px">{}</div>"#, 24 + i % 3 * 16, 40 + i % 4 * 12, i + 1))
        .collect();
    if let Some(preview) = tool.get::<Element>("[data-preview='flex']") {
        preview.set_inner_html(&boxes);
        let style = format!(
            "width:100%;height:11rem;flex-direction:{direction};flex-wrap:{wrap};justify-content:{justify};align-items:{align};gap:{}px",
            plain(gap)
        );
        set_attr(&preview, "style", Some(&style));
    }
    output(tool, "flex-css", &calc::flex_css(&direction, &wrap, &justify, &align, gap));
}

fn fluid(tool: &Tool) {
    let v = ["min", "max", "min-vp", "max-vp", "root"].map(|name| number(&tool.text(name)));
    let css = calc::fluid_clamp(v);
    tool.show("fluid", css.is_some());
    tool.show("fluid-error", css.is_none());
    let Some(css) = css else { return };
    output(tool, "fluid-css", &format!("font-size: {css};"));
    let [min, max, min_vp, max_vp, _] = v;
    for width in [320.0, 480.0, 768.0, 1024.0, 1280.0, 1920.0] {
        let slope = (max - min) / (max_vp - min_vp);
        let size = (min + slope * (width - min_vp)).max(min.min(max)).min(min.max(max));
        let name = ["at-", &plain(width)].concat();
        tool.out(&name, &[&written(size, &[("maximumFractionDigits", "1")]), "px"].concat());
    }
}

fn css_draw(tool: &Tool) {
    shadows(tool);
    gradients(tool);
    corners(tool);
    flex(tool);
    fluid(tool);
}

fn layer(tool: &Tool, values: [&str; 6]) {
    let [x, y, blur, spread, color, opacity] = values;
    let values = [("x", x), ("y", y), ("blur", blur), ("spread", spread), ("color", color), ("opacity", opacity)];
    row(tool, "layer", "layers", &values);
}

fn css(tool: &Tool) {
    layer(tool, ["0", "8", "24", "0", "#000000", "20"]);
    for (color, position) in [("#2563eb", "0"), ("#ff5c7a", "100")] {
        row(tool, "stop", "stops", &[("color", color), ("position", position)]);
    }
    css_draw(tool);
    tool.hear(move |tool, did: &Did| {
        if did.act("add-layer") {
            layer(tool, ["0", "2", "4", "0", "#000000", "15"]);
        } else if did.act("add-stop") {
            row(tool, "stop", "stops", &[("color", "#ffffff"), ("position", "50")]);
        } else if (did.act("remove-layer") || did.act("remove-stop"))
            && let Ok(Some(item)) = did.on.closest("li")
        {
            item.remove();
        }
        css_draw(tool);
    });
}
