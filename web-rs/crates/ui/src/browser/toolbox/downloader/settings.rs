//! The converter's settings panel, one for the page: it sits in the advanced options that are open, where it is that
//! item's own, and otherwise under the songs' videos, where it is the one kept on this device.

use wasm_bindgen::JsCast;
use web_sys::{Element, HtmlInputElement};

use super::paint::hide;
use super::{App, At, SETTINGS_KEY};
use crate::browser::dom::{all, find, set_attr};
use crate::browser::storage;
use crate::browser::toolbox::pictures;
use crate::calc::tool::downloader as rules;
use crate::calc::tool::pictures::args::redraws_picture;
use crate::calc::tool::pictures::formats;
use crate::calc::tool::pictures::hdr_detect::Check;
use crate::calc::tool::pictures::settings::{self as conv, Settings};
use crate::calc::tool::pictures::sizes;

impl App {
    fn panel(&self) -> Option<Element> {
        find(&self.tool.root, "[data-p=panel]")
    }

    /// Moves the panel into the options that have just opened, showing what they hold.
    pub(super) fn settings_in(&self, key: &str, at: At) {
        let held = self.held.borrow();
        let Some(entry) = held.entries.iter().find(|e| e.key == key) else { return };
        let Some(host) = self.block(entry, at).and_then(|set| find::<Element>(&set, "[data-p=settings]")) else {
            return;
        };
        let options = match at {
            At::Own(i) => entry.own.get(i),
            At::Shared(video) => entry.shared.get(usize::from(video)),
        };
        let own = options.and_then(|o| o.settings.clone());
        drop(held);
        let Some(panel) = self.panel() else { return };
        let _ = host.append_child(&panel);
        set_attr(&panel, "data-shown", Some("item"));
        pictures::show_settings(&self.tool, &own.unwrap_or_else(|| self.base()));
    }

    pub(super) fn settings_home(&self) {
        let Some(panel) = self.panel() else { return };
        if panel.get_attribute("data-shown").as_deref() == Some("base") {
            return;
        }
        let Some(home) = find::<Element>(&self.tool.root, "[data-p=settings-home]") else { return };
        let _ = home.append_child(&panel);
        set_attr(&panel, "data-shown", Some("base"));
        pictures::show_settings(&self.tool, &self.base());
    }

    /// Whether the panel is in an item's options, and whose.
    fn settings_at(&self) -> Option<(String, At)> {
        let held = self.held.borrow();
        let at = held.open.at?;
        self.panel().filter(|p| p.get_attribute("data-shown").as_deref() == Some("item"))?;
        Some((held.open.key.clone(), at))
    }

    /// Writes one changed setting where the panel is.
    fn keep(&self, change: impl FnOnce(&mut Settings) -> bool) {
        let at = self.settings_at();
        let mut settings = self.base();
        if let Some((key, at)) = &at {
            let held = self.held.borrow();
            let own = held.entries.iter().find(|e| &e.key == key).and_then(|e| match at {
                At::Own(i) => e.own.get(*i),
                At::Shared(video) => e.shared.get(usize::from(*video)),
            });
            if let Some(own) = own.and_then(|o| o.settings.clone()) {
                settings = own;
            }
        }
        if !change(&mut settings) {
            return;
        }
        match at {
            Some((key, at)) => self.change(&key, |e| {
                if let Some(options) = e.at(at) {
                    options.settings = Some(settings);
                }
            }),
            None => {
                storage::write(SETTINGS_KEY, &conv::write(&settings));
                self.held.borrow_mut().base = Some(settings);
                self.paint();
            }
        }
    }

    pub(super) fn set_setting(&self, name: &str) {
        self.keep(|s| pictures::apply_setting(&self.tool, name, s));
    }

    pub(super) fn set_icons(&self, on: &Element) {
        let Some(box_) = on.dyn_ref::<HtmlInputElement>() else { return };
        let Ok(size) = box_.value().parse::<u32>() else { return };
        self.keep(|s| {
            let mut next = s.image.ico_sizes.clone();
            next.retain(|n| *n != size);
            if box_.checked() {
                next.push(size);
                next.sort_unstable();
            }
            // At least one size stays.
            if next.is_empty() {
                box_.set_checked(true);
                return false;
            }
            s.image.ico_sizes = next;
            true
        });
    }

    /// Shows the groups and choices that apply to what the panel sets.
    pub(super) fn paint_settings(&self) {
        let Some(panel) = self.panel() else { return };
        let at = self.settings_at();
        let held = self.held.borrow();
        let settings;
        let (outputs, limited, frame, hdr) = if let Some((key, at)) = at {
            let Some(entry) = held.entries.iter().find(|e| e.key == key) else { return };
            let video = match at {
                At::Own(i) => entry.kind_of(i) == formats::Kind::Video,
                At::Shared(video) => video,
            };
            let options = match at {
                At::Own(i) => entry.own.get(i),
                At::Shared(video) => entry.shared.get(usize::from(video)),
            };
            let Some(options) = options else { return };
            let kind = if video { formats::Kind::Video } else { formats::Kind::Image };
            let target =
                options.target.unwrap_or_else(|| sizes::compress_target(kind, if video { "a.mp4" } else { "a.jpg" }));
            settings = options.settings.clone().unwrap_or_else(|| self.base());
            let hdr = held.open.hdr.map(|check| (check, redraws_picture(target, &settings, options.fast)));
            (vec![formats::target(target).output], rules::max_bytes(&options.max_mb).is_some(), target == "frame", hdr)
        } else {
            settings = self.base();
            let songs = held.jobs.songs();
            let outputs: Vec<_> = songs.iter().map(|s| formats::target(s.target).output).collect();
            let limited = !songs.is_empty() && songs.iter().all(|s| s.max_bytes.is_some());
            (outputs, limited, false, None)
        };
        hide(&panel, outputs.is_empty());
        let names: Vec<&str> = outputs.iter().map(|o| o.name()).collect();
        // What to offer about HDR.
        let (certain, maybe, removable, copied) = match hdr {
            Some((Check::Hdr(_), redrawn)) if outputs[0] != formats::Output::Audio => (true, false, redrawn, !redrawn),
            Some((Check::Unknown, true)) if outputs[0] != formats::Output::Audio => (false, true, true, false),
            _ => (false, false, false, false),
        };
        for group in all::<Element>(&panel, "[data-group]") {
            let name = group.get_attribute("data-group").unwrap_or_default();
            let shown = if name == "hdr" { certain || maybe } else { names.contains(&name.as_str()) };
            hide(&group, !shown);
        }
        for only in all::<Element>(&panel, "[data-group] [data-only]") {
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
        for (name, key, value) in [
            ("image", "image-quality", settings.image.quality),
            ("animation", "webp-quality", settings.animation.quality),
        ] {
            let label = self.tool.fill(key, &[("q", &value.to_string())]);
            self.tool.out(&["s-", name, "-quality-label"].concat(), &label);
        }
    }
}
