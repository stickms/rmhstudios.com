//! The compressor's "Archive" mode: any files into one ZIP, or each packed with GZIP, zlib or raw Deflate. Also the
//! queue's "Download all as ZIP".

use std::cell::{Cell, RefCell};

use leptos::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{Blob, Element, File};

use super::super::kit;
use super::paint::weigh;
use super::{App, Done, Which, copy_of, extras, object_url};
use crate::browser::dom::{find, set_attr};
use crate::calc::tool::pictures::archive::{self, Input, Stamp};
use crate::calc::tool::pictures::sizes::format_bytes;

struct Packed {
    name: String,
    url: String,
    size: f64,
    /// The bytes that went in.
    before: f64,
}

thread_local! {
    static FILES: RefCell<Vec<File>> = const { RefCell::new(Vec::new()) };
    static PACKED: RefCell<Vec<Packed>> = const { RefCell::new(Vec::new()) };
    static WORKING: Cell<bool> = const { Cell::new(false) };
}

fn now_stamp(ms: f64) -> Stamp {
    let date = js_sys::Date::new(&ms.into());
    Stamp {
        year: date.get_full_year() as u16,
        month: date.get_month() as u8 + 1,
        day: date.get_date() as u8,
        hour: date.get_hours() as u8,
        minute: date.get_minutes() as u8,
        second: date.get_seconds() as u8,
    }
}

/// A file made here, as it goes into a ZIP.
pub(super) fn entry(name: &str, data: Vec<u8>) -> Input {
    let mtime = js_sys::Date::now();
    Input { name: name.to_owned(), data, mtime, local: now_stamp(mtime) }
}

pub(super) async fn download_all(done: Vec<Done>) {
    let mut files = Vec::new();
    for result in &done {
        let Some(data) = kit::bytes(&result.blob).await else { return };
        files.push(entry(&result.name, data));
    }
    // Media is compressed already, so the ZIP only stores it.
    if let Some(blob) = archive::zip(&files, 0).and_then(|zip| kit::blob(&zip, "application/zip")) {
        kit::save(&blob, "converted.zip");
    }
}

pub(super) fn attach(app: &App) {
    let held = app.clone();
    app.tool.files("pack", move |_, files| held.route(files));
    draw(app);
}

pub(super) fn add(app: &App, files: Vec<File>) {
    clear_packed();
    FILES.with_borrow_mut(|held| held.extend(files));
    draw(app);
}

fn clear_packed() {
    PACKED.with_borrow_mut(|packed| {
        for p in packed.drain(..) {
            let _ = web_sys::Url::revoke_object_url(&p.url);
        }
    });
}

fn item(app: &App, tpl: &str, name: &str, value: &str, label: &str) -> Option<Element> {
    let row = copy_of(&app.tool, tpl)?;
    if let Some(held) = find::<Element>(&row, ".tlp-name") {
        held.set_text_content(Some(name));
    }
    if let Some(held) = find::<Element>(&row, "[data-p=value]") {
        held.set_text_content(Some(value));
    }
    if let Some(button) = find::<Element>(&row, "button") {
        set_attr(&button, "aria-label", Some(label));
        set_attr(&button, "title", Some(label));
    }
    Some(row)
}

fn fill_list(app: &App, list: &str, rows: impl Iterator<Item = Option<Element>>) {
    let Some(list) = app.tool.get::<Element>(&["[data-p=", list, "]"].concat()) else { return };
    list.set_inner_html("");
    for row in rows.flatten() {
        let _ = list.append_child(&row);
    }
}

fn draw(app: &App) {
    if app.which != Which::Compress {
        return;
    }
    let tool = &app.tool;
    let zip = tool.text("format") == "zip";
    if let Some(only) = tool.get::<Element>("[data-panel='mode:archive'] [data-only=zip]") {
        set_attr(&only, "hidden", (!zip).then_some(""));
    }
    tool.out("level-label", &tool.fill("level", &[("level", &tool.text("level"))]));
    let (count, total) = FILES.with_borrow(|files| {
        fill_list(
            app,
            "pack-list",
            files.iter().enumerate().map(|(at, file)| {
                let label = tool.fill("remove", &[("name", &file.name())]);
                let row = item(app, "unpack", &file.name(), &format_bytes(file.size()), &label)?;
                set_attr(&row, "data-at", Some(&at.to_string()));
                Some(row)
            }),
        );
        (files.len(), files.iter().map(|f| f.size()).sum::<f64>())
    });
    tool.show("packing", count > 0);
    let working = WORKING.get();
    tool.disable("pack", count == 0 || working);
    if let Some(button) = tool.get::<Element>("[data-act=pack]") {
        set_attr(&button, "aria-busy", working.then_some("true"));
    }
    let after = PACKED.with_borrow(|packed| {
        fill_list(
            app,
            "packed-list",
            packed.iter().enumerate().map(|(at, p)| {
                let (before, size) = (format_bytes(p.before), format_bytes(p.size));
                let value = if p.size < p.before {
                    let percent = ((1.0 - p.size / p.before.max(1.0)) * 100.0).round().to_string();
                    tool.fill("saved", &[("before", &before), ("after", &size), ("percent", &percent)])
                } else {
                    tool.fill("grew", &[("before", &before), ("after", &size)])
                };
                let label = tool.fill("download-file", &[("name", &p.name)]);
                let row = item(app, "save-packed", &p.name, &value, &label)?;
                set_attr(&row, "data-at", Some(&at.to_string()));
                Some(row)
            }),
        );
        (!packed.is_empty()).then(|| packed.iter().map(|p| p.size).sum::<f64>())
    });
    tool.show("packed", after.is_some());
    tool.out("packed-figure", &format_bytes(after.unwrap_or(total)));
    let sub = match after {
        Some(after) if after < total => {
            let percent = ((1.0 - after / total.max(1.0)) * 100.0).round().to_string();
            tool.fill(
                "saved",
                &[("before", &format_bytes(total)), ("after", &format_bytes(after)), ("percent", &percent)],
            )
        }
        Some(after) => tool.fill("grew", &[("before", &format_bytes(total)), ("after", &format_bytes(after))]),
        None => String::new(),
    };
    tool.out("packed-sub", &sub);
    weigh(tool, "archive", (count > 0).then_some(total), after);
}

pub(super) fn changed(app: &App, name: &str) {
    // A new format or level makes the archive out of date; a name is read when it is made.
    if name != "archive-name" {
        clear_packed();
    }
    draw(app);
}

pub(super) fn pressed(app: &App, act: &str, on: &Element) {
    let at: usize = on
        .closest("[data-at]")
        .ok()
        .flatten()
        .and_then(|row| row.get_attribute("data-at"))
        .and_then(|at| at.parse().ok())
        .unwrap_or(usize::MAX);
    match act {
        "save-packed" => PACKED.with_borrow(|packed| {
            if let Some(p) = packed.get(at) {
                extras::save(&p.url, &p.name);
            }
        }),
        "unpack-all" => {
            clear_packed();
            FILES.with_borrow_mut(Vec::clear);
            draw(app);
        }
        _ => {
            clear_packed();
            FILES.with_borrow_mut(|files| {
                if at < files.len() {
                    files.remove(at);
                }
            });
            draw(app);
        }
    }
}

async fn packed(files: &[File], format: &str, level: u8, name: &str) -> Option<Vec<Packed>> {
    let mut inputs = Vec::new();
    for file in files {
        let data = kit::bytes(file.unchecked_ref::<Blob>()).await?;
        let mtime = file.last_modified();
        inputs.push(Input { name: file.name(), data, mtime, local: now_stamp(mtime) });
    }
    let cleaned: String = name.trim().chars().map(|c| if "\\/:*?\"<>|".contains(c) { '_' } else { c }).collect();
    let zip_name = format!("{}.zip", if cleaned.is_empty() { "archive" } else { &cleaned });
    let total: f64 = files.iter().map(|f| f.size()).sum();
    let mime = if format == "zip" { "application/zip" } else { "application/octet-stream" };
    archive::build(&inputs, format, level, &zip_name)?
        .into_iter()
        .enumerate()
        .map(|(i, (name, data))| {
            let blob = kit::blob(&data, mime)?;
            let before = if format == "zip" { total } else { files.get(i)?.size() };
            Some(Packed { name, url: object_url(&blob), size: blob.size(), before })
        })
        .collect()
}

pub(super) fn pack(app: &App) {
    let files = FILES.with_borrow(Clone::clone);
    if files.is_empty() || WORKING.replace(true) {
        return;
    }
    clear_packed();
    app.tool.show("pack-failed", false);
    draw(app);
    let app = app.clone();
    leptos::task::spawn_local(async move {
        // Let the "working" state paint before the archive takes the main thread.
        let wait = js_sys::Promise::new(&mut |done, _| {
            let _ = window().set_timeout_with_callback_and_timeout_and_arguments_0(&done, 30);
        });
        let _ = wasm_bindgen_futures::JsFuture::from(wait).await;
        let format = app.tool.text("format");
        let level = app.tool.num("level") as u8;
        match packed(&files, &format, level, &app.tool.text("archive-name")).await {
            Some(made) => PACKED.set(made),
            None => app.tool.show("pack-failed", true),
        }
        WORKING.set(false);
        draw(&app);
    });
}
