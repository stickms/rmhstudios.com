//! The replay player (play, pause, scrub, speed) and the owner's switch and delete.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use leptos::prelude::*;
use serde::Deserialize;
use serde_json::{Value, json};
use site_ui::browser::dom::{self, on, set_attr};
use site_ui::browser::{api, lazy};
use site_ui::i18n::use_t;
use site_ui::icons::{Icon, markup};
use site_ui::islands::dialogs::Confirm;
use site_ui::islands::toast;
use wasm_bindgen::JsCast;
use web_sys::{Element, Event, HtmlButtonElement, HtmlInputElement};

use super::player::{Board, Words, cadence, stage};

pub fn attach() {
    if let Ok(Some(root)) = document().query_selector("[data-odds-player]") {
        player(root);
    }
    if let Ok(Some(root)) = document().query_selector("[data-odds-owner]") {
        owner(root);
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Held {
    inputs: Vec<Value>,
    rendered: bool,
    board: Option<Board>,
    duration_ms: i64,
    words: [String; 4],
}

struct Player {
    root: Element,
    held: Held,
    words: Words,
    step: usize,
    playing: bool,
    speed: f64,
    timer: Option<TimeoutHandle>,
}

impl Player {
    fn draw(&self) {
        let total = self.held.inputs.len();
        if let Some(place) = dom::find::<Element>(&self.root, "[data-stage]") {
            place.set_inner_html(&stage(
                &self.held.inputs,
                self.held.rendered,
                self.held.board.as_ref(),
                self.step,
                &self.words,
            ));
        }
        if let Some(range) = dom::find::<HtmlInputElement>(&self.root, "input[type=range]") {
            range.set_value(&self.step.to_string());
        }
        if let Some(step) = dom::find::<Element>(&self.root, "[data-step]") {
            step.set_text_content(Some(&self.step.to_string()));
        }
        if let Some(button) = dom::find::<Element>(&self.root, "[data-act=play]") {
            let t = use_t("site");
            let (icon, label) = if self.playing {
                (Icon::Pause, t.s("replay-pause", "Pause"))
            } else if self.step >= total {
                (Icon::Play, t.s("replay-replay", "Replay"))
            } else {
                (Icon::Play, t.s("replay-play", "Play"))
            };
            // The mark is the button's own child: its padding is less with one (`has-[>svg]`).
            button.set_inner_html(&[&markup(icon, ""), "<span>", &dom::esc(label), "</span>"].concat());
        }
    }
}

/// Waits one move and takes it, for as long as it is playing.
fn tick(player: &Rc<RefCell<Player>>) {
    let mut p = player.borrow_mut();
    if let Some(timer) = p.timer.take() {
        timer.clear();
    }
    if !p.playing {
        return;
    }
    let total = p.held.inputs.len();
    if p.step >= total {
        p.playing = false;
        p.draw();
        return;
    }
    let wait = cadence(p.held.duration_ms, total) / p.speed;
    let next = player.clone();
    p.timer = set_timeout_with_handle(
        move || {
            {
                let mut p = next.borrow_mut();
                p.step = (p.step + 1).min(p.held.inputs.len());
                p.draw();
            }
            tick(&next);
        },
        Duration::from_millis(wait as u64),
    )
    .ok();
}

fn player(root: Element) {
    let Some(held) = root.get_attribute("data-odds-player").and_then(|held| serde_json::from_str::<Held>(&held).ok())
    else {
        return;
    };
    let [empty, unrenderable, board, timeline] = held.words.clone();
    let words = Words { empty, unrenderable, board, timeline };
    let state = Rc::new(RefCell::new(Player {
        root: root.clone(),
        held,
        words,
        step: 0,
        playing: false,
        speed: 1.0,
        timer: None,
    }));

    let held = state.clone();
    std::mem::forget(on(&root, "click", move |event: Event| {
        let Some(target) = event.target().and_then(|at| at.dyn_into::<Element>().ok()) else { return };
        if let Ok(Some(button)) = target.closest("[data-speed]") {
            let speed = button.get_attribute("data-speed").map_or(1.0, |speed| dom::parsed(&speed));
            held.borrow_mut().speed = speed;
            let buttons = held.borrow().root.clone();
            for other in dom::all::<Element>(&buttons, "[data-speed]") {
                let chosen = other == button;
                set_attr(&other, "aria-pressed", Some(if chosen { "true" } else { "false" }));
                let look = if chosen {
                    "rounded-full px-2.5 py-1 text-xs font-medium transition-colors bg-site-accent text-site-accent-fg"
                } else {
                    "rounded-full px-2.5 py-1 text-xs font-medium transition-colors text-site-text-muted hover:bg-site-surface-hover"
                };
                other.set_class_name(look);
            }
        } else {
            let Some(act) = dom::act(&event) else { return };
            let mut p = held.borrow_mut();
            let total = p.held.inputs.len();
            match act.as_str() {
                "restart" => (p.playing, p.step) = (false, 0),
                "end" => (p.playing, p.step) = (false, total),
                "play" => {
                    if p.step >= total {
                        p.step = 0;
                    }
                    p.playing = !p.playing;
                }
                _ => return,
            }
            p.draw();
        }
        tick(&held);
    }));

    let held = state;
    std::mem::forget(on(&root, "input", move |event: Event| {
        let Some(range) = event.target().and_then(|at| at.dyn_into::<HtmlInputElement>().ok()) else { return };
        {
            let mut p = held.borrow_mut();
            p.playing = false;
            p.step = range.value().parse().unwrap_or(0);
            p.draw();
        }
        tick(&held);
    }));
}

/// The switch and the two labels, as the replay now is.
fn shown(root: &Element, public: bool) {
    let Some(switch) = dom::find::<Element>(root, "[data-slot=switch]") else { return };
    set_attr(&switch, "aria-checked", Some(if public { "true" } else { "false" }));
    let classes = switch.class_list();
    // One ground at a time, as `cn` leaves it: with both, the off one wins.
    for class in ["bg-site-accent", "in-[.site-shell]:bg-site-text"] {
        let _ = classes.toggle_with_force(class, public);
    }
    let _ = classes.toggle_with_force("bg-site-border", !public);
    if let Some(Ok(thumb)) = switch.first_element_child().map(Ok::<_, ()>) {
        let classes = thumb.class_list();
        let _ = classes.toggle_with_force("translate-x-6", public);
        let _ = classes.toggle_with_force("rtl:-translate-x-6", public);
        let _ = classes.toggle_with_force("translate-x-0", !public);
    }
}

fn busy(root: &Element, yes: bool) {
    for button in dom::all::<HtmlButtonElement>(root, "button") {
        if yes {
            if !button.disabled() {
                let _ = button.set_attribute("data-held", "");
                button.set_disabled(true);
            }
        } else if button.has_attribute("data-held") {
            let _ = button.remove_attribute("data-held");
            button.set_disabled(false);
        }
    }
}

/// The buttons' names, with the score in the reader's numbers.
fn named(root: &Element) {
    let t = use_t("replay-library");
    let game = root.get_attribute("data-name").unwrap_or_default();
    let lang = document().document_element().and_then(|html| html.get_attribute("lang")).unwrap_or_default();
    let said = match root.get_attribute("data-score") {
        None => t.with("row-name-unscored", "{{game}}, unscored", &[("game", &game)]).into_owned(),
        Some(score) => {
            let score = String::from(js_sys::Number::from(dom::parsed(&score)).to_locale_string(&lang));
            t.with("row-name", "{{game}}, score {{score}}", &[("game", &game), ("score", &score)]).into_owned()
        }
    };
    let name: &[(&str, &dyn std::fmt::Display)] = &[("name", &said)];
    if let Some(switch) = dom::find::<Element>(root, "[data-slot=switch]") {
        set_attr(&switch, "aria-label", Some(&t.with("visibility-aria", "Public: replay of {{name}}", name)));
    }
    if let Some(delete) = dom::find::<Element>(root, "[data-act=delete]") {
        set_attr(&delete, "aria-label", Some(&t.with("delete-aria", "Delete replay of {{name}}", name)));
    }
}

#[derive(Deserialize)]
struct Changed {
    visibility: String,
}

fn owner(root: Element) {
    named(&root);
    let path = ["/api/replays/", &root.get_attribute("data-odds-owner").unwrap_or_default()].concat();
    let held = root.clone();
    std::mem::forget(on(&root, "click", move |event: Event| {
        let Some(target) = event.target().and_then(|at| at.dyn_into::<Element>().ok()) else { return };
        let Ok(Some(button)) = target.closest("button") else { return };
        let (root, path) = (held.clone(), path.clone());
        if button.get_attribute("data-slot").as_deref() == Some("switch") {
            let public = button.get_attribute("aria-checked").as_deref() != Some("true");
            leptos::task::spawn_local(async move {
                let t = use_t("replay-library");
                busy(&root, true);
                let body = json!({ "visibility": if public { "public" } else { "unlisted" } });
                match api::send::<Changed>("PATCH", &path, &body).await {
                    Ok(changed) => {
                        shown(&root, changed.visibility == "public");
                        toast::success(if public {
                            t.s("made-public", "Replay is now public.")
                        } else {
                            t.s("made-unlisted", "Replay is now unlisted.")
                        });
                    }
                    Err(error) => {
                        toast::error(
                            error
                                .message
                                .unwrap_or_else(|| t.s("visibility-failed", "Could not change the replay.").to_owned()),
                        );
                    }
                }
                busy(&root, false);
            });
        } else {
            leptos::task::spawn_local(async move {
                let t = use_t("replay-library");
                let question = Confirm {
                    title: t.s("delete-title", "Delete this replay?").to_owned(),
                    description: Some(
                        t.s(
                            "delete-description",
                            "The replay is removed for good. Anyone with its link will no longer be able to watch it.",
                        )
                        .to_owned(),
                    ),
                    confirm_label: Some(t.s("delete", "Delete").to_owned()),
                    danger: true,
                    ..Confirm::default()
                };
                let Ok(asked) = lazy::confirm(question).await else { return };
                if !asked.await {
                    return;
                }
                busy(&root, true);
                match api::act::<Value>("DELETE", &path).await {
                    Ok(_) => {
                        toast::success(t.s("deleted", "Replay deleted."));
                        // Long enough to be read before the list takes its place.
                        set_timeout(
                            || {
                                let _ = window().location().assign("/settings/replays");
                            },
                            Duration::from_millis(900),
                        );
                    }
                    Err(error) => {
                        toast::error(
                            error
                                .message
                                .unwrap_or_else(|| t.s("delete-failed", "Could not delete the replay.").to_owned()),
                        );
                        busy(&root, false);
                    }
                }
            });
        }
    }));
}
