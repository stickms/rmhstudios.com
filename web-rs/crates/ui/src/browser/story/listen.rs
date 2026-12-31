//! Listen (`ListenButton.tsx`, `ListenControls.tsx`): the button, and while reading its controls and two menus. The
//! voice is the widget's.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use leptos::prelude::*;
use serde::Deserialize;
use serde_json::json;
use wasm_bindgen::prelude::Closure;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Element, HtmlElement};

use super::super::dom::{self, esc, find, set_attr};
use super::super::menu::{self, Options};
use super::super::{field, listen as hear};
use super::{Story, Tools};
use crate::i18n::use_t;
use crate::icons::{Icon, markup};
use crate::islands::menu::{Align, Side};
use crate::islands::toast;
use crate::ui::button::{GHOST_ICON_SM, GHOST_SM};

const ROW: &str = "relative flex w-full min-h-9 pointer-coarse:min-h-11 cursor-pointer select-none items-center gap-2.5 \
    rounded-none px-3 py-2 text-start text-sm outline-none hover:bg-site-bg-subtle focus-visible:bg-site-bg-subtle";

pub struct Player {
    host: Element,
    article: Element,
    tools: Tools,
    at: Cell<usize>,
    of: Cell<usize>,
    menu: RefCell<Option<(menu::Open, HtmlElement)>>,
}

pub(super) fn attach(story: &Story, tools: &Tools) {
    let Some(host) = find::<Element>(&story.holder, "[data-listen]") else { return };
    let Some(player) = mount(host, story.article.clone(), tools) else { return };
    hear(&window(), "pagehide", false, move |_| reset(&player));
}

/// The Listen button in `host`, reading `article`; none where the browser has no voice.
pub fn mount(host: Element, article: Element, tools: &Tools) -> Option<Rc<Player>> {
    if !field(&window(), "speechSynthesis").is_truthy() {
        return None;
    }
    let player = Rc::new(Player {
        host,
        article,
        tools: tools.clone(),
        at: Cell::new(0),
        of: Cell::new(0),
        menu: RefCell::default(),
    });
    idle(&player);
    let this = player.clone();
    hear(&player.host, "click", false, move |event| {
        if let Some(act) = dom::act(&event) {
            press(&this, &act, &event);
        }
    });
    Some(player)
}

/// Stops, and gives the button back.
pub fn reset(player: &Player) {
    player.close();
    player.tools.call("stopListening", &[]);
    idle(player);
}

fn button(act: &str, class: &str, size: &str, label: &str, inner: &str) -> String {
    let named = if label.is_empty() {
        String::new()
    } else {
        [r#" aria-label=""#, &esc(label), r#"" title=""#, &esc(label), "\""].concat()
    };
    [
        r#"<button type="button" data-slot="button" data-variant="ghost" data-size=""#,
        size,
        r#"" class=""#,
        class,
        r#"" data-act=""#,
        act,
        "\"",
        &named,
        ">",
        inner,
        "</button>",
    ]
    .concat()
}

fn idle(player: &Player) {
    let words = use_t("read-aloud").s("listen", "Listen");
    let inner = [markup(Icon::Headphones, ""), esc(words)].concat();
    player.host.set_inner_html(&button("listen", GHOST_SM, "sm", "", &inner));
}

fn controls(player: &Player, rate: f64) {
    let t = use_t("read-aloud");
    let icon = |icon, class| markup(icon, class);
    let speed = [dom::number(rate), "×".to_owned()].concat();
    let speed_label = [t.s("speed", "Speed"), ": ", &speed].concat();
    let popup = |html: String| html.replacen("<button ", r#"<button aria-haspopup="menu" aria-expanded="false" "#, 1);
    let html = [
        &[
            "<span role=\"group\" aria-label=\"",
            &esc(t.s("listen", "Listen")),
            "\" class=\"inline-flex flex-wrap items-center gap-1\">",
        ]
        .concat(),
        &button("pause", GHOST_ICON_SM, "icon-sm", t.s("pause", "Pause"), &icon(Icon::Pause, "")).replacen(
            "<button ",
            r#"<button aria-pressed="false" "#,
            1,
        ),
        &button(
            "previous",
            GHOST_ICON_SM,
            "icon-sm",
            t.s("previous-paragraph", "Previous paragraph"),
            &icon(Icon::SkipBack, "rtl:rotate-180"),
        ),
        &button(
            "next",
            GHOST_ICON_SM,
            "icon-sm",
            t.s("next-paragraph", "Next paragraph"),
            &icon(Icon::SkipForward, "rtl:rotate-180"),
        ),
        &button("stop", GHOST_ICON_SM, "icon-sm", t.s("stop", "Stop"), &icon(Icon::Square, "")),
        &popup(button(
            "speed",
            GHOST_SM,
            "sm",
            &speed_label,
            &[r#"<span class="font-mono">"#, &speed, "</span>"].concat(),
        )),
        &popup(button("voice", GHOST_ICON_SM, "icon-sm", t.s("voice", "Voice"), &icon(Icon::Volume2, ""))),
        r#"<span role="status" aria-live="polite" class="t-meta"></span></span>"#,
    ]
    .concat();
    player.host.set_inner_html(&html);
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Voices {
    rates: Vec<f64>,
    rate: f64,
    #[serde(rename = "voiceURI")]
    voice_uri: Option<String>,
    voices: Vec<Voice>,
}

#[derive(Deserialize)]
struct Voice {
    uri: String,
    name: String,
    lang: String,
}

impl Player {
    fn close(&self) {
        if let Some((held, panel)) = self.menu.borrow_mut().take() {
            panel.remove();
            drop(held);
        }
        for name in ["speed", "voice"] {
            if let Some(trigger) = find::<Element>(&self.host, &["[data-act=", name, "]"].concat()) {
                set_attr(&trigger, "aria-expanded", Some("false"));
            }
        }
    }

    fn mark(&self) {
        if let Some(previous) = find::<Element>(&self.host, "[data-act=previous]") {
            set_attr(&previous, "disabled", (self.at.get() == 0).then_some(""));
        }
        if let Some(status) = find::<Element>(&self.host, "[role=status]") {
            let words = use_t("read-aloud").with(
                "status",
                "Reading paragraph {{current}} of {{total}}",
                &[("current", &(self.at.get() + 1)), ("total", &self.of.get())],
            );
            status.set_text_content(Some(&words));
        }
    }
}

fn press(player: &Rc<Player>, act: &str, event: &web_sys::Event) {
    match act {
        "listen" => start(player),
        "pause" => {
            let paused = find::<Element>(&player.host, "[data-act=pause]")
                .is_some_and(|b| b.get_attribute("aria-pressed").as_deref() == Some("true"));
            player.tools.call("control", &[if paused { "play" } else { "pause" }.into()]);
        }
        "speed" | "voice" => {
            let Some(trigger) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
            let Ok(Some(trigger)) = trigger.closest("button") else { return };
            menu(player, act, trigger);
        }
        other => {
            player.tools.call("control", &[other.into()]);
        }
    }
}

fn start(player: &Rc<Player>) {
    let t = use_t("read-aloud");
    let Some(voices) = player.tools.read::<Voices>("voices", &[]) else { return };
    controls(player, voices.rate);
    let this = player.clone();
    let heard = Closure::<dyn FnMut(String, f64, f64)>::new(move |state: String, at: f64, of: f64| {
        this.at.set(at as usize);
        this.of.set(of as usize);
        match state.as_str() {
            "idle" | "ended" => {
                this.close();
                idle(&this);
            }
            "at" => this.mark(),
            state => {
                if let Some(pause) = find::<Element>(&this.host, "[data-act=pause]") {
                    let paused = state == "paused";
                    set_attr(&pause, "aria-pressed", Some(if paused { "true" } else { "false" }));
                    let _ = pause.class_list().toggle_with_force("bg-site-bg-subtle", paused);
                }
            }
        }
    })
    .into_js_value();
    let words = js_sys::Object::new();
    for (key, value) in [
        ("codeSkipped", t.s("code-skipped", "Code block skipped")),
        ("image", t.s("image-alt", "Image: {{alt}}")),
        ("siteName", t.s("site-name", "RMH Studios")),
    ] {
        let _ = js_sys::Reflect::set(&words, &JsValue::from_str(key), &value.into());
    }
    if !player.tools.call("listen", &[player.article.clone().into(), words.into(), heard]).is_truthy() {
        toast::info(t.s("nothing-to-read", "There is no text to read here."));
        idle(player);
    }
}

fn row(act: &str, checked: bool, words: &str, hint: &str) -> String {
    let tick = if checked { markup(Icon::Check, "size-4") } else { r#"<span class="size-4"></span>"#.to_owned() };
    [
        r#"<button type="button" data-menu-item="" data-slot="menu-item" role="menuitemradio" aria-checked=""#,
        if checked { "true" } else { "false" },
        r#"" data-act=""#,
        &esc(act),
        r#"" class=""#,
        ROW,
        r#"">"#,
        &tick,
        r#"<span class="min-w-0 flex-1 truncate">"#,
        &esc(words),
        r#"</span><span class="t-meta">"#,
        &esc(hint),
        "</span></button>",
    ]
    .concat()
}

fn menu(player: &Rc<Player>, which: &str, trigger: Element) {
    let open = trigger.get_attribute("aria-expanded").as_deref() == Some("true");
    player.close();
    if open {
        return;
    }
    let Some(said) = player.tools.read::<Voices>("voices", &[]) else { return };
    let t = use_t("read-aloud");
    let speeds = which == "speed";
    let (label, wide, rows) = if speeds {
        let rows: String = said
            .rates
            .iter()
            .map(|&rate| {
                let number = dom::number(rate);
                row(&number, rate == said.rate, &[number.as_str(), "×"].concat(), "")
            })
            .collect();
        (t.s("speed", "Speed"), "w-32", rows)
    } else {
        let mut rows = row("", said.voice_uri.is_none(), t.s("voice-default", "System default"), "");
        for voice in &said.voices {
            rows += &row(&voice.uri, said.voice_uri.as_deref() == Some(&voice.uri), &voice.name, &voice.lang);
        }
        (t.s("voice", "Voice"), "w-64", rows)
    };
    let html = [
        r#"<div role="menu" aria-label=""#,
        &esc(label),
        r#"" tabindex="-1" data-slot="anchored-menu" data-state="open" class="anchored-menu surface-overlay py-1.5 max-h-80 overflow-y-auto "#,
        wide,
        r#"" style="top:0;left:0;visibility:hidden">"#,
        &rows,
        "</div>",
    ]
    .concat();
    let Some(panel) = dom::append(&html).and_then(|p| p.dyn_into::<HtmlElement>().ok()) else { return };
    let options = Options { side: Side::Bottom, align: Align::Start, over: None, focus: true };
    let this = player.clone();
    let held = menu::open(panel.clone(), trigger.clone(), options, Rc::new(move || this.close()));
    set_attr(&trigger, "aria-expanded", Some("true"));
    let this = player.clone();
    let (rate, voice) = (said.rate, said.voice_uri);
    hear(&panel, "click", false, move |event| {
        let Some(chosen) = dom::act(&event) else { return };
        let (rate, voice) = if speeds {
            (chosen.parse().unwrap_or(rate), voice.clone())
        } else {
            (rate, (!chosen.is_empty()).then_some(chosen))
        };
        let prefs = json!({ "rate": rate, "voiceURI": voice }).to_string();
        this.tools.call("setPrefs", &[prefs.into()]);
        this.close();
        if speeds && let Some(trigger) = find::<Element>(&this.host, "[data-act=speed]") {
            let words = [dom::number(rate), "×".to_owned()].concat();
            let label = [use_t("read-aloud").s("speed", "Speed"), ": ", &words].concat();
            set_attr(&trigger, "aria-label", Some(&label));
            set_attr(&trigger, "title", Some(&label));
            if let Some(shown) = trigger.first_element_child() {
                shown.set_text_content(Some(&words));
            }
        }
    });
    player.menu.replace(Some((held, panel)));
}
