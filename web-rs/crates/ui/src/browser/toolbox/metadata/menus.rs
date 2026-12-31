//! The menus of a group, of a row and of a cover: the site's anchored menu (`browser/menu.rs`).

use std::cell::RefCell;
use std::rc::Rc;

use wasm_bindgen::JsCast;
use web_sys::{Element, HtmlElement};

use super::draw::{W, group_title};
use super::{Scope, Shared, Source, dialogs, paste_picture, put_cover, save_picture};
use crate::browser::dom::{self, set_attr};
use crate::browser::{listen, menu};
use crate::calc::html::esc;
use crate::calc::placement::{Align, Side};
use crate::calc::tool::metadata::batch::SortBy;
use crate::calc::tool::metadata::fields::{label_key, layout};
use crate::calc::tool::metadata::session::{self as s, Id};
use crate::icons::{Icon, markup};

enum Row {
    Item { act: String, icon: Icon, words: String, off: bool, danger: bool },
    Label(String),
    Separator,
}

fn item(act: impl Into<String>, icon: Icon, words: String) -> Row {
    Row::Item { act: act.into(), icon, words, off: false, danger: false }
}

type Open = (menu::Open, HtmlElement, Element);
thread_local!(static OPEN: RefCell<Option<Open>> = const { RefCell::new(None) });

pub fn close() {
    if let Some((held, panel, trigger)) = OPEN.with(|open| open.borrow_mut().take()) {
        // Gone from the page before `held` hands focus back.
        panel.remove();
        drop(held);
        set_attr(&trigger, "aria-expanded", Some("false"));
    }
}

fn open(anchor: &Element, label: &str, align: Align, rows: Vec<Row>, run: impl Fn(&str) + 'static) {
    let again = OPEN.with(|open| open.borrow().as_ref().is_some_and(|(_, _, held)| held == anchor));
    close();
    if again {
        return;
    }
    let rows: String = rows
        .into_iter()
        .map(|row| match row {
            Row::Separator => r#"<hr class="md-menu-rule">"#.to_owned(),
            Row::Label(words) => format!(r#"<p class="md-menu-label t-label">{}</p>"#, esc(&words)),
            Row::Item { act, icon, words, off, danger } => {
                let ink = if danger { "text-site-danger" } else { "text-site-text" };
                let off = if off { "disabled" } else { "" };
                format!(
                    r#"<button data-menu-item="" data-slot="menu-item" role="menuitem" type="button" data-pick="{}" class="flex w-full min-h-11 items-center gap-2.5 px-4 py-2 text-start text-sm cursor-pointer hover:bg-site-bg-subtle focus-visible:bg-site-bg-subtle disabled:opacity-50 {ink}" {off}>{}<span class="min-w-0 flex-1 break-words">{}</span></button>"#,
                    esc(&act),
                    markup(icon, "h-4 w-4 shrink-0"),
                    esc(&words)
                )
            }
        })
        .collect();
    let html = format!(
        r#"<div role="menu" aria-label="{}" tabindex="-1" data-slot="anchored-menu" data-side="bottom" data-motion="pop" data-state="open" class="anchored-menu surface-overlay py-1.5 w-64 overflow-y-auto" style="top:0;left:0;visibility:hidden">{rows}</div>"#,
        esc(label)
    );
    let Some(panel) = dom::append(&html).and_then(|p| p.dyn_into::<HtmlElement>().ok()) else { return };
    let options = menu::Options { side: Side::Bottom, align, over: None, focus: true };
    let held = menu::open(panel.clone(), anchor.clone(), options, Rc::new(close));
    set_attr(anchor, "aria-expanded", Some("true"));
    listen(&panel, "click", false, move |event| {
        let pick = event.target().and_then(|t| t.dyn_into::<Element>().ok());
        let pick = pick.and_then(|t| t.closest("[data-pick]").ok().flatten()?.get_attribute("data-pick"));
        if let Some(pick) = pick {
            event.stop_propagation();
            close();
            run(&pick);
        }
    });
    OPEN.with(|open| *open.borrow_mut() = Some((held, panel, anchor.clone())));
}

/// What can be done to a whole list, or to what is ticked in it.
pub fn tools(app: &Shared, anchor: &Element, group: Id) {
    let (rows, label) = {
        let m = app.m.borrow();
        let w = W(&app.tool);
        let Some(g) = m.doc().group(group) else { return };
        let say = |key: &str| app.tool.say(key);
        let l = layout(g.family);
        let targets = m.targets(group);
        let selected = m.selected(group);
        let mut rows = Vec::new();
        if g.files.len() > 1 {
            rows.push(Row::Label(say("md-sort")));
            if let Some(order) = l.order {
                rows.push(item("sort-number", Icon::ListOrdered, say(label_key(order, g.family))));
            }
            rows.push(item("sort-name", Icon::ArrowDownUp, say("md-file-name")));
            rows.push(item("sort-title", Icon::ArrowDownAz, say("md-f-title")));
            rows.push(Row::Separator);
            rows.push(item("titles", Icon::ListMusic, say("md-tool-titles")));
        }
        rows.push(item("from-names", Icon::FileInput, say("md-tool-from-names")));
        rows.push(item("to-names", Icon::FileOutput, say("md-tool-to-names")));
        rows.push(item("text", Icon::Wrench, say("md-tool-text")));
        rows.push(Row::Separator);
        if s::supported(&m.files, &targets).contains("gps") {
            rows.push(item("no-place", Icon::MapPinOff, say("md-tool-no-place")));
        }
        if targets.iter().any(|id| m.files.get(id).is_some_and(|f| f.format.strip)) {
            rows.push(item("strip", Icon::ShieldOff, say("md-tool-strip")));
        }
        rows.push(item("reset", Icon::RotateCcw, say("md-tool-reset")));
        rows.push(Row::Separator);
        if !selected.is_empty() && selected.len() < g.files.len() {
            rows.push(item("split", Icon::Scissors, say("md-split")));
        }
        for other in m.doc().groups.iter().filter(|o| o.id != group && o.family == g.family).take(5) {
            let name = group_title(&w, &m, other);
            rows.push(item(
                format!("merge-{}", other.id),
                Icon::Combine,
                app.tool.fill("md-merge", &[("name", &name)]),
            ));
        }
        rows.push(item("take-off", Icon::ListMinus, say("md-take-off")));
        (rows, say("md-tools"))
    };
    let app = app.clone();
    open(anchor, &label, Align::End, rows, move |pick| {
        let targets = app.m.borrow().targets(group);
        let sort = |by| {
            let collate = super::collator();
            app.apply(None, |m| match m.doc().group(group) {
                Some(g) => {
                    let order = s::sorted(m.doc(), &m.files, &g.files, g.family, by, &collate);
                    s::set_order(m.doc(), &m.files, group, order)
                }
                None => m.doc().clone(),
            });
        };
        match pick {
            "sort-number" => sort(SortBy::Number),
            "sort-name" => sort(SortBy::Name),
            "sort-title" => sort(SortBy::Title),
            "titles" | "from-names" | "to-names" | "text" => dialogs::open(&app, pick, group),
            "no-place" => app.apply(None, |m| {
                let mut fields = s::one_field("gps", "");
                fields.insert("altitude".to_owned(), String::new());
                s::set_fields(m.doc(), &m.files, &targets, &fields)
            }),
            "strip" => app.apply(None, |m| s::strip_files(m.doc(), &m.files, &targets)),
            "reset" => app.apply(None, |m| s::reset_files(m.doc(), &m.files, &targets)),
            "split" => {
                let new = {
                    let mut m = app.m.borrow_mut();
                    m.split += 1;
                    m.split
                };
                let ids = targets.iter().copied().collect();
                app.apply(None, |m| s::split_off(m.doc(), &m.files, group, &ids, new));
                app.change(|m| {
                    for id in &targets {
                        m.picked.remove(id);
                    }
                });
            }
            "take-off" => {
                let ids = targets.iter().copied().collect();
                app.apply(None, |m| s::remove_files(m.doc(), &m.files, &ids));
            }
            other => {
                if let Some(to) = other.strip_prefix("merge-").and_then(|id| id.parse().ok()) {
                    app.apply(None, |m| s::merge_into(m.doc(), &m.files, group, to));
                }
            }
        }
    });
}

/// One row's: its place, its disc, and taking it off.
pub fn row(app: &Shared, anchor: &Element, id: Id) {
    let (rows, group, at, label) = {
        let m = app.m.borrow();
        let say = |key: &str| app.tool.say(key);
        let Some((group, at)) = super::group_of(&m, id) else { return };
        let (Some(g), Some(file)) = (m.doc().group(group), m.files.get(&id)) else { return };
        let l = layout(file.family);
        let parts = s::parts_of(m.doc(), g);
        let discs = parts.iter().any(|p| *p != parts[0]);
        let starts = discs && at > 0 && parts[at] != parts[at - 1];
        let mut rows = Vec::new();
        if l.order.is_some() {
            let step = |act: &str, icon, key: &str, off| Row::Item {
                act: act.to_owned(),
                icon,
                words: say(key),
                off,
                danger: false,
            };
            rows.push(step("up", Icon::ArrowUp, "md-move-up", at == 0));
            rows.push(step("down", Icon::ArrowDown, "md-move-down", at + 1 == g.files.len()));
        }
        if l.part.is_some() && at > 0 && !starts {
            rows.push(item("disc-start", Icon::Disc3, say("md-disc-start")));
        }
        if starts {
            rows.push(item("disc-join", Icon::Undo2, say("md-disc-join")));
        }
        if l.order.is_some() {
            rows.push(Row::Separator);
        }
        let changed = m.doc().drafts.get(&id).is_some_and(|d| s::is_changed(file, d));
        rows.push(Row::Item {
            act: "reset".to_owned(),
            icon: Icon::RotateCcw,
            words: say("md-reset"),
            off: !changed,
            danger: false,
        });
        rows.push(item("take-off", Icon::ListMinus, say("md-take-off")));
        let title = m.doc().value(id, "title");
        let name = if title.is_empty() { &file.name } else { title };
        (rows, group, at, app.tool.fill("md-row-menu", &[("name", name)]))
    };
    let app = app.clone();
    open(anchor, &label, Align::End, rows, move |pick| {
        let disc = |join: bool| {
            app.apply(None, |m| match m.doc().group(group) {
                Some(g) if join => s::join_disc(m.doc(), &m.files, g, at),
                Some(g) => s::start_disc(m.doc(), &m.files, g, at),
                None => m.doc().clone(),
            });
        };
        match pick {
            "up" => super::move_to(&app, group, id, at.saturating_sub(1), None),
            "down" => super::move_to(&app, group, id, at + 1, None),
            "disc-start" => disc(false),
            "disc-join" => disc(true),
            "reset" => app.apply(None, |m| s::reset_files(m.doc(), &m.files, &[id])),
            "take-off" => app.apply(None, |m| s::remove_files(m.doc(), &m.files, &[id].into())),
            _ => {}
        }
    });
}

pub fn cover(app: &Shared, anchor: &Element) {
    let Some(scope) = Scope::of(anchor) else { return };
    let (rows, first) = {
        let m = app.m.borrow();
        let say = |key: &str| app.tool.say(key);
        let targets = scope.targets(&m);
        let (covers, _) = match scope {
            Scope::Group(_) => s::shared_covers(m.doc(), &targets),
            Scope::File(id) => s::shared_covers(m.doc(), &[id]),
        };
        let Some(first) = covers.first().cloned() else { return };
        let mut rows = Vec::new();
        if leptos::prelude::window().match_media("(pointer: coarse)").ok().flatten().is_some_and(|m| m.matches()) {
            rows.push(item("paste", Icon::ClipboardPaste, say("md-picture-paste")));
        }
        if covers.len() > 1 {
            rows.push(item("use", Icon::ImagePlus, say("md-cover-use-this")));
        }
        if covers.len() == 1 && first.width > 0 && first.width != first.height {
            rows.push(item("square", Icon::Crop, say("md-cover-square")));
        }
        rows.push(item("save", Icon::Download, say("md-cover-save")));
        rows.push(Row::Item {
            act: "remove".to_owned(),
            icon: Icon::Trash2,
            words: say("md-cover-remove"),
            off: false,
            danger: true,
        });
        (rows, first)
    };
    let (app, anchored) = (app.clone(), anchor.clone());
    open(anchor, &app.tool.say("md-cover-menu"), Align::Start, rows, move |pick| match pick {
        "paste" => paste_picture(&app, anchored.clone()),
        "use" => put_cover(&app, scope, Source::Held(first.data), false),
        "square" => put_cover(&app, scope, Source::Held(first.data), true),
        "save" => save_picture(&app, first.data, &first.mime, "cover"),
        "remove" => app.apply(None, |m| s::set_cover(m.doc(), &m.files, &scope.targets(m), None)),
        _ => {}
    });
}
