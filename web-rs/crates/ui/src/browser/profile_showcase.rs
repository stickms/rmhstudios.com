//! The showcase's editor (`ProfileShowcase.tsx`): add, order, pick, remove and set up the blocks, then save.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use leptos::prelude::*;
use leptos::task::spawn_local;
use serde::Deserialize;
use serde_json::{Value, json};
use wasm_bindgen::JsCast;
use web_sys::Element;

use super::api;
use super::profile::Person;
use crate::i18n::use_t;
use crate::icons::{Icon, icon};
use crate::islands::dialog::{Dialog, Look};
use crate::islands::toast;
use crate::ui::history::{switch_class, thumb_class};
use crate::ui::{Size, Variant};

const LOOK: &str = "surface-overlay fixed z-50 flex flex-col inset-x-0 bottom-0 max-h-[85dvh] w-dvw overflow-y-auto \
    text-site-text p-4 md:inset-auto md:left-1/2 md:top-1/2 md:w-full md:max-w-lg md:-translate-x-1/2 \
    md:-translate-y-1/2 md:rounded-site pass-blocks";
const MAX_MODULES: usize = 12;
const ABOUT_MAX: usize = 600;
const MADE: [&str; 6] = ["connections", "lights-out", "deck", "chart", "build", "deadlock-build"];
const KINDS: [&str; 12] = [
    "about",
    "stats",
    "status",
    "wishlist",
    "slice-it",
    "top-four",
    "now",
    "stamps",
    "webrings",
    "endorsements",
    "counter",
    "made",
];

fn words(key: &str, english: &'static str) -> &'static str {
    use_t("c-profile-modules").s(key, english)
}

fn name(kind: &str) -> &'static str {
    match kind {
        "about" => words("module-about", "About"),
        "stats" => words("module-stats", "Stats"),
        "status" => words("module-status", "Status"),
        "wishlist" => words("module-wishlist", "Wishlist"),
        "slice-it" => words("module-slice-it", "Slice It!"),
        "top-four" => words("module-top-four", "Top four"),
        "now" => words("module-now", "Now"),
        "stamps" => words("module-stamps", "Stamp wall"),
        "webrings" => words("module-webrings", "Webrings"),
        "endorsements" => words("module-endorsements", "Skills"),
        "counter" => words("module-counter", "Visitor counter"),
        _ => words("module-made", "Made here"),
    }
}

fn made_name(kind: &str) -> &'static str {
    let t = use_t("profile-made");
    match kind {
        "connections" => t.s("kind-connections", "Connections grid"),
        "lights-out" => t.s("kind-lights-out", "Lights Out board"),
        "deck" => t.s("kind-deck", "Deck"),
        "chart" => t.s("kind-chart", "Slice It chart"),
        "build" => t.s("kind-build", "Build"),
        _ => t.s("kind-deadlock-build", "Deadlock build"),
    }
}

/// The blocks in order, what is set in them and which are picked.
#[derive(Clone, Copy)]
struct Blocks {
    order: RwSignal<Vec<&'static str>>,
    /// A block's own settings as they came, kept for those this editor does not set (the top four's picks).
    configs: StoredValue<HashMap<&'static str, Value>>,
    about: RwSignal<String>,
    made: RwSignal<Vec<&'static str>>,
    picked: RwSignal<Vec<&'static str>>,
    anchor: StoredValue<Option<&'static str>>,
    saving: RwSignal<bool>,
}

impl Blocks {
    fn modules(self) -> Vec<Value> {
        self.order
            .get_untracked()
            .into_iter()
            .map(|kind| {
                let config = match kind {
                    "about" => json!({ "text": self.about.get_untracked() }),
                    "made" => json!({ "kinds": self.made.get_untracked() }),
                    _ => self.configs.with_value(|c| c.get(kind).cloned()).unwrap_or_else(|| {
                        // The top four needs its list, even an empty one.
                        if kind == "top-four" { json!({ "items": [] }) } else { json!({}) }
                    }),
                };
                json!({ "kind": kind, "config": config })
            })
            .collect()
    }

    fn move_to(self, kind: &'static str, to: usize) {
        self.order.update(|order| {
            let Some(from) = order.iter().position(|k| *k == kind) else { return };
            if to < order.len() && to != from {
                let moved = order.remove(from);
                order.insert(to, moved);
            }
        });
    }

    fn remove(self, kinds: &[&str]) {
        self.order.update(|order| order.retain(|k| !kinds.contains(k)));
        self.picked.update(|picked| picked.retain(|k| !kinds.contains(k)));
    }

    /// A press or a key on a row: alone, one more, or the run from the last one (`useMultiSelect`).
    fn select(self, kind: &'static str, toggle: bool, range: bool) {
        let order = self.order.get_untracked();
        let at = |k: &str| order.iter().position(|o| *o == k);
        let from = self.anchor.get_value().and_then(at);
        match (range, from, at(kind)) {
            (true, Some(from), Some(to)) => self.picked.set(order[from.min(to)..=from.max(to)].to_vec()),
            _ => {
                self.anchor.set_value(Some(kind));
                self.picked.update(|picked| {
                    if range || !toggle {
                        *picked = vec![kind];
                    } else if picked.contains(&kind) {
                        picked.retain(|k| *k != kind);
                    } else {
                        picked.push(kind);
                    }
                });
            }
        }
    }
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Module {
    kind: String,
    config: Value,
}

#[derive(Deserialize)]
struct Saved {
    #[serde(default)]
    modules: Vec<Module>,
}

pub fn open(person: Person) {
    if document().query_selector(".pass-blocks").ok().flatten().is_some() {
        return;
    }
    spawn_local(async move {
        let path = ["/api/profile/", &person.id].concat();
        match api::get::<Saved>(&path).await {
            Ok(saved) => show(person, saved.modules),
            Err(error) => super::post_menu::refused(&error, words("error", "Couldn't save your showcase")),
        }
    });
}

fn show(person: Person, modules: Vec<Module>) {
    let known = |kind: &str| KINDS.into_iter().find(|k| *k == kind);
    let owner = leptos::reactive::owner::Owner::new();
    let blocks = owner.with(|| {
        let mut order = Vec::new();
        let mut configs = HashMap::new();
        let (mut about, mut made) = (String::new(), MADE.to_vec());
        for module in modules {
            let Some(kind) = known(&module.kind) else { continue };
            order.push(kind);
            if kind == "about" {
                about = module.config["text"].as_str().unwrap_or_default().to_owned();
            }
            if kind == "made"
                && let Some(kinds) = module.config["kinds"].as_array()
            {
                made = MADE.into_iter().filter(|m| kinds.iter().any(|k| k == m)).collect();
            }
            configs.insert(kind, module.config);
        }
        Blocks {
            order: RwSignal::new(order),
            configs: StoredValue::new(configs),
            about: RwSignal::new(about),
            made: RwSignal::new(made),
            picked: RwSignal::new(Vec::new()),
            anchor: StoredValue::new(None),
            saving: RwSignal::new(false),
        }
    });
    let held: Rc<RefCell<Option<Dialog>>> = Rc::default();
    let (dialog, person) = owner.with(|| (StoredValue::new_local(held.clone()), StoredValue::new_local(person)));
    let look = Look { described: false, ..Look::new(LOOK) };
    let Some(open) = Dialog::view(look, move || editor(blocks, person, dialog), || {}) else { return };
    super::profile_edit::named(&open);
    // A save under way holds it open: it reads the blocks when the answer comes.
    open.guard(move || !blocks.saving.get_untracked());
    let closed = held.clone();
    open.on_closed(move || {
        closed.borrow_mut().take();
        owner.cleanup();
    });
    *held.borrow_mut() = Some(open);
}

type Held<T> = StoredValue<T, LocalStorage>;

fn save(blocks: Blocks, person: Held<Person>, dialog: Held<Rc<RefCell<Option<Dialog>>>>) {
    blocks.saving.set(true);
    spawn_local(async move {
        let modules = blocks.modules();
        let body = json!({ "modules": modules });
        match api::send::<serde::de::IgnoredAny>("PUT", "/api/profile/layout", &body).await {
            Ok(_) => {
                // The page's showcase is told what it now holds, and asks for it.
                let person = person.get_value();
                if let Ok(Some(show)) = person.page.query_selector("[data-showcase]") {
                    let kinds: Vec<&str> = blocks
                        .order
                        .get_untracked()
                        .into_iter()
                        .filter(|k| !matches!(*k, "about" | "stats" | "status" | "top-four"))
                        .collect();
                    let made = blocks.made.get_untracked();
                    let _ = show.set_attribute("data-showcase", &kinds.join(","));
                    let said = if made.is_empty() { "none".into() } else { made.join(",") };
                    if made.len() < MADE.len() {
                        let _ = show.set_attribute("data-made", &said);
                    } else {
                        let _ = show.remove_attribute("data-made");
                    }
                }
                super::profile_show::load(&person);
                toast::success(words("saved", "Showcase saved"));
                if let Some(open) = dialog.get_value().borrow().clone() {
                    open.close();
                }
            }
            Err(_) => {
                toast::error(words("error", "Couldn't save your showcase"));
                blocks.saving.set(false);
            }
        }
    });
}

/// The row under the pointer while one is dragged.
fn over(event: &web_sys::PointerEvent) -> Option<usize> {
    let hit = document().element_from_point(event.client_x() as f32, event.client_y() as f32)?;
    let row: Element = hit.closest("[data-at]").ok().flatten()?;
    row.get_attribute("data-at")?.parse().ok()
}

fn row(blocks: Blocks, kind: &'static str) -> impl IntoView {
    let at = move || blocks.order.with(|o| o.iter().position(|k| *k == kind).unwrap_or(0));
    let on = move || blocks.picked.with(|p| p.contains(&kind));
    let t = use_t("c-ui");
    let moving = move |key: &str, english: &'static str| {
        t.with(key, english, &[("name", &[" ", name(kind)].concat())]).into_owned()
    };
    let dragging = StoredValue::new(false);
    view! {
        <li data-at=move || at().to_string()>
            <span
                class="pass-blocks__grip"
                aria-hidden="true"
                data-gesture=""
                on:pointerdown=move |event: web_sys::PointerEvent| {
                    event.prevent_default();
                    if let Some(grip) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) {
                        let _ = grip.set_pointer_capture(event.pointer_id());
                    }
                    dragging.set_value(true);
                }
                on:pointermove=move |event: web_sys::PointerEvent| {
                    if dragging.get_value()
                        && let Some(to) = over(&event)
                    {
                        blocks.move_to(kind, to);
                    }
                }
                on:pointerup=move |_| dragging.set_value(false)
                on:pointercancel=move |_| dragging.set_value(false)
            >
                {icon(Icon::GripVertical, "")}
            </span>
            <button
                type="button"
                class="pass-blocks__name"
                aria-pressed=move || on().to_string()
                on:click=move |event: web_sys::MouseEvent| {
                    blocks.select(kind, event.ctrl_key() || event.meta_key(), event.shift_key());
                }
                on:keydown=move |event: web_sys::KeyboardEvent| {
                    let order = blocks.order.get_untracked();
                    let held = event.ctrl_key() || event.meta_key();
                    match event.key().as_str() {
                        "a" | "A" if held => blocks.picked.set(order),
                        " " => blocks.select(kind, true, event.shift_key()),
                        "Enter" => blocks.select(kind, held, event.shift_key()),
                        key @ ("ArrowDown" | "ArrowUp") if event.shift_key() => {
                            // The run goes on from where it now ends.
                            let picked = blocks.picked.get_untracked();
                            let anchor = blocks.anchor.get_value().unwrap_or(kind);
                            let from = order.iter().position(|k| *k == anchor).unwrap_or(0);
                            let ends: Vec<usize> = order
                                .iter()
                                .enumerate()
                                .filter(|(_, k)| picked.contains(k))
                                .map(|(i, _)| i)
                                .collect();
                            let end = ends.iter().copied().max_by_key(|i| i.abs_diff(from)).unwrap_or(at());
                            let end = if key == "ArrowDown" { (end + 1).min(order.len() - 1) } else { end.saturating_sub(1) };
                            blocks.anchor.set_value(Some(anchor));
                            blocks.select(order[end], false, true);
                        }
                        _ => return,
                    }
                    event.prevent_default();
                }
            >
                <span class="pass-blocks__box" aria-hidden="true">{move || on().then(|| icon(Icon::Check, ""))}</span>
                <span>{name(kind)}</span>
            </button>
            <button
                type="button"
                class="pass-chip"
                disabled=move || at() == 0
                aria-label=moving("move-up", "Move up{{name}}")
                title=moving("move-up", "Move up{{name}}")
                on:click=move |_| blocks.move_to(kind, at().saturating_sub(1))
            >
                {icon(Icon::ChevronUp, "")}
            </button>
            <button
                type="button"
                class="pass-chip"
                disabled=move || { at() + 1 >= blocks.order.with(Vec::len) }
                aria-label=moving("move-down", "Move down{{name}}")
                title=moving("move-down", "Move down{{name}}")
                on:click=move |_| blocks.move_to(kind, at() + 1)
            >
                {icon(Icon::ChevronDown, "")}
            </button>
            <button
                type="button"
                class="pass-chip"
                aria-label=words("remove", "Remove")
                title=words("remove", "Remove")
                on:click=move |_| blocks.remove(&[kind])
            >
                {icon(Icon::Trash2, "")}
            </button>
        </li>
    }
}

fn editor(blocks: Blocks, person: Held<Person>, dialog: Held<Rc<RefCell<Option<Dialog>>>>) -> impl IntoView {
    let ui = use_t("c-ui");
    let count = move || blocks.picked.with(Vec::len);
    let has = move |kind: &str| blocks.order.with(|o| o.contains(&kind));
    let selected = move || {
        let n = count();
        ui.count("selection-count", "{{count}} selected", "{{count}} selected", n).replace("{{count}}", &n.to_string())
    };
    view! {
        <h2 data-dialog-title class="t-heading">{words("edit-showcase", "Edit showcase")}</h2>
        <p class="t-meta pass-blocks__empty" hidden=move || !blocks.order.with(Vec::is_empty)>
            {words("empty-editor", "Add blocks to build your showcase.")}
        </p>
        <ul class="pass-blocks__list">
            <For each=move || blocks.order.get() key=|kind| *kind let:kind>
                {row(blocks, kind)}
            </For>
        </ul>
        <div
            class="pass-blocks__bar"
            role="toolbar"
            aria-label=ui.s("selection-actions", "Selection actions")
            hidden=move || count() == 0
        >
            <span aria-live="polite">{selected}</span>
            <button
                type="button"
                data-slot="button" data-variant="ghost" class=Variant::Ghost.class(Size::Sm)
                hidden=move || count() == blocks.order.with(Vec::len)
                on:click=move |_| blocks.picked.set(blocks.order.get_untracked())
            >
                {ui.s("select-all", "Select all")}
            </button>
            <button
                type="button"
                data-slot="button" data-variant="danger" class=Variant::Danger.class(Size::Sm)
                on:click=move |_| blocks.remove(&blocks.picked.get_untracked())
            >
                {icon(Icon::Trash2, "")}
                {words("remove-selected", "Remove selected")}
            </button>
            <button type="button" class="pass-chip" aria-label=ui.s("clear-selection", "Clear selection") on:click=move |_| blocks.picked.set(Vec::new())>
                {icon(Icon::X, "")}
            </button>
        </div>
        <Show when=move || has("about")>
            <textarea
                data-slot="textarea"
                class="pass-field"
                dir="auto"
                rows="3"
                maxlength=ABOUT_MAX.to_string()
                placeholder=words("about-placeholder", "A few words about you…")
                aria-label=words("module-about", "About")
                prop:value=move || blocks.about.get()
                on:input=move |event| blocks.about.set(event_target_value(&event))
            ></textarea>
        </Show>
        <Show when=move || has("made")>
            {move || {
                let heading = use_t("profile-made").s("settings-heading", "Show in Made here");
                view! {
                    <div role="group" aria-label=heading>
                        <p class="t-label">{heading}</p>
                        <ul>
                            {MADE
                                .into_iter()
                                .map(|kind| {
                                    let on = move || blocks.made.with(|m| m.contains(&kind));
                                    view! {
                                        <li class="pass-switch">
                                            <span>{made_name(kind)}</span>
                                            <button
                                                type="button"
                                                role="switch"
                                                data-slot="switch"
                                                aria-label=made_name(kind)
                                                aria-checked=move || on().to_string()
                                                class=move || switch_class(on())
                                                on:click=move |_| {
                                                    let now = !on();
                                                    blocks.made.update(|made| {
                                                        *made = MADE
                                                            .into_iter()
                                                            .filter(|m| if *m == kind { now } else { made.contains(m) })
                                                            .collect();
                                                    });
                                                }
                                            >
                                                <span aria-hidden="true" class=move || thumb_class(on())></span>
                                            </button>
                                        </li>
                                    }
                                })
                                .collect_view()}
                        </ul>
                    </div>
                }
            }}
        </Show>
        <div class="pass-row-acts" hidden=move || { blocks.order.with(Vec::len) >= MAX_MODULES }>
            {KINDS
                .into_iter()
                .map(|kind| {
                    view! {
                        <button
                            type="button"
                            data-slot="button" data-variant="default" class=Variant::Default.class(Size::Sm)
                            hidden=move || has(kind)
                            on:click=move |_| {
                                if blocks.order.with_untracked(Vec::len) < MAX_MODULES {
                                    blocks.order.update(|order| order.push(kind));
                                }
                            }
                        >
                            {icon(Icon::Plus, "")}
                            {name(kind)}
                        </button>
                    }
                })
                .collect_view()}
        </div>
        <button
            type="button"
            data-slot="button" data-variant="primary" class=Variant::Primary.class(Size::Default)
            disabled=move || blocks.saving.get()
            on:click=move |_| save(blocks, person, dialog)
        >
            {words("save", "Save")}
        </button>
    }
}
