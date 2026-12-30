//! Writes what is held into the page: each post's strip of frames, its options, and the buttons under it all.

use web_sys::{Element, HtmlImageElement, HtmlInputElement, HtmlSelectElement};

use super::{App, At, Entry, State, Work, copy_of, part};
use crate::browser::dom::{all, find, set_attr, set_style};
use crate::browser::toolbox::pictures::canvas;
use crate::calc::tool::downloader::{self as rules, Media, Platform};
use crate::calc::tool::pictures::formats::{self, Kind};
use crate::calc::tool::pictures::settings::clock;
use crate::calc::tool::pictures::sizes::{self, format_bytes};
use crate::ui::button::{DEFAULT_SM, PRIMARY};

pub(super) fn text(element: &Element, words: &str) {
    if element.text_content().as_deref() != Some(words) {
        element.set_text_content(Some(words));
    }
}

pub(super) fn hide(element: &Element, hidden: bool) {
    set_attr(element, "hidden", hidden.then_some(""));
}

pub(super) fn say_in(within: &Element, name: &str, words: &str) {
    if let Some(element) = part(within, name) {
        text(&element, words);
        hide(&element, words.is_empty());
    }
}

pub(super) fn act(within: &Element, name: &str) -> Option<Element> {
    find(within, &["[data-act='", name, "']"].concat())
}

fn label(button: &Element, words: &str) {
    if let Some(span) = find::<Element>(button, "span") {
        text(&span, words);
    }
}

pub(super) fn disable(element: &Element, disabled: bool) {
    set_attr(element, "disabled", disabled.then_some(""));
}

fn key_of(element: &Element, key: &str) -> Option<HtmlSelectElement> {
    find(element, &["[data-k='", key, "']"].concat())
}

thread_local! {
    /// The picture formats this browser's canvas cannot write, once that is known; the lists leave them out.
    static UNWRITABLE: std::cell::RefCell<Option<Vec<&'static str>>> = const { std::cell::RefCell::new(None) };
}

impl App {
    /// Asks the canvas once; a list built before the answer is built again.
    pub(super) fn look_for_writers(&self) {
        let app = self.clone();
        leptos::task::spawn_local(async move {
            let mut missing = Vec::new();
            for (id, mime) in [("webp", "image/webp"), ("avif", "image/avif")] {
                if !canvas::can_write(mime).await {
                    missing.push(id);
                }
            }
            if !missing.is_empty() {
                UNWRITABLE.set(Some(missing));
                app.close_open();
                let held = app.held.borrow();
                held.entries.iter().for_each(|e| app.blocks(&e.row).iter().for_each(Element::remove));
                drop(held);
                app.paint();
            }
        });
    }
}

/// A tile's shape: its own, or its preview's when the platform does not say, up to twice as wide as high.
fn shape(tile: &Element, ratio: f64) {
    set_style(tile, "--shape", Some(&format!("{:.4}", ratio.min(2.0))));
    set_attr(tile, "data-wide", (ratio > 2.0).then_some(""));
}

impl App {
    /// Draws the frames of a post that has arrived.
    pub(super) fn build(&self, key: &str) {
        let held = self.held.borrow();
        let Some(entry) = held.entries.iter().find(|e| e.key == key) else { return };
        let Some(post) = &entry.post else { return };
        let row = &entry.row;
        if let Some(open) = find::<Element>(row, "[data-p=open]") {
            set_attr(&open, "href", Some(&post.url));
        }
        say_in(row, "text", &post.text);
        if let Some(sound) = part(row, "sound") {
            let words = post
                .sound
                .as_ref()
                .filter(|s| !s.title.is_empty())
                .map(|s| if s.artist.is_empty() { s.title.clone() } else { format!("{} · {}", s.title, s.artist) });
            hide(&sound, words.is_none());
            if let Some(span) = find::<Element>(&sound, "span") {
                text(&span, &words.unwrap_or_default());
            }
        }
        let Some(tiles) = part(row, "tiles") else { return };
        for (index, item) in post.items.iter().enumerate() {
            let Some(tile) = copy_of(&self.tool, "tile") else { return };
            let _ = tiles.append_child(&tile);
            set_attr(&tile, "data-i", Some(&index.to_string()));
            let number = (index + 1).to_string();
            let what = match item.kind {
                Media::Photo => "item-picture",
                Media::Gif => "item-gif",
                Media::Video => "item-video",
            };
            let name = self.tool.fill(what, &[("n", &number)]);
            set_attr(&tile, "data-name", Some(&name));
            let available = !item.sources.is_empty();
            let several = post.items.len() > 1;
            let source = item.sources.first();
            let ratio = source.and_then(|s| Some(s.width? / s.height?));
            shape(&tile, ratio.unwrap_or(1.0));
            if let Some(img) = find::<HtmlImageElement>(&tile, "img")
                && let Some(thumb) = &item.thumb
            {
                img.set_alt(&item.alt);
                if ratio.is_none() {
                    let (held, tile) = (img.clone(), tile.clone());
                    crate::browser::listen(&img, "load", false, move |_| {
                        if held.natural_height() > 0 {
                            shape(&tile, f64::from(held.natural_width()) / f64::from(held.natural_height()));
                        }
                    });
                }
                img.set_src(thumb);
                hide(&img, false);
                if let Some(blank) = part(&tile, "blank") {
                    hide(&blank, true);
                }
            }
            if let Some(check) = part(&tile, "check") {
                hide(&check, available && !several);
                if let Some(box_) = find::<Element>(&check, "input") {
                    hide(&box_, !available);
                    set_attr(&box_, "aria-label", Some(&name));
                }
                if let Some(lock) = part(&check, "lock") {
                    hide(&lock, available);
                }
            }
            if let Some(badge) = part(&tile, "badge") {
                hide(&badge, item.kind == Media::Photo);
                if let Some(span) = find::<Element>(&badge, "span") {
                    let words = if item.kind == Media::Gif {
                        "GIF".to_owned()
                    } else {
                        item.duration.map(clock).unwrap_or_default()
                    };
                    text(&span, &words);
                }
            }
            let sources: Vec<String> = item
                .sources
                .iter()
                .map(|s| {
                    let mut words = vec![match (s.width, s.height) {
                        (Some(w), Some(h)) => format!("{w} × {h}"),
                        _ => self.tool.say("size-original"),
                    }];
                    if let Some(bytes) = s.bytes {
                        words.push(format_bytes(bytes));
                    } else if let Some(rate) = s.bitrate {
                        words.push(format!("{:.1} Mbps", rate / 1e6));
                    }
                    if s.hevc {
                        words.push("H.265".to_owned());
                    }
                    words.join(" · ")
                })
                .collect();
            if let Some(list) = key_of(&tile, "quality")
                && sources.len() > 1
            {
                let options: String = sources
                    .iter()
                    .enumerate()
                    .map(|(i, s)| format!(r#"<option value="{i}">{}</option>"#, crate::calc::html::esc(s)))
                    .collect();
                list.set_inner_html(&options);
                set_attr(&list, "aria-label", Some(&self.tool.fill("item-size", &[("name", &name)])));
                hide(&list, false);
            }
            say_in(&tile, "only-size", if sources.len() == 1 { &sources[0] } else { "" });
            if let Some(button) = act(&tile, "save-one") {
                hide(&button, !(available && several));
                let words = self.tool.fill("item-save", &[("name", &name)]);
                set_attr(&button, "aria-label", Some(&words));
                set_attr(&button, "title", Some(&words));
            }
            if let Some(sizes) = part(&tile, "sizes") {
                hide(&sizes, !available);
            }
            let kept = if available {
                String::new()
            } else {
                self.tool.fill("item-kept", &[("platform", entry.link.platform.name())])
            };
            say_in(&tile, "kept", &kept);
        }
    }

    /// Takes a post's frames away.
    pub(super) fn unbuild(&self, key: &str) {
        self.close_open_of(key);
        let held = self.held.borrow();
        let Some(entry) = held.entries.iter().find(|e| e.key == key) else { return };
        for name in ["tiles", "options", "only-job"] {
            if let Some(element) = part(&entry.row, name) {
                element.set_inner_html("");
            }
        }
    }

    /// The options blocks a post should have, built where one is missing or no longer wanted.
    fn sync_blocks(&self, entry: &Entry) {
        let Some(post) = &entry.post else { return };
        let row = &entry.row;
        let usable =
            |video: bool| post.items.iter().any(|i| !i.sources.is_empty() && (i.kind.kind() == Kind::Video) == video);
        let mut wanted: Vec<(Option<Element>, At)> = Vec::new();
        let tiles = all::<Element>(row, ".dl-tile");
        let options = part(row, "options");
        if post.items.len() == 1 {
            if !post.items[0].sources.is_empty() {
                wanted.push((options, At::Own(0)));
            }
        } else if entry.each {
            for (index, tile) in tiles.iter().enumerate() {
                if post.items.get(index).is_some_and(|i| !i.sources.is_empty()) {
                    wanted.push((part(tile, "options"), At::Own(index)));
                }
            }
        } else {
            for video in [false, true] {
                if usable(video) {
                    wanted.push((options.clone(), At::Shared(video)));
                }
            }
        }
        let have: Vec<Element> = self.blocks(row);
        let names: Vec<String> = have.iter().filter_map(|b| b.get_attribute("data-og")).collect();
        let want: Vec<String> = wanted.iter().map(|w| w.1.name()).collect();
        if {
            let (mut a, mut b) = (names.clone(), want.clone());
            a.sort();
            b.sort();
            a == b
        } {
            return;
        }
        have.iter().for_each(Element::remove);
        let both = usable(false) && usable(true);
        for (host, at) in wanted {
            let (Some(host), Some(set)) = (host, copy_of(&self.tool, "options")) else { continue };
            set_attr(&set, "data-og", Some(&at.name()));
            let kind = match at {
                At::Own(i) => entry.kind_of(i),
                At::Shared(video) => {
                    if video {
                        Kind::Video
                    } else {
                        Kind::Image
                    }
                }
            };
            if let At::Shared(video) = at
                && both
            {
                let words = self.tool.say(if video { "group-videos" } else { "group-pictures" });
                say_in(&set, "label", &words);
                set_attr(&set, "aria-label", Some(&words));
            }
            if let Some(list) = key_of(&set, "format") {
                // The platforms' videos are all MP4; a picture's format is known once it is fetched.
                let own = (kind == Kind::Video).then_some("mp4");
                let original = match own {
                    Some(id) => self.tool.fill("format-own-named", &[("format", formats::target(id).label)]),
                    None => self.tool.say("format-own"),
                };
                let missing = UNWRITABLE.with_borrow(|u| u.clone().unwrap_or_default());
                let groups: String = formats::target_groups(kind)
                    .iter()
                    .map(|(group, targets)| {
                        let options: String = targets
                            .iter()
                            .filter(|id| Some(**id) != own && !missing.contains(id))
                            .map(|id| format!(r#"<option value="{id}">{}</option>"#, formats::target(id).label))
                            .collect();
                        let words = crate::calc::html::esc(&self.tool.say(&["group-", group].concat()));
                        format!(r#"<optgroup label="{words}">{options}</optgroup>"#)
                    })
                    .collect();
                list.set_inner_html(&format!(
                    r#"<option value="own">{}</option>{groups}"#,
                    crate::calc::html::esc(&original)
                ));
            }
            let _ = host.append_child(&set);
        }
    }

    pub(super) fn paint(&self) {
        // A block about to be rebuilt takes what is open in it along: close that first.
        let stale = {
            let held = self.held.borrow();
            held.open.at.is_some_and(|at| {
                held.entries.iter().find(|e| e.key == held.open.key).is_none_or(|e| match at {
                    At::Own(_) => !e.alone(),
                    At::Shared(_) => e.alone(),
                })
            })
        };
        if stale {
            self.close_open();
        }
        {
            let held = self.held.borrow();
            let work = held.work.clone();
            let ready = held.entries.iter().filter(|e| e.post.is_some()).count();
            for entry in &held.entries {
                self.sync_blocks(entry);
                self.paint_entry(entry, work.as_ref(), ready == 1);
            }
        }
        self.paint_open();
        self.paint_jobs();
        self.paint_music();
        self.paint_songs();
        self.paint_bottom();
        self.paint_settings();
    }

    fn paint_work(&self, within: &Element, work: Option<&Work>) {
        let Some(holder) = part(within, "work") else { return };
        hide(&holder, work.is_none());
        let Some(work) = work else { return };
        let (n, total) = ((work.done + 1).to_string(), work.total.to_string());
        let at = [("n", n.as_str()), ("total", total.as_str())];
        let mut words = self.tool.fill(if work.fraction.is_none() { "converting" } else { "fetching" }, &at);
        if let Some(fraction) = work.fraction.filter(|f| *f > 0.0) {
            words = format!("{words} · {}%", (fraction * 100.0).round());
        }
        if let Some(status) = find::<Element>(&holder, "[role=status]") {
            text(&status, &words);
        }
    }

    fn paint_entry(&self, entry: &Entry, work: Option<&Work>, lead: bool) {
        let t = &self.tool;
        let row = &entry.row;
        let platform = entry.link.platform.name();
        let author = match &entry.post {
            Some(post) if !post.author.is_empty() => format!("@{}", post.author),
            _ => entry.link.url.trim_start_matches("https://").trim_start_matches("www.").to_owned(),
        };
        if let Some(element) = part(row, "author") {
            text(&element, &author);
        }
        let status = match entry.state {
            State::Loading => t.fill("looking", &[("platform", platform)]),
            State::Failed => match entry.reason.as_str() {
                "refused" if entry.link.platform == Platform::Instagram => t.say("err-instagram"),
                reason => {
                    let words = t.say(&["err-", reason].concat());
                    let words = if words.is_empty() { t.say("err-refused") } else { words };
                    words.replace("%{platform}", platform)
                }
            },
            State::Ready => {
                let n = entry.post.as_ref().map_or(0, |p| p.items.len());
                format!("{platform} · {}", t.count("items", n as f64, &[]))
            }
        };
        if let Some(element) = part(row, "status") {
            text(&element, &status);
            let failed = entry.state == State::Failed;
            set_attr(&element, "role", failed.then_some("alert"));
            set_attr(&element, "data-state", failed.then_some("failed"));
        }
        let busy = work.is_some();
        if let Some(button) = act(row, "retry") {
            hide(&button, !(entry.state == State::Failed && entry.reason != "unsupported"));
        }
        if let Some(open) = part(row, "open") {
            hide(&open, entry.post.is_none());
        }
        if let Some(button) = act(row, "remove") {
            disable(&button, work.is_some_and(|w| w.key == entry.key));
        }
        if let Some(hand) = part(row, "hand") {
            let shown =
                entry.state == State::Failed && entry.reason == "refused" && entry.link.platform == Platform::Instagram;
            hide(&hand, !shown);
            if shown && let Some(link) = part(&hand, "embed") {
                set_attr(&link, "href", Some(&format!("{}embed/captioned/", entry.link.url)));
            }
        }
        if let Some(loading) = part(row, "loading") {
            hide(&loading, entry.state != State::Loading);
        }
        let Some(body) = part(row, "body") else { return };
        hide(&body, entry.post.is_none());
        let Some(post) = &entry.post else { return };
        set_attr(row, "data-each", entry.each.then_some(""));
        let usable = post.items.iter().filter(|i| !i.sources.is_empty()).count();
        let chosen = entry.picked();
        let all_picked = usable > 0 && chosen.len() == usable;
        if let Some(bar) = part(row, "pickbar") {
            hide(&bar, usable < 2);
            if let Some(switch) = find::<Element>(&bar, "[role=switch]") {
                t.check(&switch, entry.each);
            }
            if let Some(button) = act(&bar, "pick") {
                label(&button, &t.say(if all_picked { "pick-none" } else { "pick-all" }));
            }
        }
        for (index, tile) in all::<Element>(row, ".dl-tile").into_iter().enumerate() {
            let available = post.items.get(index).is_some_and(|i| !i.sources.is_empty());
            let picked = available && entry.picked.get(index) == Some(&true);
            set_attr(&tile, "data-picked", (picked && entry.several()).then_some(""));
            set_attr(&tile, "data-out", (!picked).then_some(""));
            if let Some(box_) = find::<HtmlInputElement>(&tile, "input[data-k=pick]") {
                box_.set_checked(picked);
            }
            if let Some(list) = key_of(&tile, "quality") {
                list.set_value(&entry.quality.get(index).copied().unwrap_or(0).to_string());
                list.set_disabled(busy);
            }
            if let Some(button) = act(&tile, "save-one") {
                disable(&button, busy);
            }
        }
        let held_open =
            self.held.try_borrow().ok().and_then(|h| (h.open.key == entry.key).then_some(h.open.at).flatten());
        for set in self.blocks(row) {
            let Some(at) = set.get_attribute("data-og").and_then(|n| At::named(&n)) else { continue };
            let options = match at {
                At::Own(i) => entry.own.get(i),
                At::Shared(video) => entry.shared.get(usize::from(video)),
            };
            let Some(options) = options else { continue };
            if let Some(list) = key_of(&set, "format") {
                list.set_value(options.target.unwrap_or("own"));
                list.set_disabled(busy);
            }
            if let Some(size) = part(&set, "size") {
                hide(&size, !(rules::takes_size(options.target) && !options.fast));
                if let Some(field) = find::<HtmlInputElement>(&size, "input") {
                    if field.value() != options.max_mb && !field.matches(":focus").unwrap_or_default() {
                        field.set_value(&options.max_mb);
                    }
                    field.set_disabled(busy);
                }
            }
            let open = held_open == Some(at);
            if let Some(button) = act(&set, "more") {
                set_attr(&button, "aria-expanded", Some(if open { "true" } else { "false" }));
                disable(&button, busy);
            }
            if let Some(more) = part(&set, "more") {
                hide(&more, !open || busy);
            }
        }
        if let Some(actions) = part(row, "actions") {
            hide(&actions, usable == 0);
            if let Some(button) = act(&actions, "save") {
                let n = chosen.len().to_string();
                let words = if !entry.several() {
                    t.say("download-one")
                } else if chosen.len() < 2 {
                    t.say("save-picked")
                } else {
                    t.fill("save-zip", &[("n", &n)])
                };
                label(&button, &words);
                // The only post on the page: its download is the page's main action.
                set_attr(&button, "class", Some(if lead { PRIMARY } else { DEFAULT_SM }));
                set_attr(&button, "data-variant", Some(if lead { "primary" } else { "default" }));
                disable(&button, busy || chosen.is_empty());
            }
            if let Some(button) = act(&actions, "apart") {
                hide(&button, chosen.len() < 2);
                disable(&button, busy);
            }
            self.paint_work(&actions, work.filter(|w| w.key == entry.key));
        }
    }

    /// What the open set of options shows of the file it cuts.
    fn paint_open(&self) {
        let held = self.held.borrow();
        let Some(at) = held.open.at else { return };
        let Some(entry) = held.entries.iter().find(|e| e.key == held.open.key) else { return };
        let Some(set) = self.block(entry, at) else { return };
        let one = matches!(at, At::Own(_));
        if let Some(each) = part(&set, "each-only") {
            hide(&each, one);
        }
        let open = &held.open;
        if let Some(element) = part(&set, "cut-failed") {
            hide(&element, !(one && open.failed));
        }
        if let Some(element) = part(&set, "cut-loading") {
            hide(&element, !(one && !open.failed && open.file.is_none()));
        }
        let At::Own(index) = at else { return };
        let options = entry.options(index);
        let kind = entry.kind_of(index);
        let target = options.target;
        let audio = target.is_some_and(|id| formats::target(id).output == formats::Output::Audio);
        let can_crop = !audio && target != Some("ico") && !options.fast;
        if let Some(cuts) = part(&set, "cuts") {
            hide(&cuts, open.file.is_none() || open.failed);
            for (name, shown, pressed) in
                [("clip", kind == Kind::Video, open.clip.is_some()), ("crop", can_crop, open.cropper.is_some())]
            {
                if let Some(button) = act(&cuts, name) {
                    hide(&button, !shown);
                    set_attr(&button, "aria-expanded", Some(if pressed { "true" } else { "false" }));
                    crate::browser::toolbox::pictures::editors::pressed_words(&button, pressed);
                }
            }
        }
        if let Some(clip) = &open.clip {
            let name = open.file.as_ref().map(web_sys::File::name).unwrap_or_default();
            let same = sizes::same_format_target(kind, &name);
            clip.sync(options.start, options.end, options.fast, target.is_none() || target == same);
        }
        if let Some(cropper) = &open.cropper {
            cropper.sync(options.crop);
        }
        if let Some(place) = find::<Element>(&set, "[data-ed=crop]") {
            hide(&place, !can_crop);
        }
    }

    /// The buttons under the posts, and the empty strip before them.
    fn paint_bottom(&self) {
        let t = &self.tool;
        let held = self.held.borrow();
        let entries = &held.entries;
        t.show("empty", entries.is_empty());
        t.show("posts", !entries.is_empty());
        if let Some(button) = t.get::<Element>("[data-act=clear]") {
            hide(&button, entries.len() < 2);
        }
        let open = entries.iter().filter(|e| e.post.is_some()).count();
        let picked: usize = entries.iter().map(|e| e.picked().len()).sum();
        let pictures = self.pictures_of(&held).len();
        let music = held.music.open;
        let busy = held.work.is_some();
        t.show("all", open > 1 || pictures > 0 || music);
        if let Some(all_row) = t.get::<Element>("[data-if=all]") {
            if let Some(button) = act(&all_row, "every") {
                hide(&button, open < 2);
                label(&button, &t.fill("save-posts", &[("n", &picked.to_string())]));
                disable(&button, busy || picked == 0);
            }
            if let Some(button) = act(&all_row, "music") {
                hide(&button, !(pictures > 0 || music));
                label(&button, &t.say(if music { "music-close" } else { "music-open" }));
                set_attr(&button, "aria-expanded", Some(if music { "true" } else { "false" }));
            }
            self.paint_work(&all_row, held.work.as_ref().filter(|_| open > 1));
        }
        let failed = if held.failed.is_empty() { String::new() } else { t.say(held.failed) };
        t.error("failed", (!failed.is_empty()).then_some(failed.as_str()));
        if let Some((loaded, total)) = held.jobs.load {
            let (loaded, total_words) = (format_bytes(loaded), format_bytes(total));
            let words = if total > 0.0 {
                t.fill("loading", &[("loaded", &loaded), ("total", &total_words)])
            } else {
                t.fill("loading-unknown", &[("loaded", &loaded)])
            };
            t.out("load", &words);
        }
        t.show("load", held.jobs.load.is_some());
        if let Some(button) = t.get::<Element>("[data-act=get]") {
            disable(&button, t.text("links").trim().is_empty());
        }
    }
}
