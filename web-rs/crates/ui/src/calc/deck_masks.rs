//! Picture occlusion without a browser: the rules and geometry of `lib/study/occlusion.ts`, and the mask editor's
//! markup (`OcclusionEditor`). `browser/deck_masks.rs` does what is pressed and dragged.

use serde::{Deserialize, Serialize};

use super::deck::{CardError, Masks, units};
use super::deck_form::button;
use super::html::esc;
use crate::i18n::use_t;
use crate::icons::{Icon, markup};
use crate::ui::button::{Size, Variant};

pub const MAX_MASKS: usize = 20;
pub const MIN_SIZE: f64 = 0.02;
pub const LABEL_MAX: usize = 200;
const SLACK: f64 = 1e-6;

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Mask {
    pub id: u32,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    #[serde(default)]
    pub label: String,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Mask {
    pub fn rect(&self) -> Rect {
        Rect { x: self.x, y: self.y, w: self.w, h: self.h }
    }

    pub fn place(&mut self, to: Rect) {
        (self.x, self.y, self.w, self.h) = (to.x, to.y, to.w, to.h);
    }
}

fn round(n: f64) -> f64 {
    (n * 10_000.0).round() / 10_000.0
}

fn within(n: f64, low: f64, high: f64) -> f64 {
    n.min(high).max(low)
}

pub fn next_id(masks: &[Mask], floor: u32) -> u32 {
    masks.iter().map(|m| m.id).fold(floor, u32::max) + 1
}

/// A rectangle dragged out between two points, held to the picture and the smallest size (`boxFromDrag`).
pub fn from_drag(a: (f64, f64), b: (f64, f64)) -> Rect {
    let (x0, y0) = (within(a.0.min(b.0), 0.0, 1.0), within(a.1.min(b.1), 0.0, 1.0));
    let (x1, y1) = (within(a.0.max(b.0), 0.0, 1.0), within(a.1.max(b.1), 0.0, 1.0));
    let (w, h) = (MIN_SIZE.max(x1 - x0), MIN_SIZE.max(y1 - y0));
    Rect { x: round(x0.min(1.0 - w)), y: round(y0.min(1.0 - h)), w: round(w), h: round(h) }
}

pub fn nudge(r: Rect, dx: f64, dy: f64) -> Rect {
    Rect { x: round(within(r.x + dx, 0.0, 1.0 - r.w)), y: round(within(r.y + dy, 0.0, 1.0 - r.h)), ..r }
}

pub fn resize(r: Rect, dw: f64, dh: f64) -> Rect {
    Rect { w: round(within(r.w + dw, MIN_SIZE, 1.0 - r.x)), h: round(within(r.h + dh, MIN_SIZE, 1.0 - r.y)), ..r }
}

/// One corner taken to a point, the opposite one held (`dragCorner`).
pub fn corner(r: Rect, corner: &str, to: (f64, f64)) -> Rect {
    let x = if corner.ends_with('w') { r.x + r.w } else { r.x };
    let y = if corner.starts_with('n') { r.y + r.h } else { r.y };
    from_drag((x, y), to)
}

/// What `checkOcclusion` refuses in masks the editor made.
pub fn check(masks: &[Mask]) -> Result<(), CardError> {
    if masks.is_empty() {
        return Err(CardError::NoMasks);
    }
    if masks.len() > MAX_MASKS {
        return Err(CardError::TooManyMasks);
    }
    for mask in masks {
        let label = mask.label.trim();
        if label.is_empty() || units(label) > LABEL_MAX {
            return Err(CardError::MaskLabel);
        }
        if mask.x < 0.0 || mask.y < 0.0 || mask.x + mask.w > 1.0 + SLACK || mask.y + mask.h > 1.0 + SLACK {
            return Err(CardError::MaskOutside);
        }
        if mask.w < MIN_SIZE - SLACK || mask.h < MIN_SIZE - SLACK {
            return Err(CardError::MaskSmall);
        }
    }
    Ok(())
}

pub fn read(masks: Option<&Masks>) -> (String, Vec<Mask>) {
    let Some(found) = masks else { return ("hide-all".to_owned(), Vec::new()) };
    let list = found.masks.iter().filter_map(|m| serde_json::from_value(m.clone()).ok()).collect();
    (found.mode.clone(), list)
}

pub fn percent(n: f64) -> String {
    [(round(n) * 100.0).to_string(), "%".to_owned()].concat()
}

pub fn style(r: Rect) -> String {
    ["left:", &percent(r.x), ";top:", &percent(r.y), ";width:", &percent(r.w), ";height:", &percent(r.h)].concat()
}

pub fn mode_hint(mode: &str) -> &'static str {
    let t = use_t("occlusion-cards");
    if mode == "hide-one" {
        t.s("mode-hide-one-hint", "Only the mask being asked is covered; the rest of the picture shows.")
    } else {
        t.s("mode-hide-all-hint", "Every mask is covered, and one is asked. The others stay covered after the answer.")
    }
}

/// The boxes over the picture.
pub fn boxes(masks: &[Mask], selected: Option<u32>) -> String {
    masks
        .iter()
        .enumerate()
        .map(|(i, m)| {
            let chosen = selected == Some(m.id);
            let corners: String = if chosen {
                ["nw", "ne", "sw", "se"].iter().map(|c| [r#"<i data-corner=""#, c, r#""></i>"#].concat()).collect()
            } else {
                String::new()
            };
            [
                r#"<div class="dk-mask" aria-hidden="true" data-mask=""#,
                &m.id.to_string(),
                r#"""#,
                if chosen { " data-selected" } else { "" },
                r#" style=""#,
                &style(m.rect()),
                r#""><b>"#,
                &(i + 1).to_string(),
                "</b>",
                &corners,
                "</div>",
            ]
            .concat()
        })
        .collect()
}

/// What the surface says it is, by what is selected.
pub fn surface_label(masks: &[Mask], selected: Option<u32>) -> String {
    let t = use_t("occlusion-cards");
    match masks.iter().position(|m| selected == Some(m.id)) {
        Some(at) => t
            .with(
                "surface-label-selected",
                "Picture with masks. Mask {{n}} of {{of}} is selected: arrow keys move it, Shift with the arrow keys resizes it, Delete removes it.",
                &[("n", &(at + 1)), ("of", &masks.len())],
            )
            .into_owned(),
        None => t
            .s("surface-label", "Picture with masks. Select a mask in the list, or drag on the picture to add one.")
            .to_owned(),
    }
}

fn row(at: usize, of: usize, mask: &Mask, selected: bool, errors: bool) -> String {
    let t = use_t("occlusion-cards");
    let n = at + 1;
    let id = mask.id.to_string();
    let named = |key: &str, english: &'static str| esc(&t.with(key, english, &[("n", &n)]));
    let tool = |act: &str, icon: Icon, label: &str, off: bool| {
        [
            r#"<button type="button" class="dk-tool" data-act=""#,
            act,
            r#"" data-mask=""#,
            &id,
            r#"" aria-label=""#,
            label,
            r#"" title=""#,
            label,
            r#"""#,
            if off { " disabled" } else { "" },
            ">",
            &markup(icon, "h-5 w-5"),
            "</button>",
        ]
        .concat()
    };
    let missing = errors && mask.label.trim().is_empty();
    [
        r#"<li><button type="button" class="dk-mask-n" data-act="select-mask" data-mask=""#,
        &id,
        r#"" aria-pressed=""#,
        if selected { "true" } else { "false" },
        r#"" aria-label=""#,
        &named("select-mask", "Select mask {{n}}"),
        r#"">"#,
        &n.to_string(),
        r#"</button><div class="dk-mask-name"><input dir="auto" data-label data-mask=""#,
        &id,
        r#"" maxlength="200" value=""#,
        &esc(&mask.label),
        r#"" aria-label=""#,
        &named("label-field", "Label for mask {{n}}"),
        r#"" placeholder=""#,
        &esc(t.s("label-placeholder", "What is covered")),
        r#"""#,
        if missing { r#" aria-invalid="true""# } else { "" },
        r#"><p class="dk-error" role="alert" data-label-error"#,
        if missing { "" } else { " hidden" },
        ">",
        &esc(t.s("label-required", "Label this mask")),
        "</p></div>",
        &tool("mask-up", Icon::ArrowUp, &named("move-up", "Move mask {{n}} up"), at == 0),
        &tool("mask-down", Icon::ArrowDown, &named("move-down", "Move mask {{n}} down"), n == of),
        &tool("mask-delete", Icon::Trash2, &named("delete-mask", "Delete mask {{n}}"), false),
        "</li>",
    ]
    .concat()
}

/// What a form's editor shows: the picture's address and words, when there is one.
pub struct Editor<'a> {
    pub uid: &'a str,
    pub picture: Option<(&'a str, &'a str)>,
    pub mode: &'a str,
    pub masks: &'a [Mask],
    pub selected: Option<u32>,
    /// The form was sent: a mask without a label is marked.
    pub errors: bool,
}

/// The inside of a form's `[data-occlusion]`.
pub fn editor(e: &Editor) -> String {
    let t = use_t("occlusion-cards");
    let Some((url, alt)) = e.picture else {
        return [
            r#"<p class="dk-meta" data-picture-first>"#,
            &esc(t.s("picture-first", "Add the picture first: the masks are drawn over it.")),
            "</p>",
        ]
        .concat();
    };
    let alt =
        if alt.trim().is_empty() { t.s("picture-undescribed", "Picture without a description") } else { alt.trim() };
    let uid = esc(e.uid);
    let option = |value: &str, label: &str| {
        let chosen = if e.mode == value { " selected" } else { "" };
        [r#"<option value=""#, value, r#"""#, chosen, ">", &esc(label), "</option>"].concat()
    };
    let rows: String =
        e.masks.iter().enumerate().map(|(i, m)| row(i, e.masks.len(), m, e.selected == Some(m.id), e.errors)).collect();
    let none = if e.masks.is_empty() {
        [
            r#"<p class="dk-meta">"#,
            &esc(t.s("no-masks", "No masks yet. Drag on the picture, or press Add mask.")),
            "</p>",
        ]
        .concat()
    } else {
        String::new()
    };
    let add = button(
        Variant::Default,
        Size::Default,
        "add-mask",
        &[&markup(Icon::Plus, "h-4 w-4"), " ", &esc(t.s("add-mask", "Add mask"))].concat(),
        if e.masks.len() >= MAX_MASKS { " disabled" } else { "" },
    );
    [
        r#"<label class="dk-field"><span>"#,
        &esc(t.s("mode-label", "Mode")),
        r#"</span><select data-slot="select" data-mask-mode>"#,
        &option("hide-all", t.s("mode-hide-all", "Hide all masks")),
        &option("hide-one", t.s("mode-hide-one", "Hide one mask")),
        r#"</select><small data-mode-hint>"#,
        &esc(mode_hint(e.mode)),
        r#"</small></label><div class="dk-mask-cols"><div><div class="dk-surface" data-surface role="application" tabindex="0" aria-label=""#,
        &esc(&surface_label(e.masks, e.selected)),
        r#"" aria-describedby=""#,
        &uid,
        r#"-draw"><div class="dk-board" data-board><img src=""#,
        &esc(url),
        r#"" alt=""#,
        &esc(alt),
        r#"" draggable="false"><div data-layer>"#,
        &boxes(e.masks, e.selected),
        r#"</div></div></div><p class="dk-meta" id=""#,
        &uid,
        r#"-draw">"#,
        &esc(t.s(
            "draw-hint",
            "Drag on the picture to add a mask. Drag a mask to move it and its corners to resize it. With a mask selected, the arrow keys move it by 1 %, Shift with the arrow keys resizes it, and Delete removes it.",
        )),
        r#"</p></div><div><div class="dk-mask-head"><h3>"#,
        &esc(t.s("masks-heading", "Masks")),
        r#"</h3><span class="dk-meta" dir="ltr">"#,
        &e.masks.len().to_string(),
        " / ",
        &MAX_MASKS.to_string(),
        "</span></div>",
        &none,
        r#"<ol class="dk-rows dk-mask-list">"#,
        &rows,
        "</ol>",
        &add,
        "</div></div>",
    ]
    .concat()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mask_stays_in_the_picture() {
        let r = from_drag((0.9, 0.9), (1.4, 0.901));
        assert_eq!(r, Rect { x: 0.9, y: 0.9, w: 0.1, h: 0.02 });
        assert_eq!(nudge(r, 0.01, 0.0).x, 0.9);
        assert_eq!(resize(r, -1.0, 0.01), Rect { w: 0.02, h: 0.03, ..r });
        let base = Rect { x: 0.2, y: 0.2, w: 0.2, h: 0.2 };
        assert_eq!(corner(base, "nw", (0.1, 0.1)), Rect { x: 0.1, y: 0.1, w: 0.3, h: 0.3 });
    }

    #[test]
    fn a_mask_needs_a_label_and_a_new_id() {
        let mask = |id, label: &str| Mask { id, x: 0.0, y: 0.0, w: 0.5, h: 0.5, label: label.into() };
        assert_eq!(check(&[]), Err(CardError::NoMasks));
        assert_eq!(check(&[mask(1, "  ")]), Err(CardError::MaskLabel));
        assert_eq!(check(&[mask(1, "a")]), Ok(()));
        assert_eq!(next_id(&[mask(2, "a")], 5), 6);
    }
}
