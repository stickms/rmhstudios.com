//! The tools that write many tags at once. Each shows what every file would get before anything is changed.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use wasm_bindgen::JsCast;
use web_sys::{Element, HtmlInputElement, HtmlSelectElement};

use super::super::kit;
use super::draw::{W, button, group_title, select, switch};
use super::{Shared, morph};
use crate::browser::dom::{self, find};
use crate::calc::html::esc;
use crate::calc::tool::metadata::batch::{Case, change_case, parse_titles, replace_text, tidy_text};
use crate::calc::tool::metadata::fields::{self, Family, Input, input_of, label_key};
use crate::calc::tool::metadata::patterns;
use crate::calc::tool::metadata::session::{self as s, Fields, Id};
use crate::islands::dialog::{self, Dialog, Look};
use crate::ui::button::PRIMARY;

struct State {
    which: &'static str,
    family: Family,
    targets: Vec<Id>,
    title: String,
    /// The pasted titles, or the pattern.
    text: String,
    what: String,
    place: String,
    find: String,
    with: String,
    matching: bool,
    case: String,
}

fn name_of<'a>(files: &'a s::Files, id: &Id) -> &'a str {
    files.get(id).map_or("", |f| f.name.as_str())
}

/// The fields the group's text tool may change.
fn text_fields(app: &Shared, st: &State) -> Vec<&'static str> {
    let m = app.m.borrow();
    let supported = s::supported(&m.files, &st.targets);
    let (main, more) = fields::family_fields(st.family, |f| supported.contains(f));
    main.into_iter()
        .chain(more)
        .filter(|f| matches!(input_of(f), Input::Text | Input::Long | Input::List | Input::Genre))
        .collect()
}

fn changed_text(st: &State, text: &str) -> String {
    match st.what.as_str() {
        "replace" => replace_text(text, &st.find, &st.with, st.matching),
        "case" => {
            let case = match st.case.as_str() {
                "sentence" => Case::Sentence,
                "upper" => Case::Upper,
                "lower" => Case::Lower,
                _ => Case::Title,
            };
            change_case(text, case)
        }
        _ => tidy_text(text),
    }
}

/// What each file has now, and what it would get: both already markup.
fn outcome(w: &W, rows: &[(String, String)]) -> String {
    if rows.is_empty() {
        return String::new();
    }
    let rows: String = rows
        .iter()
        .map(|(from, to)| {
            format!(r#"<li><span class="md-from" dir="auto">{from}</span><span dir="auto">{to}</span></li>"#)
        })
        .collect();
    format!(
        r#"<div class="md-outcome" data-key="outcome"><h3 class="t-label">{}</h3><ul>{rows}</ul></div>"#,
        w.s("md-preview")
    )
}

fn apply_button(words: &str, ready: bool) -> String {
    let off = if ready { "" } else { "disabled" };
    format!(
        r#"<div class="md-apply" data-key="apply"><button type="button" data-slot="button" data-variant="primary" class="{PRIMARY}" data-act="apply" {off}>{words}</button></div>"#
    )
}

fn field(id: &str, title: &str, control: &str) -> String {
    format!(
        r#"<div class="md-field" data-key="{id}"><span class="md-label"><label for="{id}">{title}</label></span>{control}</div>"#
    )
}

fn text_input(id: &str, value: &str, attrs: &str) -> String {
    format!(
        r#"<input class="md-input" type="text" id="{id}" data-d="{id}" value="{}" autocomplete="off" {attrs}>"#,
        esc(value)
    )
}

/// The pattern, with its fields as buttons that write themselves in where the caret is.
fn pattern_field(w: &W, app: &Shared, st: &State) -> String {
    let m = app.m.borrow();
    let supported = s::supported(&m.files, &st.targets);
    let valid = patterns::parse(&st.text).is_some();
    let buttons: String = patterns::PATTERN_FIELDS
        .iter()
        .filter(|f| supported.contains(**f))
        .map(|f| button("insert", None, &w.s(label_key(f, st.family)), &format!(r#"data-token="{{{f}}}""#)))
        .collect();
    let invalid = if valid { "" } else { r#"aria-invalid="true""# };
    let bad = if valid { String::new() } else { format!(r#"<p class="md-problem">{}</p>"#, w.s("md-pattern-bad")) };
    let control = format!(
        r#"{}<div class="md-tokens">{buttons}</div>{bad}"#,
        text_input("md-pattern", &st.text, &[r#"dir="ltr" spellcheck="false" "#, invalid].concat())
    );
    field("md-pattern", &w.s("md-pattern"), &control)
}

/// The dialog's body, and what pressing its button would do.
fn body(app: &Shared, st: &State) -> (String, Change) {
    let w = W(&app.tool);
    let head = format!(
        r#"<div class="{}" data-key="head"><h2 data-dialog-title class="t-heading">{}</h2><p data-dialog-description class="text-sm text-site-text-muted"><bdi>{}</bdi></p></div>"#,
        dialog::HEADER,
        w.s(&["md-tool-", st.which].concat()),
        esc(&st.title)
    );
    match st.which {
        "titles" => {
            let titles = parse_titles(&st.text);
            let m = app.m.borrow();
            let pairs: Vec<(Id, String)> = st.targets.iter().copied().zip(titles.clone()).collect();
            let rows: Vec<(String, String)> = pairs
                .iter()
                .map(|(id, title)| {
                    let now = m.doc().value(*id, "title");
                    let now = if now.is_empty() { name_of(&m.files, id) } else { now };
                    (esc(now), esc(title))
                })
                .collect();
            let status = if !titles.is_empty() && titles.len() != st.targets.len() {
                w.fill(
                    "md-titles-mismatch",
                    &[("titles", &titles.len().to_string()), ("files", &st.targets.len().to_string())],
                )
            } else {
                w.s("md-titles-hint")
            };
            let area = format!(
                r#"<textarea class="md-input" id="md-titles" data-d="md-titles" rows="8" spellcheck="false" dir="auto">{}</textarea><p class="t-meta" role="status">{status}</p>"#,
                esc(&st.text)
            );
            let html = head
                + &field("md-titles", &w.s("md-titles-label"), &area)
                + &outcome(&w, &rows)
                + &apply_button(&w.s("md-set-titles"), !titles.is_empty());
            (html, Change::Fields(pairs.into_iter().map(|(id, t)| (id, s::one_field("title", &t))).collect()))
        }
        "from-names" => {
            let m = app.m.borrow();
            let found: Vec<(Id, Option<Fields>)> =
                st.targets.iter().map(|id| (*id, patterns::from_name(name_of(&m.files, id), &st.text))).collect();
            let fits: Vec<(Id, Fields)> = found.iter().filter_map(|(id, f)| Some((*id, f.clone()?))).collect();
            let rows: Vec<(String, String)> = found
                .iter()
                .map(|(id, f)| {
                    let to = match f {
                        Some(f) => f
                            .iter()
                            .map(|(k, v)| {
                                format!(r#"<span class="md-block">{}: {}</span>"#, w.label(k, st.family), esc(v))
                            })
                            .collect(),
                        None => w.s("md-pattern-no-fit"),
                    };
                    (esc(name_of(&m.files, id)), to)
                })
                .collect();
            drop(m);
            let html = head
                + &pattern_field(&w, app, st)
                + &outcome(&w, &rows)
                + &apply_button(&w.n("md-fill-in", fits.len()), !fits.is_empty());
            (html, Change::Fields(fits))
        }
        "to-names" => {
            let m = app.m.borrow();
            let none = Fields::new();
            let named: Vec<(Id, Option<String>)> = st
                .targets
                .iter()
                .map(|id| {
                    let tags = m.doc().drafts.get(id).map_or(&none, |d| &d.tags.fields);
                    (*id, patterns::to_name(name_of(&m.files, id), &st.text, tags))
                })
                .collect();
            let rows: Vec<(String, String)> = named
                .iter()
                .map(|(id, to)| {
                    let to = to.as_ref().map_or_else(|| w.s("md-names-empty"), |to| esc(to));
                    (esc(name_of(&m.files, id)), to)
                })
                .collect();
            drop(m);
            let ready: Vec<(Id, String)> = named.into_iter().filter_map(|(id, n)| Some((id, n?))).collect();
            let hint = format!(r#"<p class="t-meta" data-key="hint">{}</p>"#, w.s("md-names-hint"));
            let html = head
                + &pattern_field(&w, app, st)
                + &hint
                + &outcome(&w, &rows)
                + &apply_button(&w.n("md-rename", ready.len()), !ready.is_empty());
            (html, Change::Names(st.text.clone(), ready))
        }
        _ => {
            let fields = text_fields(app, st);
            // A field with set answers takes no free text.
            let fields: Vec<&str> = fields.into_iter().filter(|f| fields::choices(f).is_empty()).collect();
            let chosen: Vec<&str> = if st.place == "all" {
                fields.clone()
            } else {
                fields.iter().copied().filter(|f| *f == st.place).collect()
            };
            let m = app.m.borrow();
            let rows: Vec<(String, String)> = st
                .targets
                .iter()
                .flat_map(|id| chosen.iter().map(move |f| (*id, *f)))
                .filter_map(|(id, f)| {
                    let from = m.doc().value(id, f);
                    let to = changed_text(st, from);
                    (!from.is_empty() && to != from).then(|| {
                        let from = if st.place == "all" {
                            format!("{}: {}", w.label(f, st.family), esc(from))
                        } else {
                            esc(from)
                        };
                        (from, if to.is_empty() { w.s("md-empty") } else { esc(&to) })
                    })
                })
                .collect();
            let option = |v: &str, key: &str| (v.to_owned(), app.tool.say(key));
            let what = select(
                r#"id="md-what" data-d="md-what""#,
                &st.what,
                &[option("replace", "md-text-replace"), option("case", "md-text-case"), option("tidy", "md-text-tidy")],
            );
            let mut places = vec![option("all", "md-text-all")];
            places.extend(fields.iter().map(|f| option(f, label_key(f, st.family))));
            let place = select(r#"id="md-where" data-d="md-where""#, &st.place, &places);
            let mut grid =
                field("md-what", &w.s("md-text-what"), &what) + &field("md-where", &w.s("md-text-where"), &place);
            if st.what == "replace" {
                grid += &field("md-find", &w.s("md-text-find"), &text_input("md-find", &st.find, r#"dir="auto""#));
                grid += &field("md-with", &w.s("md-text-with"), &text_input("md-with", &st.with, r#"dir="auto""#));
            }
            if st.what == "case" {
                let styles = [
                    option("title", "md-case-title"),
                    option("sentence", "md-case-sentence"),
                    option("upper", "md-case-upper"),
                    option("lower", "md-case-lower"),
                ];
                let style = select(r#"id="md-case" data-d="md-case""#, &st.case, &styles);
                grid += &field("md-case", &w.s("md-case"), &style);
            }
            let mut html = head + &format!(r#"<div class="md-grid" data-key="grid">{grid}</div>"#);
            if st.what == "replace" {
                html += &format!(
                    r#"<div data-key="match">{}</div>"#,
                    switch("match", &w.s("md-match-case"), st.matching, "", "")
                );
            }
            let words = if rows.is_empty() { w.s("md-text-none") } else { w.n("md-text-apply", rows.len()) };
            html += &outcome(&w, &rows);
            html += &apply_button(&words, !rows.is_empty());
            (html, Change::Text(chosen.iter().map(|f| (*f).to_owned()).collect()))
        }
    }
}

enum Change {
    Fields(Vec<(Id, Fields)>),
    /// The pattern, and each file's new name.
    Names(String, Vec<(Id, String)>),
    /// The fields whose text changes.
    Text(Vec<String>),
}

fn apply(app: &Shared, st: &State, change: Change) {
    match change {
        Change::Fields(changes) => app.apply(None, |m| s::apply_fields(m.doc(), &m.files, &changes)),
        Change::Names(pattern, names) => {
            app.settings(|settings| {
                settings.names.insert(st.family.name().to_owned(), pattern.clone());
            });
            app.apply(None, |m| {
                names.iter().fold(m.doc().clone(), |doc, (id, name)| match m.files.get(id) {
                    Some(file) => s::set_name(&doc, file, Some(name)),
                    None => doc,
                })
            });
        }
        Change::Text(fields) => {
            let fields: Vec<&str> = fields.iter().map(String::as_str).collect();
            app.apply(None, |m| s::map_text(m.doc(), &m.files, &st.targets, &fields, |text| changed_text(st, text)));
        }
    }
}

pub fn open(app: &Shared, which: &str, group: Id) {
    let st = {
        let m = app.m.borrow();
        let Some(g) = m.doc().group(group) else { return };
        let which = match which {
            "titles" => "titles",
            "from-names" => "from-names",
            "to-names" => "to-names",
            _ => "text",
        };
        let targets = m.targets(group);
        let text = match which {
            "from-names" => {
                let supported = s::supported(&m.files, &targets);
                let names: Vec<&str> = targets.iter().map(|id| name_of(&m.files, id)).collect();
                patterns::guess(&names, |f| supported.contains(f))
            }
            "to-names" => m.settings.pattern(g.family),
            _ => String::new(),
        };
        State {
            which,
            family: g.family,
            title: group_title(&W(&app.tool), &m, g),
            targets,
            text,
            what: "replace".to_owned(),
            place: "title".to_owned(),
            find: String::new(),
            with: String::new(),
            matching: false,
            case: "title".to_owned(),
        }
    };
    let Some(sheet) = Dialog::open(Look::new(dialog::XL), r#"<div class="md-dialog"></div>"#, || {}) else { return };
    let Some(place) = find::<Element>(sheet.content(), ".md-dialog") else { return };
    let st = Rc::new(RefCell::new(st));
    let titled = Rc::new(Cell::new(false));
    let draw: Rc<dyn Fn()> = {
        let (app, st, place, sheet) = (app.clone(), st.clone(), place.clone(), sheet.clone());
        Rc::new(move || {
            let (html, _) = body(&app, &st.borrow());
            morph::morph(&place, &html);
            if !titled.replace(true) {
                // The dialog names itself from its heading, as `Dialog::fill` would have.
                if let Some(heading) = find::<Element>(&place, "[data-dialog-title]") {
                    let label = heading.text_content().unwrap_or_default();
                    let _ = sheet.content().set_attribute("aria-label", &label);
                }
            }
        })
    };
    draw();
    // A pattern as first written has its caret at the start: a field's button should add to its end.
    if let Some(input) = find::<HtmlInputElement>(&place, "[data-d='md-pattern']") {
        let end = input.value().encode_utf16().count() as u32;
        let _ = input.set_selection_range(end, end);
    }
    for event in ["input", "change"] {
        let (st, draw) = (st.clone(), draw.clone());
        sheet.on(event, move |_, event| {
            let Some(on) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
            let Some(name) = on.get_attribute("data-d") else { return };
            let value = on.dyn_ref::<HtmlSelectElement>().map_or_else(|| kit::value_of(&on), HtmlSelectElement::value);
            {
                let mut st = st.borrow_mut();
                match name.as_str() {
                    "md-titles" | "md-pattern" => st.text = value,
                    "md-what" => st.what = value,
                    "md-where" => st.place = value,
                    "md-find" => st.find = value,
                    "md-with" => st.with = value,
                    "md-case" => st.case = value,
                    _ => return,
                }
            }
            draw();
        });
    }
    let (app, held) = (app.clone(), sheet.clone());
    sheet.on("click", move |content, event| {
        let Some(act) = dom::act(&event) else { return };
        match act.as_str() {
            "match" => {
                let now = !st.borrow().matching;
                st.borrow_mut().matching = now;
                draw();
            }
            "insert" => {
                let on = event.target().and_then(|t| t.dyn_into::<Element>().ok());
                let token = on.and_then(|t| t.closest("[data-token]").ok().flatten()?.get_attribute("data-token"));
                let input = find::<HtmlInputElement>(content, "[data-d='md-pattern']");
                if let (Some(token), Some(input)) = (token, input) {
                    let value = input.value();
                    let length = value.encode_utf16().count() as u32;
                    let from = input.selection_start().ok().flatten().unwrap_or(length);
                    let to = input.selection_end().ok().flatten().unwrap_or(from);
                    // The caret counts in UTF-16.
                    let units: Vec<u16> = value.encode_utf16().collect();
                    let cut = |at: u32| (at as usize).min(units.len());
                    let next = String::from_utf16_lossy(&units[..cut(from)])
                        + &token
                        + &String::from_utf16_lossy(&units[cut(to)..]);
                    st.borrow_mut().text = next;
                    draw();
                    let at = from + token.len() as u32;
                    let _ = input.focus();
                    let _ = input.set_selection_range(at, at);
                }
            }
            "apply" => {
                let (_, change) = body(&app, &st.borrow());
                held.close();
                apply(&app, &st.borrow(), change);
            }
            _ => {}
        }
    });
}
