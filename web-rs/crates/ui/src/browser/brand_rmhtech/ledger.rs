//! /adaptive-intelligence/ledger: the register's values can be edited, and every hash from there down is made again.

use std::cell::RefCell;
use std::rc::Rc;

use wasm_bindgen::JsCast;
use web_sys::{Element, HtmlInputElement};

use super::super::dom::{all, find, set_attr};
use super::super::listen;
use crate::calc::html::esc;
use crate::calc::rmhtech::ledger::{HASHES, chain};
use crate::i18n::use_t;

const CELLS: [&str; 4] = [".lg-c-run", ".lg-c-model", ".lg-c-params", ".lg-c-outputs"];

struct Register {
    page: Element,
    rows: Vec<Element>,
    /// The lines as published, and as they read now.
    first: Vec<[String; 5]>,
    now: RefCell<Vec<[String; 5]>>,
}

pub(super) fn attach(page: &Element) {
    let rows = all::<Element>(page, ".lg-row");
    let text =
        |row: &Element, cell: &str| find::<Element>(row, cell).and_then(|c| c.text_content()).unwrap_or_default();
    let first: Vec<[String; 5]> = rows
        .iter()
        .map(|row| {
            let [run, model, params, outputs] = CELLS.map(|c| text(row, &["td", c].concat()));
            [text(row, "th.lg-c-no"), run, model, params, outputs]
        })
        .collect();
    let now = RefCell::new(first.clone());
    let register = Rc::new(Register { page: page.clone(), rows, first, now });
    let Some(buttons) = find::<Element>(page, ".lg-buttons") else { return };
    let pressed = register.clone();
    listen(&buttons, "click", false, move |event| {
        let Some(button) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
        let Ok(Some(button)) = button.closest("button") else { return };
        if button.class_list().contains("ai-btn--ghost") {
            pressed.reset();
        } else {
            pressed.edit(button.get_attribute("aria-pressed").as_deref() != Some("true"));
        }
    });
    let typed = register.clone();
    if let Some(table) = find::<Element>(page, ".lg-reg") {
        listen(&table, "input", false, move |event| {
            let Some(field) = event.target().and_then(|t| t.dyn_into::<HtmlInputElement>().ok()) else { return };
            let Ok(Some(row)) = field.closest(".lg-row") else { return };
            let Some(i) = typed.rows.iter().position(|r| *r == row) else { return };
            let Some(cell) = CELLS.iter().position(|c| field.closest(c).ok().flatten().is_some()) else { return };
            typed.now.borrow_mut()[i][cell + 1] = field.value();
            typed.draw();
        });
    }
}

impl Register {
    /// The four named cells of a row, with its column's heading.
    fn cells(&self, row: &Element) -> Vec<(Element, String)> {
        CELLS
            .iter()
            .filter_map(|c| find::<Element>(row, &["td", c].concat()))
            .map(|cell| {
                let head = cell.get_attribute("data-label").unwrap_or_default();
                (cell, head)
            })
            .collect()
    }

    fn edit(&self, on: bool) {
        let t = use_t("c-rmhtech");
        if let Some(button) = find::<Element>(&self.page, ".lg-buttons button") {
            set_attr(&button, "aria-pressed", Some(if on { "true" } else { "false" }));
            let label = if on { t.s("ledger.edit.off", "Stop editing") } else { t.s("ledger.edit.on", "Edit a value") };
            button.set_text_content(Some(label));
        }
        let number = t.s("ledger.col.no", "No.");
        for (row, values) in self.rows.iter().zip(self.now.borrow().iter()) {
            for ((cell, head), value) in self.cells(row).iter().zip(values.iter().skip(1)) {
                if on {
                    let label = [head.as_str(), ", ", number, " ", values[0].trim()].concat();
                    let input = [
                        "<input class=\"lg-in\" type=\"text\" spellcheck=\"false\" autocomplete=\"off\" value=\"",
                        &esc(value),
                        "\" aria-label=\"",
                        &esc(&label),
                        "\">",
                    ]
                    .concat();
                    cell.set_inner_html(&input);
                } else {
                    cell.set_text_content(Some(value));
                }
            }
        }
    }

    fn reset(&self) {
        *self.now.borrow_mut() = self.first.clone();
        for (row, values) in self.rows.iter().zip(&self.first) {
            for ((cell, _), value) in self.cells(row).iter().zip(values.iter().skip(1)) {
                match find::<HtmlInputElement>(cell, "input") {
                    Some(input) => input.set_value(value),
                    None => cell.set_text_content(Some(value)),
                }
            }
        }
        self.draw();
    }

    fn draw(&self) {
        let t = use_t("c-rmhtech");
        let now = self.now.borrow();
        let hashes = chain(&now);
        let short = |h: &str| h.get(..16).unwrap_or(h).to_owned();
        let altered: Vec<bool> = hashes.iter().zip(HASHES).map(|(h, was)| h != was).collect();
        let first = altered.iter().position(|a| *a);
        let mut any_changed = false;
        for (i, row) in self.rows.iter().enumerate() {
            let (Some(values), Some(published), Some(hash)) = (now.get(i), self.first.get(i), hashes.get(i)) else {
                continue;
            };
            let changed = values != published;
            any_changed |= changed;
            let altered = altered.get(i).copied().unwrap_or_default();
            let state = if changed {
                "edited"
            } else if altered {
                "altered"
            } else {
                "ok"
            };
            set_attr(row, "data-state", Some(state));
            let Some(cell) = find::<Element>(row, "td.lg-c-hash") else { continue };
            let html = if altered {
                let was = HASHES.get(i).map(|h| short(h)).unwrap_or_default();
                let flag =
                    if changed { t.s("ledger.st.edited", "edited") } else { t.s("ledger.st.altered", "altered") };
                [
                    "<s class=\"lg-old\">",
                    &was,
                    "</s><span class=\"lg-new\">",
                    &short(hash),
                    "</span><span class=\"lg-flag\"><span aria-hidden=\"true\">✕ </span>",
                    &esc(flag),
                    "</span>",
                ]
                .concat()
            } else {
                [
                    "<span class=\"lg-hash\">",
                    &short(hash),
                    "</span><span class=\"lg-flag lg-flag--ok\"><span aria-hidden=\"true\">✓ </span>",
                    &esc(t.s("ledger.st.ok", "matches")),
                    "</span>",
                ]
                .concat()
            };
            // Written only when it changes, so that the new hash's arrival plays once.
            if cell.inner_html() != html {
                cell.set_inner_html(&html);
            }
        }
        if let Some(reset) = find::<Element>(&self.page, ".lg-buttons .ai-btn--ghost") {
            set_attr(&reset, "disabled", (first.is_none() && !any_changed).then_some(""));
        }
        let Some(status) = find::<Element>(&self.page, ".lg-status") else { return };
        set_attr(&status, "data-broken", first.map(|_| ""));
        let said = match first {
            None => t.s("ledger.status.ok", "Every line matches its recorded hash.").to_owned(),
            Some(first) => t
                .with(
                    "ledger.status.broken",
                    "Line {{first}} was edited. {{n}} of {{total}} hashes no longer match; the {{above}} lines above it are unchanged.",
                    &[
                        ("first", &(first + 1)),
                        ("n", &altered.iter().filter(|a| **a).count()),
                        ("total", &self.rows.len()),
                        ("above", &first),
                    ],
                )
                .into_owned(),
        };
        let mark = if first.is_none() { "✓" } else { "✕" };
        status.set_inner_html(
            &["<span class=\"lg-status-mark\" aria-hidden=\"true\">", mark, "</span>", &esc(&said)].concat(),
        );
    }
}
