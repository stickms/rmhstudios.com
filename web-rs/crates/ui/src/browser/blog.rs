//! The tools of a Log (`ArticleBody.tsx`, `ReadingToolbar.tsx`, `ListenControls.tsx`, `ReadingRuler.tsx`,
//! `useHighlightKit.tsx`, `ArticleNotes.tsx`, `ArticleTakeaways.tsx`) for a signed-out reader, on the markup
//! `pages/blog.rs` draws: the copied link, the AI's summary, the reading ruler, the article read aloud, footnotes in the
//! margin or beside their marker, and what a selection can do.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use leptos::prelude::*;
use leptos::task::spawn_local;
use serde::{Deserialize, Serialize};
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::Closure;
use web_sys::{
    Element, Event, HtmlElement, HtmlSelectElement, KeyboardEvent, Node, SpeechSynthesis, SpeechSynthesisUtterance,
    SpeechSynthesisVoice,
};

use super::dom::{self, all, find, set_attr};
use super::{api, go, listen, page_locale, storage};
use crate::address::href;
use crate::calc::passage::{self, Chunk, Selected};
use crate::islands::toast;

const RULER: &str = "rmh-reading-ruler";
const PREFS: &str = "rmh-listen-prefs";
/// A summary is written by a model on the first request.
const SUMMARY_MS: u32 = 45_000;

pub fn attach() {
    let Some(page) = find::<Element>(&document().document_element().expect("a document"), "[data-blog]") else {
        return;
    };
    let slug = page.get_attribute("data-blog").unwrap_or_default();
    let Some(article) = find::<Element>(&page, ".rf-article") else { return };
    copy_link(&page);
    takeaways(&page, &slug);
    ruler(&page, &article);
    listening(&page, &article);
    footnotes(&page, &article);
    selection(&page, &article);
}

fn closest(event: &Event, selector: &str) -> Option<Element> {
    event.target()?.dyn_into::<Element>().ok()?.closest(selector).ok().flatten()
}

fn copy_link(page: &Element) {
    let Some(button) = find::<Element>(page, "button[data-copy]") else { return };
    let link = button.get_attribute("data-copy").unwrap_or_default();
    let turn = Rc::new(Cell::new(0_u32));
    let shown = button.clone();
    listen(&button, "click", false, move |_| {
        let (button, link, turn) = (shown.clone(), link.clone(), turn.clone());
        let mine = turn.get() + 1;
        turn.set(mine);
        spawn_local(async move {
            // A browser that refuses says nothing, as React's button does not.
            if !super::reading::copy(&link).await {
                return;
            }
            let said = crate::i18n::use_t("c-ui").s("copied", "Copied");
            toast::success(said);
            super::reading::copied(&button, Some(said));
            set_timeout(
                move || {
                    if turn.get() == mine {
                        super::reading::copied(&button, None);
                    }
                },
                std::time::Duration::from_secs(2),
            );
        });
    });
}

#[derive(Deserialize)]
struct Takeaways {
    takeaways: Vec<String>,
}

/// Fills the summary's place, or takes it away when there is none.
fn takeaways(page: &Element, slug: &str) {
    let Some(aside) = find::<Element>(page, "[data-takeaways]") else { return };
    let path = href("/api/ai/takeaways", &[("slug", Some(slug))]);
    spawn_local(async move {
        let said = api::raw("GET", &path, None, &[], Some(SUMMARY_MS)).await;
        let lines = said
            .ok()
            .filter(api::Raw::ok)
            .and_then(|answer| serde_json::from_value::<Takeaways>(answer.body).ok())
            .map_or_else(Vec::new, |t| t.takeaways);
        let Some(list) = find::<Element>(&aside, "[data-lines]") else { return };
        if lines.is_empty() {
            aside.remove();
            return;
        }
        let items: String = lines.iter().map(|line| ["<li>", &dom::esc(line), "</li>"].concat()).collect();
        list.set_inner_html(&items);
        set_attr(&aside, "aria-busy", Some("false"));
    });
}

// ─── The reading ruler ──────────────────────────────────────────────────

struct Ruler {
    root: HtmlElement,
    top: Cell<f64>,
    line: f64,
    via_keyboard: Cell<bool>,
}

impl Ruler {
    fn band(&self) -> f64 {
        self.line * 2.0
    }

    fn set(&self, top: f64) {
        self.top.set(top);
        let style = self.root.style();
        let _ = style.set_property("--rf-ruler-top", &dom::px(top));
        let _ = style.set_property("--rf-ruler-h", &dom::px(self.band()));
    }

    /// Puts the band around `y` of the window, kept on screen.
    fn place(&self, y: f64) {
        let height = f64::from(self.root.client_height());
        self.set((y - self.band() / 2.0).round().clamp(0.0, (height - self.band()).max(0.0)));
    }
}

fn line_height(article: &Element) -> f64 {
    let style = window().get_computed_style(article).ok().flatten();
    let read = |name: &str| style.as_ref().and_then(|s| s.get_property_value(name).ok()).map(|v| dom::parsed(&v));
    match read("line-height") {
        Some(height) if height.is_finite() && height > 0.0 => height,
        _ => read("font-size").filter(|s| s.is_finite() && *s > 0.0).map_or(28.0, |size| size * 1.5),
    }
}

fn raised(article: &Element) -> Option<Rc<Ruler>> {
    let html = r#"<div aria-hidden="true" data-rf-skip="" class="rf-ruler"><div class="rf-ruler__dim rf-ruler__dim--top"></div><div class="rf-ruler__band"></div><div class="rf-ruler__dim rf-ruler__dim--bottom"></div></div>"#;
    let root: HtmlElement = dom::append(html)?.unchecked_into();
    set_attr(&root, "data-motion", Some(if super::motion::motion_still() { "none" } else { "smooth" }));
    let ruler = Ruler { root, top: Cell::new(0.0), line: line_height(article), via_keyboard: Cell::new(false) };
    ruler.set((f64::from(ruler.root.client_height()) * 0.4).round());
    Some(Rc::new(ruler))
}

fn ruler(page: &Element, article: &Element) {
    let Some(switch) = find::<Element>(page, "button[data-ruler]") else { return };
    let held: Rc<RefCell<Option<Rc<Ruler>>>> = Rc::default();
    let show = {
        let (held, switch, article) = (held.clone(), switch.clone(), article.clone());
        move |on: bool| {
            set_attr(&switch, "aria-checked", Some(if on { "true" } else { "false" }));
            set_attr(&switch, "class", Some(&crate::ui::history::switch_class(on)));
            if let Ok(Some(thumb)) = switch.query_selector("span") {
                set_attr(&thumb, "class", Some(crate::ui::history::thumb_class(on)));
            }
            let mut held = held.borrow_mut();
            if on && held.is_none() {
                *held = raised(&article);
            } else if !on && let Some(ruler) = held.take() {
                ruler.root.remove();
            }
        }
    };
    show(storage::read(RULER).as_deref() == Some("1"));
    let pressed = switch.clone();
    listen(&switch, "click", false, move |_| {
        let on = pressed.get_attribute("aria-checked").as_deref() != Some("true");
        storage::write(RULER, if on { "1" } else { "0" });
        show(on);
    });

    let page_document = document();
    let now = {
        let held = held.clone();
        move || held.borrow().clone()
    };
    let ruler = now.clone();
    listen(&page_document, "keydown", true, move |event| {
        let Some(ruler) = ruler() else { return };
        let key: &KeyboardEvent = event.unchecked_ref();
        let name = key.key();
        let steps = ["ArrowUp", "ArrowDown", "Home", "End", "PageUp", "PageDown"].contains(&name.as_str());
        ruler.via_keyboard.set(steps || key.shift_key());
        if key.default_prevented() || key.alt_key() || key.ctrl_key() || key.meta_key() || key.shift_key() {
            return;
        }
        if closest(&event, "input,textarea,select,[contenteditable],[role=dialog]").is_some() {
            return;
        }
        let step = match name.as_str() {
            "ArrowDown" => ruler.line,
            "ArrowUp" => -ruler.line,
            _ => return,
        };
        let next = ruler.top.get() + step;
        let margin = ruler.line * 3.0;
        // Near an edge the page scrolls, and the band is not pinned there.
        if next < margin || next > f64::from(ruler.root.client_height()) - ruler.band() - margin {
            return;
        }
        event.prevent_default();
        ruler.set(next);
    });
    let ruler = now.clone();
    listen(&page_document, "pointerdown", true, move |_| {
        if let Some(ruler) = ruler() {
            ruler.via_keyboard.set(false);
        }
    });
    let (ruler, within) = (now.clone(), article.clone());
    listen(&page_document, "focusin", false, move |event| {
        let Some(ruler) = ruler() else { return };
        let Some(target) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
        if within.contains(Some(&target)) {
            let at = target.get_bounding_client_rect();
            ruler.place(at.top() + at.height() / 2.0);
        }
    });
    let (ruler, within) = (now.clone(), article.clone());
    listen(&page_document, "selectionchange", false, move |_| {
        let Some(ruler) = ruler().filter(|r| r.via_keyboard.get()) else { return };
        let Some(selected) = window().get_selection().ok().flatten().filter(|s| s.range_count() > 0) else { return };
        if !selected.focus_node().is_some_and(|node| within.contains(Some(&node))) {
            return;
        }
        let Ok(range) = selected.get_range_at(0) else { return };
        let at = range.get_bounding_client_rect();
        ruler.place(at.bottom() - at.height().min(ruler.line) / 2.0);
    });
    listen(&window(), "resize", false, move |_| {
        if let Some(ruler) = now() {
            ruler.set(ruler.top.get().min((f64::from(ruler.root.client_height()) - ruler.band()).max(0.0)));
        }
    });
}

// ─── Read aloud ─────────────────────────────────────────────────────────

#[derive(Serialize, Deserialize, Clone)]
struct Prefs {
    rate: f32,
    #[serde(rename = "voiceURI")]
    voice: Option<String>,
}

/// `lib/core/persist.ts`'s envelope.
#[derive(Serialize, Deserialize)]
struct Stored {
    v: u32,
    d: Prefs,
}

fn prefs() -> Prefs {
    storage::read_json::<Stored>(PREFS).filter(|s| s.v == 1).map_or(Prefs { rate: 1.0, voice: None }, |s| s.d)
}

#[derive(Clone, Copy, PartialEq)]
enum State {
    Idle,
    Playing,
    Paused,
}

struct Player {
    synth: SpeechSynthesis,
    chunks: Vec<Chunk>,
    blocks: Vec<Element>,
    state: Cell<State>,
    cursor: Cell<usize>,
    /// The utterance chain: what a cancelled one says later is not listened to.
    chain: Cell<u32>,
    /// What the utterance in the queue calls, held while it can.
    calls: RefCell<Vec<Closure<dyn FnMut()>>>,
    controls: Controls,
}

struct Controls {
    start: HtmlElement,
    group: HtmlElement,
    status: Element,
}

impl Controls {
    fn running(&self, on: bool) {
        set_attr(&self.start, "hidden", on.then_some(""));
        set_attr(&self.group, "hidden", (!on).then_some(""));
        if !on {
            self.status.set_text_content(None);
        }
    }
}

impl Player {
    fn block(&self) -> usize {
        self.chunks.get(self.cursor.get()).map_or(0, |c| c.block)
    }

    fn unmark(&self) {
        for block in &self.blocks {
            set_attr(block, "data-speaking", None);
        }
    }

    fn mark(&self, at: usize) {
        self.unmark();
        let Some(block) = self.blocks.get(at) else { return };
        set_attr(block, "data-speaking", Some(""));
        let rect = block.get_bounding_client_rect();
        let tall = window().inner_height().ok().and_then(|h| h.as_f64()).unwrap_or(0.0);
        if rect.top() < 0.0 || rect.bottom() > tall {
            let options = web_sys::ScrollIntoViewOptions::new();
            options.set_block(web_sys::ScrollLogicalPosition::Center);
            block.scroll_into_view_with_scroll_into_view_options(&options);
        }
        let line = self.controls.start.get_attribute("data-status").unwrap_or_default();
        let words =
            line.replace("{{current}}", &(at + 1).to_string()).replace("{{total}}", &self.blocks.len().to_string());
        self.controls.status.set_text_content(Some(&words));
    }

    fn voice(&self, chosen: Option<&str>, language: &str) -> Option<SpeechSynthesisVoice> {
        let voices: Vec<SpeechSynthesisVoice> = self.synth.get_voices().iter().map(|v| v.unchecked_into()).collect();
        if let Some(voice) = chosen.and_then(|uri| voices.iter().find(|v| v.voice_uri() == uri)) {
            return Some(voice.clone());
        }
        let wanted = language.to_lowercase();
        let base = wanted.split('-').next().unwrap_or_default().to_owned();
        let by = |f: &dyn Fn(String) -> bool| voices.iter().find(|v| f(v.lang().to_lowercase())).cloned();
        by(&|l| l == wanted).or_else(|| by(&|l| l.starts_with(&format!("{base}-")))).or_else(|| by(&|l| l == base))
    }

    fn speak(self: &Rc<Self>, at: usize, run: u32) {
        if run != self.chain.get() {
            return;
        }
        let Some(chunk) = self.chunks.get(at) else { return self.stop() };
        self.cursor.set(at);
        let Ok(utterance) = SpeechSynthesisUtterance::new_with_text(&chunk.text) else { return self.stop() };
        let language = page_locale().code;
        let prefs = prefs();
        utterance.set_lang(language);
        if let Some(voice) = self.voice(prefs.voice.as_deref(), language) {
            utterance.set_voice(Some(&voice));
        }
        utterance.set_rate(prefs.rate);
        let block = chunk.block;
        let player = self.clone();
        let started = Closure::<dyn FnMut()>::new(move || {
            if run == player.chain.get() {
                player.state.set(State::Playing);
                player.mark(block);
            }
        });
        let player = self.clone();
        let ended = Closure::<dyn FnMut()>::new(move || {
            if run == player.chain.get() && player.state.get() == State::Playing {
                player.speak(at + 1, run);
            }
        });
        let player = self.clone();
        let failed = Closure::<dyn FnMut()>::new(move || {
            if run == player.chain.get() {
                player.stop();
            }
        });
        utterance.set_onstart(Some(started.as_ref().unchecked_ref()));
        utterance.set_onend(Some(ended.as_ref().unchecked_ref()));
        utterance.set_onerror(Some(failed.as_ref().unchecked_ref()));
        // The one just spoken still runs its `onend` here, so it is let go only with the one after.
        let mut calls = self.calls.borrow_mut();
        if calls.len() > 3 {
            calls.drain(..3);
        }
        calls.extend([started, ended, failed]);
        drop(calls);
        self.synth.speak(&utterance);
    }

    /// From the first utterance of `block`.
    fn play(self: &Rc<Self>, block: usize) {
        let run = self.chain.get() + 1;
        self.chain.set(run);
        self.synth.cancel();
        self.synth.resume();
        let Some(at) = self.chunks.iter().position(|c| c.block >= block) else { return self.stop() };
        self.state.set(State::Playing);
        self.controls.running(true);
        self.pressed(false);
        self.speak(at, run);
    }

    fn stop(&self) {
        self.chain.set(self.chain.get() + 1);
        self.state.set(State::Idle);
        self.cursor.set(0);
        self.synth.cancel();
        self.unmark();
        self.controls.running(false);
    }

    fn pressed(&self, paused: bool) {
        if let Some(pause) = find::<Element>(&self.controls.group, "[data-listen=pause]") {
            set_attr(&pause, "aria-pressed", Some(if paused { "true" } else { "false" }));
            let _ = pause.class_list().toggle_with_force("bg-site-bg-subtle", paused);
        }
    }

    fn pause(self: &Rc<Self>) {
        match self.state.get() {
            State::Playing => {
                self.synth.pause();
                self.state.set(State::Paused);
                self.pressed(true);
            }
            State::Paused => {
                self.synth.resume();
                self.state.set(State::Playing);
                self.pressed(false);
            }
            State::Idle => {}
        }
    }
}

/// What a block says, leaving out what is skipped and, for a list item, the blocks inside it.
fn said(element: &Node, own: bool, out: &mut String) {
    let children = element.child_nodes();
    for i in 0..children.length() {
        let Some(child) = children.get(i) else { continue };
        if child.node_type() == Node::TEXT_NODE {
            out.push_str(&child.text_content().unwrap_or_default());
        } else if let Ok(element) = child.dyn_into::<Element>() {
            let skipped = element.matches("[data-rf-skip],[aria-hidden=true],[hidden]").unwrap_or(false);
            if skipped || (own && element.matches("ul,ol,p,pre,blockquote,table").unwrap_or(false)) {
                continue;
            }
            if element.tag_name() == "BR" {
                out.push(' ');
            } else {
                said(&element, own, out);
            }
        }
    }
}

/// The article as blocks, and what each says.
fn read(article: &Element, code_skipped: &str, image: &str) -> (Vec<Element>, Vec<String>) {
    let (mut blocks, mut texts) = (Vec::new(), Vec::new());
    for element in all::<Element>(article, "p,h1,h2,h3,h4,h5,h6,li,pre,img") {
        if element.closest("[data-rf-skip],[aria-hidden=true],[hidden]").ok().flatten().is_some() {
            continue;
        }
        let tag = element.tag_name();
        let (held, text) = match tag.as_str() {
            "PRE" => (element.clone(), code_skipped.to_owned()),
            "IMG" => {
                let alt = passage::spoken(&element.get_attribute("alt").unwrap_or_default());
                if alt.is_empty() {
                    continue;
                }
                let held = element.closest("figure").ok().flatten().unwrap_or_else(|| element.clone());
                (held, image.replace("{{alt}}", &alt))
            }
            _ if element.closest("pre").ok().flatten().is_some() => continue,
            _ => {
                let mut text = String::new();
                said(&element, tag == "LI", &mut text);
                (element.clone(), passage::spoken(&text))
            }
        };
        if !text.is_empty() {
            blocks.push(held);
            texts.push(text);
        }
    }
    (blocks, texts)
}

fn listening(page: &Element, article: &Element) {
    let Ok(synth) = window().speech_synthesis() else { return };
    // A browser with no voice gets no dead button.
    if !js_sys::Reflect::has(&window(), &"speechSynthesis".into()).unwrap_or(false) {
        return;
    }
    let (Some(start), Some(group), Some(status)) = (
        find::<HtmlElement>(page, "[data-listen=start]"),
        find::<HtmlElement>(page, ".bl-listen"),
        find::<Element>(page, "[data-listen=status]"),
    ) else {
        return;
    };
    set_attr(&start, "hidden", None);
    let rate = find::<HtmlSelectElement>(&group, "[data-listen=rate]");
    let voice = find::<HtmlSelectElement>(&group, "[data-listen=voice]");
    if let Some(rate) = &rate {
        rate.set_value(&prefs().rate.to_string());
    }
    let player: Rc<RefCell<Option<Rc<Player>>>> = Rc::default();

    // The voices come late in some browsers, so the list is filled whenever they change.
    let fill = {
        let (synth, voice) = (synth.clone(), voice.clone());
        move || {
            let Some(select) = &voice else { return };
            let base = page_locale().code.to_lowercase();
            let base = base.split('-').next().unwrap_or_default().to_owned();
            let default = select.first_element_child().map(|o| o.outer_html()).unwrap_or_default();
            let options: String = synth
                .get_voices()
                .iter()
                .map(|v| v.unchecked_into::<SpeechSynthesisVoice>())
                .filter(|v| v.lang().to_lowercase().split(['-', '_']).next() == Some(base.as_str()))
                .map(|v| {
                    let (uri, name) = (dom::esc(&v.voice_uri()), dom::esc(&v.name()));
                    [r#"<option value=""#, &uri, "\">", &name, " (", &dom::esc(&v.lang()), ")</option>"].concat()
                })
                .collect();
            select.set_inner_html(&[default, options].concat());
            select.set_value(prefs().voice.as_deref().unwrap_or(""));
        }
    };
    fill();
    let changed = Closure::<dyn FnMut()>::new(fill).into_js_value();
    synth.set_onvoiceschanged(Some(changed.unchecked_ref()));

    let begin = {
        let (player, synth, article) = (player.clone(), synth.clone(), article.clone());
        let controls = (start.clone(), group.clone(), status.clone());
        move || {
            let (start, group, status) = controls.clone();
            let attr = |name: &str| start.get_attribute(name).unwrap_or_default();
            let (blocks, texts) = read(&article, &attr("data-code"), &attr("data-image"));
            let chunks = passage::chunks(&texts);
            if chunks.is_empty() {
                toast::info(attr("data-nothing"));
                return;
            }
            let new = Rc::new(Player {
                synth: synth.clone(),
                chunks,
                blocks,
                state: Cell::new(State::Idle),
                cursor: Cell::new(0),
                chain: Cell::new(0),
                calls: RefCell::default(),
                controls: Controls { start, group, status },
            });
            *player.borrow_mut() = Some(new.clone());
            new.play(0);
        }
    };
    listen(&start, "click", false, move |_| begin());
    let now = {
        let player = player.clone();
        move || player.borrow().clone().filter(|p| p.state.get() != State::Idle)
    };
    let current = now.clone();
    listen(&group, "click", false, move |event| {
        let Some(button) = closest(&event, "button[data-listen]") else { return };
        let Some(player) = current() else { return };
        match button.get_attribute("data-listen").as_deref() {
            Some("pause") => player.pause(),
            Some("back") => player.play(player.block().saturating_sub(1)),
            Some("next") => player.play(player.block() + 1),
            _ => player.stop(),
        }
    });
    let current = now.clone();
    let (rate_held, voice_held) = (rate.clone(), voice.clone());
    // The new speed or voice is in the next utterance.
    listen(&group, "change", false, move |_| {
        if current().is_none() {
            return;
        }
        let prefs = Prefs {
            rate: rate_held.as_ref().and_then(|r| r.value().parse().ok()).unwrap_or(1.0),
            voice: voice_held.as_ref().map(HtmlSelectElement::value).filter(|v| !v.is_empty()),
        };
        storage::write_json(PREFS, &Stored { v: 1, d: prefs });
    });
    // A press on a paragraph jumps there; links, controls and selections are left alone.
    let current = now.clone();
    listen(article, "click", false, move |event| {
        let Some(player) = current() else { return };
        if closest(&event, "a,button,input,textarea,select,summary,[data-rf-skip]").is_some() {
            return;
        }
        let selected = window().get_selection().ok().flatten();
        if selected.is_some_and(|s| !s.is_collapsed()) {
            return;
        }
        let Some(target) = event.target().and_then(|t| t.dyn_into::<Node>().ok()) else { return };
        if let Some(at) = player.blocks.iter().rposition(|b| b.contains(Some(&target))) {
            player.play(at);
        }
    });
    listen(&window(), "pagehide", false, move |_| {
        if let Some(player) = now() {
            player.stop();
        }
    });
}

// ─── Footnotes ──────────────────────────────────────────────────────────

/// The notes stand in the margin where there is room for them.
fn sidenotes(article: &Element) {
    let Some(main) = article.closest("main").ok().flatten() else { return };
    let (at, edge) = (article.get_bounding_client_rect(), main.get_bounding_client_rect());
    let style = window().get_computed_style(article).ok().flatten();
    let rtl = style.and_then(|s| s.get_property_value("direction").ok()).as_deref() == Some("rtl");
    let room = if rtl { at.left() - edge.left() } else { edge.right() - at.right() };
    set_attr(article, "data-sidenotes", Some(if room >= 256.0 { "on" } else { "off" }));
}

fn footnotes(page: &Element, article: &Element) {
    if find::<Element>(article, ".rf-footnotes").is_none() {
        return;
    }
    sidenotes(article);
    let within = article.clone();
    listen(&window(), "resize", false, move |_| sidenotes(&within));
    let (page, within) = (page.clone(), article.clone());
    listen(article, "click", false, move |event| {
        let Some(marker) = closest(&event, "a[data-note]") else { return };
        event.prevent_default();
        // With the note in the margin it is on screen already.
        if within.get_attribute("data-sidenotes").as_deref() == Some("on") {
            return;
        }
        let id = ["#rf-pop-", &marker.get_attribute("data-note").unwrap_or_default()].concat();
        let Some(panel) = find::<HtmlElement>(&page, &id) else { return };
        if panel.show_popover().is_err() {
            return;
        }
        let at = marker.get_bounding_client_rect();
        let wide = document().document_element().map_or(0.0, |d| f64::from(d.client_width()));
        let left = (at.left() - 40.0).min(wide - f64::from(panel.offset_width()) - 12.0).max(12.0);
        let tall = window().inner_height().ok().and_then(|h| h.as_f64()).unwrap_or(0.0);
        let height = f64::from(panel.offset_height());
        let top = if at.bottom() + 8.0 + height > tall { at.top() - height - 8.0 } else { at.bottom() + 8.0 };
        let style = panel.style();
        let _ = style.set_property("margin", "0");
        let _ = style.set_property("left", &dom::px(left));
        let _ = style.set_property("top", &dom::px(top.max(8.0)));
    });
}

// ─── A selection ────────────────────────────────────────────────────────

const BLOCKS: &str = "p,li,h1,h2,h3,h4,h5,h6,blockquote,pre,figcaption,td,th,dt,dd,div,section,article";

/// The article's text as one string, a line break where a block begins, and where each text node stands in it.
#[derive(Default)]
struct Index {
    text: Vec<u16>,
    nodes: Vec<(Node, usize)>,
    block: Option<Element>,
}

impl Index {
    fn walk(&mut self, node: &Node) {
        let children = node.child_nodes();
        for i in 0..children.length() {
            let Some(child) = children.get(i) else { continue };
            if child.node_type() == Node::TEXT_NODE {
                let value = child.text_content().unwrap_or_default();
                let Some(parent) = child.parent_element() else { continue };
                if value.is_empty() {
                    continue;
                }
                let block = parent.closest(BLOCKS).ok().flatten();
                let changed = self.block.as_ref().is_some_and(|b| !b.is_same_node(block.as_deref()));
                if changed && !self.text.is_empty() && self.text.last() != Some(&10) {
                    self.text.push(10);
                }
                self.block = block;
                self.nodes.push((child, self.text.len()));
                self.text.extend(value.encode_utf16());
            } else if let Some(element) = child.dyn_ref::<Element>()
                && !element.matches("[data-rf-skip],script,style").unwrap_or(false)
            {
                self.walk(&child);
            }
        }
    }

    /// Where the point of a range is in the text.
    fn offset(&self, container: &Node, offset: u32) -> Option<usize> {
        let held = self.nodes.iter().find(|(node, _)| node.is_same_node(Some(container)));
        if let Some((node, start)) = held {
            let length = node.text_content().map_or(0, |t| t.encode_utf16().count());
            return Some(start + (offset as usize).min(length));
        }
        if container.node_type() == Node::TEXT_NODE {
            return None;
        }
        match container.child_nodes().get(offset) {
            Some(child) => self.nodes.iter().find(|(node, _)| child.contains(Some(node))).map(|(_, start)| *start),
            None => self
                .nodes
                .iter()
                .rev()
                .find(|(node, _)| container.contains(Some(node)))
                .map(|(node, start)| start + node.text_content().map_or(0, |t| t.encode_utf16().count())),
        }
    }
}

/// What is selected in the article, and where on screen.
fn chosen(article: &Element) -> Option<(Index, Selected, web_sys::DomRect)> {
    let selected = window().get_selection().ok().flatten().filter(|s| s.range_count() > 0 && !s.is_collapsed())?;
    let inside = |node: Option<Node>| node.is_some_and(|n| article.contains(Some(&n)));
    if !inside(selected.anchor_node()) || !inside(selected.focus_node()) {
        return None;
    }
    let range = selected.get_range_at(0).ok()?;
    let mut index = Index::default();
    index.walk(article);
    let start = index.offset(&range.start_container().ok()?, range.start_offset().ok()?)?;
    let end = index.offset(&range.end_container().ok()?, range.end_offset().ok()?)?;
    let at = passage::trimmed(&index.text, start.min(end), start.max(end))?;
    Some((index, at, range.get_bounding_client_rect()))
}

fn selection(page: &Element, article: &Element) {
    let Some(toolbar) = find::<HtmlElement>(page, ".rf-seltool") else { return };
    let article = article.clone();
    let waiting: Rc<Cell<u32>> = Rc::default();
    let show = {
        let (toolbar, article, page) = (toolbar.clone(), article.clone(), page.clone());
        move || {
            let found = chosen(&article);
            for button in all::<Element>(&page, ".bl-marks [data-passage]") {
                set_attr(&button, "disabled", found.is_none().then_some(""));
            }
            set_attr(&toolbar, "hidden", found.is_none().then_some(""));
            let Some((_, _, rect)) = found else { return };
            let wide = document().document_element().map_or(0.0, |d| f64::from(d.client_width()));
            let top = if rect.top() > 64.0 { rect.top() - 52.0 } else { rect.bottom() + 8.0 };
            let left = rect.left().min(wide - 220.0).max(8.0);
            let style = toolbar.style();
            let _ = style.set_property("top", &dom::px(top));
            let _ = style.set_property("left", &dom::px(left));
        }
    };
    let show = Rc::new(show);
    listen(&document(), "selectionchange", false, move |_| {
        let turn = waiting.get() + 1;
        waiting.set(turn);
        let (waiting, show) = (waiting.clone(), show.clone());
        set_timeout(
            move || {
                if waiting.get() == turn {
                    show();
                }
            },
            std::time::Duration::from_millis(140),
        );
    });
    // A press on the toolbar must not end the selection it acts on.
    listen(&toolbar, "mousedown", false, |event| event.prevent_default());
    let words = toolbar.clone();
    let title = page.query_selector("h1").ok().flatten().and_then(|h| h.text_content()).unwrap_or_default();
    listen(page, "click", false, move |event| {
        let Some(button) = closest(&event, "button[data-passage]") else { return };
        let said = |name: &str| words.get_attribute(name).unwrap_or_default();
        let act = button.get_attribute("data-passage").unwrap_or_default();
        if act == "highlight" || act == "note" {
            toast::info(said("data-sign-in"));
            return;
        }
        let Some((index, at, _)) = chosen(&article) else { return };
        let location = window().location();
        let here = [location.origin().unwrap_or_default(), location.pathname().unwrap_or_default()].concat();
        if act == "copy" {
            let Some(link) = passage::link(&here, &index.text, at) else { return };
            let (copied, failed) = (said("data-copied"), said("data-failed"));
            spawn_local(async move {
                if super::reading::copy(&link).await {
                    toast::success(copied);
                } else {
                    toast::error(failed);
                }
            });
        } else {
            let quote = said("data-quote");
            let words = |q: &str, t: &str| quote.replace("{{quote}}", q).replace("{{title}}", t);
            let Some((text, url)) = passage::share(&here, title.trim(), &index.text, at, words) else { return };
            go(&href(
                "/share",
                &[("title", Some("")), ("text", Some(&text)), ("url", Some(&url)), ("pending", Some(""))],
            ));
        }
    });
}
