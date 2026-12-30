//! Writes the queue's state into the page: the rows, what may be done with all of them, the settings that apply and
//! the stage's reading.

use std::cell::RefCell;

use web_sys::{Element, HtmlInputElement, HtmlSelectElement};

use super::super::kit::Tool;
use super::editors::pressed_words;
use super::{App, Item, State, Status, Which, canvas, object_url, preview};
use crate::browser::dom::{all, find, set_attr, set_style};
use crate::calc::tool::pictures::args::redraws_picture;
use crate::calc::tool::pictures::crop;
use crate::calc::tool::pictures::formats::{self, Kind, LARGE_FILE_BYTES, Output};
use crate::calc::tool::pictures::hdr_detect::Check;
use crate::calc::tool::pictures::settings::clock;
use crate::calc::tool::pictures::sizes::{self, format_bytes};

thread_local! {
    /// The picture formats this browser's canvas cannot write, once that is known; the lists leave them out.
    static UNWRITABLE: RefCell<Option<Vec<&'static str>>> = const { RefCell::new(None) };
}

pub(super) fn look_for_writers(app: &App) {
    let app = app.clone();
    leptos::task::spawn_local(async move {
        let mut missing = Vec::new();
        for (id, mime) in [("webp", "image/webp"), ("avif", "image/avif")] {
            if !canvas::can_write(mime).await {
                missing.push(id);
            }
        }
        UNWRITABLE.set(Some(missing));
        app.paint();
    });
}

fn part(within: &Element, name: &str) -> Option<Element> {
    find(within, &["[data-p='", name, "']"].concat())
}

fn hide(element: &Element, hidden: bool) {
    set_attr(element, "hidden", hidden.then_some(""));
}

fn text(element: &Element, words: &str) {
    if element.text_content().as_deref() != Some(words) {
        element.set_text_content(Some(words));
    }
}

fn set_part(within: &Element, name: &str, words: &str) {
    if let Some(element) = part(within, name) {
        text(&element, words);
    }
}

fn act(within: &Element, name: &str) -> Option<Element> {
    find(within, &["[data-act='", name, "']"].concat())
}

fn show_act(within: &Element, name: &str, shown: bool) {
    if let Some(button) = act(within, name) {
        hide(&button, !shown);
    }
}

fn percent(fraction: f64) -> f64 {
    (fraction * 100.0).round()
}

/// A bar filled to `fraction` by its one child.
fn fill_bar(bar: &Element, fraction: f64) {
    if let Some(fill) = bar.first_element_child() {
        set_style(&fill, "transform", Some(&format!("scaleX({})", fraction.clamp(0.0, 1.0))));
    }
}

/// The compressor's two lengths: what went in and what came out, the longer one the whole width.
pub(super) fn weigh(tool: &Tool, stage: &str, before: Option<f64>, after: Option<f64>) {
    let Some(weights) = tool.get::<Element>(&["[data-stage=", stage, "] [data-p=weights]"].concat()) else { return };
    set_attr(&weights, "data-empty", before.is_none().then_some(""));
    if before.is_none() {
        // Nothing in yet: a whole file, and what would come out of it.
        for name in ["before", "after"] {
            if let Some(row) = find::<Element>(&weights, &["[data-w=", name, "]"].concat()) {
                set_style(&row, "visibility", None);
                if let Some(words) = find::<Element>(&row, "span") {
                    let size =
                        if name == "after" && stage == "compress" { tool.say("after-limit") } else { "—".to_owned() };
                    text(&words, &tool.fill(&format!("weigh-{name}"), &[("size", &size)]));
                }
                if let Some(bar) = find::<Element>(&row, "i") {
                    set_style(&bar, "transform", None);
                }
            }
        }
        return;
    }
    let whole = before.unwrap_or(0.0).max(after.unwrap_or(0.0)).max(1.0);
    for (name, size) in [("before", before), ("after", after)] {
        let Some(row) = find::<Element>(&weights, &["[data-w=", name, "]"].concat()) else { continue };
        set_style(&row, "visibility", size.is_none().then_some("hidden"));
        let size = size.unwrap_or(0.0);
        if let Some(words) = find::<Element>(&row, "span") {
            text(&words, &tool.fill(&format!("weigh-{name}"), &[("size", &format_bytes(size))]));
        }
        if let Some(bar) = find::<Element>(&row, "i") {
            set_style(&bar, "transform", Some(&format!("scaleX({})", size / whole)));
        }
    }
}

impl App {
    pub(super) fn paint(&self) {
        if UNWRITABLE.with_borrow(Option::is_none) {
            UNWRITABLE.set(Some(Vec::new()));
            look_for_writers(self);
        }
        let state = self.state.borrow();
        let open_previews = state.items.len() <= 3;
        for item in &state.items {
            self.paint_row(item, open_previews);
        }
        self.paint_actions(&state);
        self.paint_settings(&state);
        self.paint_stage(&state);
    }

    fn status_words(&self, item: &Item) -> (String, String) {
        let t = &self.tool;
        let mut over = String::new();
        let words = match item.status {
            Status::Ready => t.say("status-ready"),
            Status::Waiting => t.say("status-waiting"),
            Status::Cancelled => t.say("status-cancelled"),
            Status::Running => {
                let mut words = self.stage_words(item);
                if let Some(p) = item.progress {
                    words = format!("{words} · {}%", percent(p));
                    if p > 0.03 && p < 1.0 {
                        let elapsed = (js_sys::Date::now() - item.started) / 1000.0;
                        let left = t.fill("time-left", &[("time", &clock(elapsed * (1.0 - p) / p))]);
                        words = format!("{words} · {left}");
                    }
                }
                words
            }
            Status::Done => {
                let Some(done) = &item.result else { return (String::new(), over) };
                let size = format_bytes(done.blob.size());
                let change = percent(1.0 - done.blob.size() / item.size().max(1.0));
                if done.over
                    && let Some(max) = item.max_bytes
                {
                    over = t.fill("over-size", &[("size", &format_bytes(max))]);
                }
                if done.kept {
                    t.fill("status-kept", &[("size", &size)])
                } else if !item.sources.is_empty() || change == 0.0 {
                    t.fill("status-done-size", &[("size", &size)])
                } else {
                    let n = change.abs().to_string();
                    let change = t.fill(if change > 0.0 { "smaller" } else { "larger" }, &[("n", &n)]);
                    t.fill("status-done-change", &[("size", &size), ("change", &change)])
                }
            }
            Status::Failed => {
                let words = t.say(&["err-", &item.error].concat());
                if words.is_empty() { t.say("err-unknown") } else { words }
            }
        };
        (words, over)
    }

    fn stage_words(&self, item: &Item) -> String {
        let stage = if item.stage.is_empty() { "working" } else { item.stage };
        self.tool.fill(&["stage-", stage].concat(), &[("n", &(item.attempt + 1).to_string())])
    }

    fn name_of(&self, item: &Item) -> String {
        if item.sources.is_empty() {
            item.name.clone()
        } else {
            self.tool.fill("combined-name", &[("n", &item.sources.len().to_string())])
        }
    }

    fn paint_row(&self, item: &Item, open_previews: bool) {
        let t = &self.tool;
        let row = &item.row;
        let output = formats::target(item.target).output;
        let same = sizes::same_format_target(item.kind, &item.name);
        let single = self.single();
        let running = item.status == Status::Running;
        let done = item.status == Status::Done && item.result.is_some();

        // The picture itself for a still, else its kind's mark.
        let thumb = item.kind == Kind::Image && item.sources.is_empty();
        if let Some(img) = part(row, "thumb") {
            if thumb && img.get_attribute("src").is_none() {
                set_attr(&img, "src", Some(&object_url(&item.file)));
                hide(&img, false);
                let row = row.clone();
                crate::browser::listen(&img, "error", false, move |event| {
                    if let Some(img) = event.target().and_then(|t| wasm_bindgen::JsCast::dyn_into::<Element>(t).ok()) {
                        hide(&img, true);
                    }
                    if let Some(mark) = find::<Element>(&row, "[data-kind=image]") {
                        hide(&mark, false);
                    }
                });
            }
        }
        for mark in all::<Element>(row, "[data-kind]") {
            if !thumb {
                hide(&mark, mark.get_attribute("data-kind").as_deref() != Some(item.kind.name()));
            }
        }
        let name = self.name_of(item);
        if let Some(element) = part(row, "name") {
            text(&element, &name);
            set_attr(&element, "title", Some(&name));
        }
        let mut meta = vec![t.say(&["kind-", item.kind.name()].concat()), format_bytes(item.size())];
        if matches!(item.hdr, Some(Check::Hdr(_))) {
            meta.push(t.say("hdr"));
        }
        if item.start.is_some() || item.end.is_some() {
            let to = item.end.map_or_else(|| t.say("clip-end-word"), clock);
            meta.push(t.fill("clipped", &[("from", &clock(item.start.unwrap_or(0.0))), ("to", &to)]));
        }
        let can_crop = self.which != Which::Compress
            && !single
            && item.sources.is_empty()
            && !matches!(item.kind, Kind::Audio | Kind::Data)
            && !matches!(output, Output::Audio | Output::Data)
            && item.target != "ico";
        let cut = if single { !item.fast } else { can_crop && !item.fast };
        if cut && !crop::is_full(item.crop) {
            meta.push(t.say("cropped"));
        }
        set_part(row, "meta", &meta.join(" · "));

        let (words, over) = self.status_words(item);
        if let Some(status) = part(row, "status") {
            text(&status, &words);
            set_attr(
                &status,
                "data-state",
                Some(match item.status {
                    Status::Done => "done",
                    Status::Failed => "failed",
                    _ => "",
                }),
            );
        }
        if let Some(element) = part(row, "over") {
            text(&element, &over);
            hide(&element, over.is_empty());
        }

        if let Some(button) = act(row, "preview") {
            let open = item.preview && (open_previews || item.preview);
            hide(&button, !done || output == Output::Frames);
            set_attr(&button, "aria-expanded", Some(if open { "true" } else { "false" }));
            let label = button.get_attribute(if open { "data-on" } else { "data-off" });
            set_attr(&button, "aria-label", label.as_deref());
            set_attr(&button, "title", label.as_deref());
            pressed_words(&button, open);
        }
        if let Some(button) = act(row, "download") {
            hide(&button, !done);
            if let Some(result) = &item.result {
                set_attr(&button, "aria-label", Some(&t.fill("download-name", &[("name", &result.name)])));
            }
        }
        show_act(row, "retry", matches!(item.status, Status::Failed | Status::Cancelled));
        if let Some(button) = act(row, "remove") {
            let label = t.fill("remove", &[("name", &name)]);
            set_attr(&button, "aria-label", Some(&label));
            set_attr(&button, "title", Some(&label));
        }
        if let Some(bar) = part(row, "bar") {
            hide(&bar, !running);
            set_attr(&bar, "aria-label", Some(&self.stage_words(item)));
            set_attr(&bar, "aria-valuenow", item.progress.map(|p| percent(p).to_string()).as_deref());
            fill_bar(&bar, item.progress.map_or(0.0, |p| p.max(0.02)));
        }
        if let Some(detail) = part(row, "detail") {
            let shown = item.status == Status::Failed && !item.detail.is_empty();
            hide(&detail, !shown);
            if shown {
                set_part(&detail, "log", &item.detail);
                if let Some(copy) = find::<Element>(&detail, "[data-copy]") {
                    set_attr(&copy, "data-value", Some(&item.detail));
                }
            }
        }

        self.paint_target(item, running);
        let can_size = item.sources.is_empty()
            && !matches!(output, Output::Frames | Output::Data)
            && item.target != "frame"
            && item.target != "ico";
        if let Some(size) = part(row, "size") {
            hide(&size, !can_size || item.fast);
            if let Some(field) = find::<HtmlInputElement>(&size, "input") {
                let held = item.max_bytes.map(|b| (b / 1e6).to_string()).unwrap_or_default();
                let typed = crate::browser::toolbox::kit::to_number(&field.value());
                let means = (!field.value().trim().is_empty() && typed > 0.0).then(|| (typed * 1e6).round());
                if means != item.max_bytes {
                    field.set_value(&held);
                }
            }
        }
        let timed = matches!(item.kind, Kind::Video | Kind::Audio | Kind::Animation);
        let can_clip = !single && timed && item.sources.is_empty();
        if let Some(button) = act(row, "clip") {
            hide(&button, !can_clip);
            set_attr(&button, "disabled", running.then_some(""));
            set_attr(&button, "aria-expanded", Some(if item.clip.is_some() { "true" } else { "false" }));
            pressed_words(&button, item.clip.is_some());
        }
        if let Some(button) = act(row, "crop") {
            hide(&button, !can_crop);
            set_attr(&button, "disabled", (running || item.fast).then_some(""));
            set_attr(&button, "aria-expanded", Some(if item.cropper.is_some() { "true" } else { "false" }));
            pressed_words(&button, item.cropper.is_some());
        }

        if let Some(clip) = &item.clip {
            let allow = item.kind != Kind::Animation && Some(item.target) == same;
            clip.sync(item.start, item.end, item.fast, allow);
        }
        if let Some(cropper) = &item.cropper {
            cropper.sync(item.crop);
        }
        if let Some(host) = part(row, "editor") {
            hide(&host, running);
            if let Some(crop_place) = find::<Element>(&host, "[data-ed=crop]") {
                hide(&crop_place, !can_crop || item.fast);
            }
        }
        preview::sync(t, item);
    }

    fn paint_target(&self, item: &Item, running: bool) {
        let Some(list) = find::<HtmlSelectElement>(&item.row, "[data-k=target]") else { return };
        let missing = UNWRITABLE.with_borrow(|u| u.clone().unwrap_or_default());
        let stamp = missing.len().to_string();
        if list.get_attribute("data-built").as_deref() != Some(&stamp) {
            set_attr(&list, "data-built", Some(&stamp));
            let groups: &[(&str, &[&str])] = if item.sources.is_empty() {
                formats::target_groups(item.kind)
            } else {
                &[("animation", crate::calc::tool::pictures::args::COMBINE_TARGETS)]
            };
            let html: String = groups
                .iter()
                .map(|(key, targets)| {
                    let options: String = targets
                        .iter()
                        .filter(|id| !missing.contains(id))
                        .map(|id| format!(r#"<option value="{id}">{}</option>"#, formats::target(id).label))
                        .collect();
                    let label = crate::calc::html::esc(&self.tool.say(&["group-", key].concat()));
                    format!(r#"<optgroup label="{label}">{options}</optgroup>"#)
                })
                .collect();
            list.set_inner_html(&html);
        }
        list.set_value(item.target);
        list.set_disabled(running);
    }

    fn paint_actions(&self, state: &State) {
        let t = &self.tool;
        let items = &state.items;
        t.show("files", !items.is_empty());
        t.show("refused", !state.refused.is_empty());
        t.out("refused", &state.refused.join(", "));
        let busy = items.iter().any(|i| matches!(i.status, Status::Running | Status::Waiting));
        let startable = items.iter().any(|i| matches!(i.status, Status::Ready | Status::Failed | Status::Cancelled));
        let done = items.iter().filter(|i| i.status == Status::Done && i.result.is_some()).count();
        let root = &t.root;
        show_act(root, "stop", busy);
        show_act(root, "start", !busy && (startable || done == 0));
        t.disable("start", !startable);
        show_act(root, "again", !busy && !startable && done > 0);
        show_act(root, "zip-all", done > 1);
        t.disable("zip-all", self.zipping.get());
        show_act(root, "clear-done", done > 0);
        t.show("load", state.load.is_some());
        if let Some((loaded, total)) = state.load {
            let (loaded, total_words) = (format_bytes(loaded), format_bytes(total));
            let words = if total > 0.0 {
                t.fill("loading", &[("loaded", &loaded), ("total", &total_words)])
            } else {
                t.fill("loading-unknown", &[("loaded", &loaded)])
            };
            t.out("load", &words);
        }
        t.show("large", items.iter().any(|i| i.file.size() > LARGE_FILE_BYTES));
        t.show("blocked", state.notify_blocked);
        let pictures = items.iter().filter(|i| i.kind == Kind::Image && i.sources.is_empty()).count();
        t.show("combine", pictures > 1);
        t.out("combine-hint", &t.fill("combine-hint", &[("n", &pictures.to_string())]));
    }

    fn paint_settings(&self, state: &State) {
        let items = &state.items;
        let settings = &state.settings;
        let mut outputs: Vec<&str> = items.iter().map(|i| formats::target(i.target).output.name()).collect();
        let pictures = items.iter().filter(|i| i.kind == Kind::Image && i.sources.is_empty()).count();
        if self.which == Which::Convert && pictures > 1 {
            outputs.push("animation");
        }
        // A fast cut copies the streams, so the clipper offers no settings for it.
        if self.which == Which::Clip && items.first().is_some_and(|i| i.fast) {
            outputs.clear();
        }
        let limited = !items.is_empty() && items.iter().all(|i| i.max_bytes.is_some());
        let frame = self.which == Which::Convert && items.iter().any(|i| i.target == "frame");
        // What to offer about HDR.
        let seen: Vec<&Item> = items.iter().filter(|i| formats::target(i.target).output != Output::Audio).collect();
        let is_hdr = |i: &&&Item| matches!(i.hdr, Some(Check::Hdr(_)));
        let redrawn = |i: &Item| redraws_picture(i.target, settings, i.fast);
        let certain = seen.iter().any(|i| is_hdr(&i));
        let maybe = seen.iter().any(|i| i.hdr == Some(Check::Unknown) && redrawn(i));
        let removable = maybe || seen.iter().filter(is_hdr).any(|i| redrawn(i));
        let copied = seen.iter().filter(is_hdr).any(|i| !redrawn(i));
        if (certain || maybe) && !(self.which == Which::Clip && outputs.is_empty()) {
            outputs.push("hdr");
        }
        for group in all::<Element>(&self.tool.root, "[data-group]") {
            let name = group.get_attribute("data-group").unwrap_or_default();
            hide(&group, !outputs.contains(&name.as_str()));
        }
        for only in all::<Element>(&self.tool.root, "[data-group] [data-only]") {
            let shown = match only.get_attribute("data-only").as_deref() {
                Some("free") => !limited,
                Some("frame") => frame,
                Some("hdr-removable") => removable,
                Some("hdr-copied") => copied,
                _ => true,
            };
            hide(&only, !shown);
        }
        self.tool.out("hdr-hint", &self.tool.say(if certain { "hdr-hint" } else { "hdr-maybe" }));
        for name in ["image", "animation"] {
            let (key, value) = if name == "image" {
                ("image-quality", settings.image.quality)
            } else {
                ("webp-quality", settings.animation.quality)
            };
            let label = self.tool.fill(key, &[("q", &value.to_string())]);
            self.tool.out(&["s-", name, "-quality-label"].concat(), &label);
        }
    }

    fn paint_stage(&self, state: &State) {
        let t = &self.tool;
        let kind = match self.which {
            Which::Crop => "crop",
            Which::Clip => "clip",
            Which::Compress => "compress",
            Which::Convert => "convert",
        };
        let Some(stage) = t.get::<Element>(&["[data-stage=", kind, "]"].concat()) else { return };
        let items = &state.items;
        set_attr(&stage, "data-filled", (!items.is_empty()).then_some(""));
        show_act(&stage, "example", items.is_empty());
        if let Some(empty) = part(&stage, "empty") {
            hide(&empty, !items.is_empty());
        }
        self.paint_drop(&stage, !items.is_empty());
        // The file in hand: the one running, else the first.
        let current = items.iter().find(|i| i.status == Status::Running).or_else(|| items.first());
        let status = current.map(|i| format!("{} · {}", self.name_of(i), self.status_words(i).0)).unwrap_or_default();
        match self.which {
            Which::Crop => {
                let size = current.and_then(|i| {
                    let (w, h) = i.cropper.as_ref()?.size()?;
                    let px = crop::pixels(i.crop.unwrap_or(crop::FULL), w, h);
                    Some(format!("{} × {}", px.width, px.height))
                });
                t.out("figure", size.as_deref().unwrap_or("0 × 0"));
                t.out("sub", &status);
            }
            Which::Clip => {
                let length = current.and_then(|i| {
                    let end = i.end.or_else(|| i.clip.as_ref()?.duration())?;
                    Some(clock((end - i.start.unwrap_or(0.0)).max(0.0)))
                });
                t.out("figure", length.as_deref().unwrap_or("0:00"));
                t.out("sub", &status);
            }
            Which::Compress => {
                let figure = state.limit.map_or_else(
                    || t.say("no-limit"),
                    |bytes| {
                        if bytes < 1e6 {
                            format_bytes(bytes)
                        } else {
                            t.fill("mb", &[("mb", &((bytes / 1e5).round() / 10.0).to_string())])
                        }
                    },
                );
                t.out("figure", &figure);
                t.show("under", state.limit.is_some());
                let limit = state.limit.map_or_else(|| "—".to_owned(), |_| figure.clone());
                set_attr(&t.root, "data-say-after-limit", Some(&limit));
                let before: f64 = items.iter().map(Item::size).sum();
                let finished: Vec<f64> =
                    items.iter().filter_map(|i| i.result.as_ref().map(|d| d.blob.size())).collect();
                let after = (!finished.is_empty() && finished.len() == items.len()).then(|| finished.iter().sum());
                weigh(t, "compress", (!items.is_empty()).then_some(before), after);
            }
            Which::Convert => {
                let from = current.map(|i| {
                    let ext = formats::extension_of(&i.name).to_uppercase();
                    if ext.is_empty() { t.say(&["kind-", i.kind.name()].concat()) } else { ext }
                });
                t.out("from", from.as_deref().unwrap_or("—"));
                t.out("to", current.map_or("—", |i| formats::target(i.target).label));
                t.out("sub", &status);
            }
        }
        let running = current.is_some_and(|i| i.status == Status::Running);
        t.show("locked", self.single() && running);
        if let Some(locked) = find::<Element>(&stage, "[data-if=locked]") {
            text(&locked, &t.say("locked"));
        }
        if let Some(editor) = part(&stage, "stage-editor") {
            hide(&editor, running);
        }
        // How far the whole queue has got.
        if let Some(rail) = part(&stage, "rail") {
            let got: f64 = items
                .iter()
                .map(|i| match i.status {
                    Status::Done => 1.0,
                    Status::Running => i.progress.unwrap_or(0.0),
                    _ => 0.0,
                })
                .sum();
            fill_bar(&rail, got / items.len().max(1) as f64);
        }
    }

    /// With a file in, the way in is one line that still takes drops.
    fn paint_drop(&self, stage: &Element, filled: bool) {
        let Some(zone) = find::<Element>(stage, "[data-drop]") else { return };
        for (selector, words) in [("[data-choose]", "add-more"), (".tl-drop-idle", "drop-compact")] {
            let Some(element) = find::<Element>(&zone, selector) else { continue };
            let first = element.get_attribute("data-first").unwrap_or_else(|| {
                let first = element.text_content().unwrap_or_default();
                set_attr(&element, "data-first", Some(&first));
                first
            });
            let said = self.tool.say(words);
            text(&element, if filled && !said.is_empty() { &said } else { &first });
        }
    }
}
