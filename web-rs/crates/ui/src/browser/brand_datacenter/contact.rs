//! The capacity desk: the log book written as the fields are filled, the cord to the chosen jack, and the enquiry
//! handed to the reader's mail client. Nothing is sent from the page.

use std::rc::Rc;

use leptos::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{
    Element, HtmlElement, HtmlFormElement, HtmlInputElement, HtmlTemplateElement, HtmlTextAreaElement, ResizeObserver,
};

use super::{all, find, listen, pressed, set_attr};

const DESK: &str = "capacity@rmhdatacenter.com";

struct Enquiry {
    name: String,
    email: String,
    organisation: String,
    intent: String,
    power: String,
    region: String,
    detail: String,
}

impl Enquiry {
    fn read(form: &Element) -> Self {
        let value = |name: &str| {
            find::<HtmlInputElement>(form, &["input[name=\"", name, "\"]"].concat())
                .map(|i| i.value())
                .unwrap_or_default()
        };
        Enquiry {
            name: value("name"),
            email: value("email"),
            organisation: value("organisation"),
            intent: find::<HtmlInputElement>(form, "input[name=\"intent\"]:checked")
                .map(|i| i.value())
                .unwrap_or_default(),
            power: value("power"),
            region: value("region"),
            detail: find::<HtmlTextAreaElement>(form, "textarea").map(|t| t.value()).unwrap_or_default(),
        }
    }

    fn trimmed(self) -> Self {
        let trim = |s: String| s.trim().to_string();
        Enquiry {
            name: trim(self.name),
            email: trim(self.email),
            organisation: trim(self.organisation),
            intent: self.intent,
            power: trim(self.power),
            region: trim(self.region),
            detail: trim(self.detail),
        }
    }

    /// The header lines, in the order the log book writes them and the mail carries them.
    fn lines(&self) -> [(&'static str, String); 5] {
        let contact = if self.name.is_empty() && self.email.is_empty() {
            String::new()
        } else {
            format!("{} <{}>", self.name, self.email)
        };
        let or_dash = |s: &String| if s.is_empty() { "—".to_string() } else { s.clone() };
        [
            ("Organisation", self.organisation.clone()),
            ("Contact", contact),
            ("Desk", self.intent.clone()),
            ("Power envelope", or_dash(&self.power)),
            ("Regions", or_dash(&self.region)),
        ]
    }

    fn mailto(&self) -> String {
        let mut body: Vec<String> = self.lines().iter().map(|(k, v)| format!("{k}: {v}")).collect();
        body.push(String::new());
        body.push(self.detail.clone());
        let encode = |s: &str| String::from(js_sys::encode_uri_component(s));
        let subject = format!("{} — {}", self.intent, self.organisation);
        format!("mailto:{DESK}?subject={}&body={}", encode(&subject), encode(&body.join("\n")))
    }
}

fn write_log(page: &Element, form: &Element) {
    let enquiry = Enquiry::read(form);
    if let Some(subject) = find::<Element>(page, ".ct-log-subject span") {
        let organisation = if enquiry.organisation.is_empty() { "…" } else { &enquiry.organisation };
        subject.set_text_content(Some(&format!("{} — {organisation}", enquiry.intent)));
    }
    let mut values: Vec<String> = enquiry.lines().into_iter().map(|(_, v)| v).collect();
    values.push(enquiry.detail.clone());
    for (row, value) in all::<Element>(page, ".ct-log-lines > div").iter().zip(values) {
        let written = !value.trim().is_empty() && value != "—";
        set_attr(row, "data-empty", (!written).then_some("true"));
        if let Some(out) = find::<Element>(row, "dd") {
            out.set_text_content(Some(if value.is_empty() { "…" } else { &value }));
        }
    }
    for jack in all::<Element>(form, ".ct-jack") {
        let on = jack.get_attribute("data-jack").as_deref() == Some(enquiry.intent.as_str());
        set_attr(&jack, "data-on", on.then_some("true"));
    }
}

/// From the shelf, up the far gutter, along the gap under the chosen jack's row, into the jack.
fn cord(board: &Element) {
    let Some(jack) = find::<Element>(board, ".ct-jack[data-on=\"true\"]") else { return };
    let b = board.get_bounding_client_rect();
    let j = jack.get_bounding_client_rect();
    let x = j.left() - b.left() + j.width() / 2.0;
    let into = j.top() - b.top() + j.height() / 2.0;
    let gap = j.bottom() - b.top() + 5.0;
    let rtl = window()
        .get_computed_style(board)
        .ok()
        .flatten()
        .and_then(|s| s.get_property_value("direction").ok())
        .is_some_and(|d| d == "rtl");
    let gutter = if rtl { 7.0 } else { b.width() - 7.0 };
    let n = crate::browser::dom::number;
    let d = [
        "M",
        &n(x),
        " ",
        &n(into),
        "V",
        &n(gap),
        "H",
        &n(gutter),
        "V",
        &n(b.height() - 34.0),
        "H",
        &n(b.width() / 2.0),
    ]
    .concat();
    let svg = match find::<Element>(board, ".ct-cord") {
        Some(svg) => svg,
        None => {
            let Ok(svg) = document().create_element_ns(Some("http://www.w3.org/2000/svg"), "svg") else { return };
            set_attr(&svg, "class", Some("ct-cord"));
            set_attr(&svg, "aria-hidden", Some("true"));
            let _ = board.insert_before(&svg, board.first_child().as_ref());
            svg
        }
    };
    // A new path when the jack changes, so that the cord is run again.
    let same =
        find::<Element>(&svg, "path").is_some_and(|p| p.get_attribute("data-jack") == jack.get_attribute("data-jack"));
    if same {
        if let Some(path) = find::<Element>(&svg, "path") {
            set_attr(&path, "d", Some(&d));
        }
    } else {
        let desk = crate::browser::dom::esc(&jack.get_attribute("data-jack").unwrap_or_default());
        svg.set_inner_html(&format!("<path d=\"{d}\" pathLength=\"1\" data-jack=\"{desk}\"></path>"));
    }
}

pub fn attach(root: &Element) {
    let Some(page) = find::<Element>(root, ".ct-page") else { return };
    let Some(form) = find::<HtmlFormElement>(&page, "#ct-form") else { return };
    let Some(board) = find::<Element>(&page, ".ct-board") else { return };
    write_log(&page, &form);
    cord(&board);
    let drawn = board.clone();
    let resized = wasm_bindgen::prelude::Closure::<dyn FnMut()>::new(move || cord(&drawn));
    if let Ok(observer) = ResizeObserver::new(resized.into_js_value().unchecked_ref()) {
        observer.observe(&board);
    }
    for name in ["input", "change"] {
        let (page, within, board) = (page.clone(), form.clone(), board.clone());
        listen(&form, name, false, move |_| {
            write_log(&page, &within);
            cord(&board);
        });
    }
    let (within, shown) = (form.clone(), page.clone());
    listen(&form, "submit", false, move |event| {
        event.prevent_default();
        let href = Enquiry::read(&within).trimmed().mailto();
        if find::<Element>(&shown, ".ct-sent").is_none() {
            let block =
                find::<HtmlTemplateElement>(&shown, ".ct-sent-t").and_then(|t| t.content().first_element_child());
            if let (Some(block), Some(aside)) = (block, find::<Element>(&shown, ".ct-right")) {
                if let Ok(copy) = block.clone_node_with_deep(true) {
                    let _ = aside.append_child(&copy);
                }
            }
        }
        let _ = window().location().set_href(&href);
    });
    let copied: Rc<Element> = Rc::new(page.clone());
    listen(&page, "click", false, move |event| {
        let Some(button) = pressed(&event, ".ct-copy").filter(|b| copied.contains(Some(b))) else { return };
        let Ok(button) = button.dyn_into::<HtmlElement>() else { return };
        let clipboard = window().navigator().clipboard();
        if clipboard.is_undefined() {
            return;
        }
        let written = wasm_bindgen_futures::JsFuture::from(clipboard.write_text(DESK));
        wasm_bindgen_futures::spawn_local(async move {
            if written.await.is_ok() {
                button.set_text_content(button.get_attribute("data-copied").as_deref());
            }
        });
    });
}
