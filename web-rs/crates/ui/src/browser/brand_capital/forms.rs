//! The contact and application forms (`ContactPage.tsx`, `ApplyPage.tsx`). Each checks its fields, gives each empty or
//! malformed one its own message and focuses the first, and thanks for a good one. Neither sends or keeps anything.

use std::rc::Rc;
use std::time::Duration;

use leptos::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{
    Element, HtmlElement, HtmlFormElement, HtmlInputElement, HtmlSelectElement, HtmlTextAreaElement,
    ScrollIntoViewOptions, ScrollLogicalPosition,
};

use super::super::dom::{Listener, all, build, esc, find, on, set_attr};
use super::super::motion::media;
use super::Ctx;
use super::extras::OnDrop;

type Held = Vec<Box<dyn std::any::Any>>;

fn value(field: &Element) -> String {
    if let Some(f) = field.dyn_ref::<HtmlInputElement>() {
        f.value()
    } else if let Some(f) = field.dyn_ref::<HtmlTextAreaElement>() {
        f.value()
    } else {
        field.dyn_ref::<HtmlSelectElement>().map(HtmlSelectElement::value).unwrap_or_default()
    }
}

fn malformed(field: &Element) -> bool {
    field.dyn_ref::<HtmlInputElement>().is_some_and(|f| f.validity().type_mismatch())
}

/// Brings the form's panel to the start of the screen, which is its stop, unless it is there already: whole on it, or
/// with `part`, any of it.
fn show(form: &Element, part: bool) {
    let Some(panel) = form.closest("[data-rc-panel]").ok().flatten() else { return };
    let r = panel.get_bounding_client_rect();
    let width = window().inner_width().ok().and_then(|w| w.as_f64()).unwrap_or(0.0);
    let there =
        if part { r.left() < width - 1.0 && r.right() > 1.0 } else { r.left() >= -1.0 && r.right() <= width + 1.0 };
    if there {
        return;
    }
    let options = ScrollIntoViewOptions::new();
    options.set_block(ScrollLogicalPosition::Nearest);
    options.set_inline(ScrollLogicalPosition::Start);
    panel.scroll_into_view_with_scroll_into_view_options(&options);
}

fn nearest(el: &Element) {
    let options = ScrollIntoViewOptions::new();
    options.set_block(ScrollLogicalPosition::Nearest);
    options.set_inline(ScrollLogicalPosition::Nearest);
    el.scroll_into_view_with_scroll_into_view_options(&options);
}

fn focus_still(el: &Element) {
    if let Some(el) = el.dyn_ref::<HtmlElement>() {
        let options = web_sys::FocusOptions::new();
        options.set_prevent_scroll(true);
        let _ = el.focus_with_options(&options);
    }
}

/// A field's message, under it; `None` takes it away.
fn error(field: &Element, id: &str, text: Option<&str>) {
    let Some(holder) = field.parent_element() else { return };
    if let Some(old) = find::<Element>(&holder, ".rc-field-error") {
        old.remove();
    }
    set_attr(field, "aria-invalid", text.map(|_| "true"));
    set_attr(field, "aria-describedby", text.map(|_| id));
    if let Some(text) = text {
        let html = ["<p id=\"", id, "\" class=\"rc-field-error rc-t-small\">", &esc(text), "</p>"].concat();
        if let Some(p) = build(&html) {
            let _ = holder.append_child(&p);
        }
    }
}

struct Check {
    name: &'static str,
    /// The word for an empty one.
    missing: &'static str,
}

struct Form {
    ctx: Rc<Ctx>,
    form: HtmlFormElement,
    status: Element,
    fields: Vec<(Check, Element)>,
    /// What the ids of the messages start with.
    prefix: &'static str,
    success: (&'static str, &'static str, &'static str),
    /// A select to put back as the page opened after `reset`.
    back: Option<(HtmlSelectElement, String)>,
    contact: bool,
}

impl Form {
    fn submit(&self) {
        let mut first = None;
        for (check, field) in &self.fields {
            let empty = value(field).trim().is_empty();
            let bad = check.name == "email" && !empty && malformed(field);
            let text = if empty {
                Some(self.ctx.word(check.missing))
            } else {
                bad.then(|| self.ctx.word("err-email-invalid"))
            };
            error(field, &[self.prefix, check.name, "-error"].concat(), text.as_deref());
            if text.is_some() && first.is_none() {
                first = Some(field);
            }
        }
        if let Some(field) = first {
            self.status.set_inner_html("");
            show(&self.form, !self.contact);
            focus_still(field);
            if !self.contact {
                nearest(field);
            }
            return;
        }
        // Nothing is sent: the form clears and the thanks takes its place.
        self.form.reset();
        if let Some((select, value)) = &self.back {
            select.set_value(value);
        }
        let (id, class, word) = self.success;
        self.status.set_inner_html(
            &[
                "<p id=\"",
                id,
                "\" class=\"rc-t-body ",
                class,
                "\" tabindex=\"-1\">",
                &esc(&self.ctx.word(word)),
                "</p>",
            ]
            .concat(),
        );
        if let Some(thanks) = self.status.first_element_child() {
            if !self.contact {
                nearest(&thanks);
            }
            show(&self.form, !self.contact);
            focus_still(&thanks);
        }
    }
}

fn wire(form: Form, listeners: &mut Vec<Listener>) {
    let form = Rc::new(form);
    for (check, field) in &form.fields {
        // A message goes as its field changes: at once on Contact, once the value is valid on an application.
        let name = check.name;
        for event in ["input", "change"] {
            let (form, field) = (form.clone(), field.clone());
            listeners.push(on(&field.clone(), event, move |_| {
                let valid = !value(&field).trim().is_empty() && (name != "email" || !malformed(&field));
                if (form.contact || valid) && field.has_attribute("aria-invalid") {
                    error(&field, &[form.prefix, name, "-error"].concat(), None);
                }
            }));
        }
    }
    let target = form.form.clone();
    listeners.push(on(&target, "submit", move |e| {
        e.prevent_default();
        form.submit();
    }));
}

/// The stop a `?type=` or `?program=` came for: opened once the tape has measured, unless the reader is elsewhere.
fn open_at(form: &HtmlFormElement, part: bool, held: &mut Held) {
    let form: Element = form.clone().into();
    let run = move || {
        let scroller = form.closest("[data-rc-scroller]").ok().flatten();
        if scroller.is_some_and(|s| s.scroll_left().abs() > 8) {
            return;
        }
        show(&form, part);
    };
    if let Ok(timer) = set_timeout_with_handle(run, Duration::from_millis(350)) {
        held.push(OnDrop::new(move || timer.clear()));
    }
}

fn query(name: &str) -> Option<String> {
    let search = window().location().search().ok()?;
    web_sys::UrlSearchParams::new_with_str(&search).ok()?.get(name)
}

fn fields(form: &HtmlFormElement, checks: &[(&'static str, &'static str)]) -> Vec<(Check, Element)> {
    checks
        .iter()
        .filter_map(|&(name, missing)| {
            let field = find::<Element>(form, &["[name=\"", name, "\"]"].concat())?;
            Some((Check { name, missing }, field))
        })
        .collect()
}

fn chosen(select: &HtmlSelectElement, wanted: Option<&str>, otherwise: &str) -> (String, bool) {
    let known = wanted
        .filter(|w| all::<Element>(select, "option").iter().any(|o| o.get_attribute("value").as_deref() == Some(*w)));
    let value = known.unwrap_or(otherwise).to_owned();
    select.set_value(&value);
    (value, known.is_some())
}

pub fn contact(ctx: &Rc<Ctx>, root: &HtmlElement, listeners: &mut Vec<Listener>, held: &mut Held) {
    let Some(form) = find::<HtmlFormElement>(root, ".rc-contact-form") else { return };
    let Some(status) = find::<Element>(&form, ".rc-contact-status") else { return };
    let back = find::<HtmlSelectElement>(&form, "#inquiry-type").map(|select| {
        let (value, named) = chosen(&select, query("type").as_deref(), "Investment Banking");
        if named {
            open_at(&form, false, held);
        }
        (select, value)
    });
    // A short phone shows the form in two stops, and only there does the panel take an axis value.
    if media("(max-width: 819px) and (max-height: 700px)")
        && let Some(panel) = form.closest("[data-rc-panel]").ok().flatten()
    {
        set_attr(&panel, "data-x", Some("180"));
    }
    let checks = [("name", "err-name"), ("email", "err-email"), ("message", "err-message")];
    let fields = fields(&form, &checks);
    wire(
        Form {
            ctx: ctx.clone(),
            status,
            fields,
            prefix: "",
            success: ("form-success", "rc-contact-success", "sent"),
            back,
            contact: true,
            form,
        },
        listeners,
    );
}

pub fn apply(ctx: &Rc<Ctx>, root: &HtmlElement, listeners: &mut Vec<Listener>, held: &mut Held) {
    let Some(form) = find::<HtmlFormElement>(root, ".rc-apply-form") else { return };
    let Some(status) = find::<Element>(&form, ".rc-apply-status") else { return };
    let students = find::<HtmlSelectElement>(&form, "#apply-program");
    let back = students.map(|select| {
        let (value, named) = chosen(&select, query("program").as_deref(), "campus");
        if named {
            open_at(&form, true, held);
        }
        (select, value)
    });
    let checks: &[(&str, &str)] = if back.is_some() {
        &[
            ("name", "err-name"),
            ("email", "err-email"),
            ("business", "err-business"),
            ("school", "err-school"),
            ("why", "err-why"),
        ]
    } else {
        &[
            ("name", "err-name"),
            ("email", "err-email"),
            ("business", "err-business"),
            ("employer", "err-employer"),
            ("role", "err-role"),
            ("why", "err-why"),
        ]
    };
    let fields = fields(&form, checks);
    wire(
        Form {
            ctx: ctx.clone(),
            status,
            fields,
            prefix: "apply-",
            success: ("apply-success", "rc-apply-success", "apply-sent"),
            back,
            contact: false,
            form,
        },
        listeners,
    );
}
