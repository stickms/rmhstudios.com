//! The colours of the picked panel, beside it on the preview (`ColorChips.tsx`). A press on one changes it right there:
//! for this panel alone, or, when the colour has a name in the scheme, for all that go by that name.

use std::cell::RefCell;
use std::rc::Rc;

use kit::js::short;
use kit::{Cx, Html, act, html};
use serde::{Deserialize, Serialize};
use tf2_hud::color_vars::{Hop, Section, Slot, Usage, slots, suggested, usage};
use tf2_hud::panel_edit;
use tf2_hud::scene::{Control, Panel, control_of};
use tf2_ui::{Float, icon, icons, t};

use crate::Msg as All;
use crate::core::{Core, Question, SCHEME};
use crate::inspector::{about, props_of};
use crate::picker::{self, For, Picker, swatch};

/// The inspector has the rest.
const MOST: usize = 5;
/// Between the panel and its colours, and between them and the edge of the picture.
const GAP: f64 = 6.0;
const EDGE: f64 = 2.0;

/// Who else has the colours of one chip, by the names it goes through and the page they are counted on.
type Counted = (Vec<Hop>, String, Vec<Usage>);

#[derive(Default)]
pub struct Chips {
    /// The files are read once for a chip that is open, and not with every step of a drag.
    counted: RefCell<Option<Rc<Counted>>>,
}

#[derive(Serialize, Deserialize)]
pub enum Msg {
    /// Gives a panel without one a colour.
    Add,
    /// Asks the assistant for a better one, for this key.
    Ask(String),
}

fn on(msg: Msg) -> String {
    act(&All::Chips(msg))
}

fn id_of(key: &str) -> String {
    ["chip-", key].concat()
}

/// What a colour's key is, in a word or two.
fn label(key: &str) -> String {
    let t = t();
    let small = key.to_lowercase();
    let mut out = String::new();
    if small.starts_with("armed") {
        out.extend([t.s("color-hover", "Hover"), " "]);
    }
    if small.starts_with("depressed") || small.starts_with("selected") {
        out.extend([t.s("color-pressed", "Pressed"), " "]);
    }
    out.push_str(if small.contains("fg") {
        t.s("color-text", "Text")
    } else if small.contains("bg") || small.contains("fill") {
        t.s("color-fill", "Fill")
    } else if small.contains("draw") {
        t.s("color-tint", "Tint")
    } else {
        key
    });
    out
}

/// The key to begin with, by what the panel is.
fn first_key(panel: &Panel) -> &'static str {
    suggested(match control_of(&panel.control) {
        Control::Image => "image",
        Control::Panel => "panel",
        _ => "",
    })
}

/// Below the panel, or above it where there is no room, and always on the picture. How large the colours are only the
/// browser knows, so it does the sums: a hundredth is of their own size.
fn place(panel: &Panel, core: &Core, zoom: f64) -> String {
    let (r, screen) = (panel.rect, core.view.screen());
    let px = |value: f64| [&short(value), "px"].concat();
    let left = (r.x * zoom).max(EDGE);
    let below = (r.y + r.h) * zoom + GAP;
    let above = r.y * zoom - GAP;
    let spare = |n: f64| px(n - EDGE);
    [
        "left:",
        &px(left),
        ";top:",
        &px(below),
        // As far to the left as it stands out, but not past the edge.
        ";transform:translate(max(",
        &px(EDGE - left),
        ",min(0px,",
        &spare(screen.w * zoom - left),
        " - 100%)),max(",
        &px(EDGE - below),
        ",",
        &px(above - below),
        " - 100%,min(0px,(",
        // Any way it stands out below is far enough to go above.
        &spare(screen.h * zoom - below),
        " - 100%)*9999)))",
    ]
    .concat()
}

impl Chips {
    pub fn update(&mut self, msg: Msg, core: &mut Core, cx: &mut Cx<All>) {
        let Some(panel) = core.picked().cloned() else { return };
        match msg {
            Msg::Add => {
                let key = first_key(&panel);
                let scope = core.prefs.block_scope;
                let change = core.desk(|desk| panel_edit::set(desk, &panel, key, "255 255 255 255", scope));
                if core.apply(cx, change) {
                    let open = picker::Msg::Open(For::Key(panel.id, key.to_owned()), id_of(key));
                    cx.later(0.0, All::Picker(open));
                }
            }
            Msg::Ask(key) => {
                let Some(props) = props_of(core, &panel) else { return };
                let blocks = core.blocks();
                let member = tf2_hud::blocks::Member::new(&panel.file, &panel.key_path);
                let block = tf2_hud::blocks::actions::block_of(&blocks, &member).map(|(block, _)| block);
                let prompt = t().with(
                    "color-ai-prompt",
                    "Suggest a better colour for the {{what}} of this panel, one that stays readable.",
                    &[("what", &label(&key).to_lowercase())],
                );
                let about = Some(about(core, &panel, &props, block));
                core.question = Some(Question { prompt: prompt.into_owned(), send: true, about });
                cx.later(0.0, All::Picker(picker::Msg::Close));
            }
        }
    }

    fn counted(&self, core: &Core, slot: &Slot) -> Rc<Counted> {
        let page = &core.tour.page;
        let had = self.counted.borrow().clone();
        if let Some(had) = had.filter(|had| had.0 == slot.hops && had.1 == *page) {
            return had;
        }
        let files = core.page().map(|page| page.files).unwrap_or_default();
        let texts: Vec<Rc<str>> = files.iter().filter_map(|path| core.text(path)).collect();
        let scheme = core.text(SCHEME);
        let count = |hop: &Hop| usage(&hop.name, scheme.as_deref(), texts.iter().map(|text| &**text));
        let all = Rc::new((slot.hops.clone(), page.clone(), slot.hops.iter().map(count).collect()));
        self.counted.replace(Some(Rc::clone(&all)));
        all
    }

    /// Over the canvas: `zoom` is pixels of the page for one of the scene.
    pub fn view(&self, core: &Core, picker: &Picker, zoom: f64) -> Html {
        let t = t();
        let panel = core.picked().filter(|panel| panel.shown && !core.view.play);
        let Some((panel, props)) = panel.and_then(|panel| Some((panel, props_of(core, panel)?))) else {
            return html! {};
        };
        let mut slots = slots(&props, core.scheme());
        slots.truncate(MOST);
        const CHIP: &str = "flex items-center rounded-app-sm px-1.5 py-1 hover:bg-app-surface-hover pointer-coarse:min-h-11 pointer-coarse:min-w-11 ";
        html! {
            div data-key="chips" class="pointer-events-none absolute inset-0 overflow-hidden" {
                div role="toolbar" aria-label=(t.s("color-chips", "Colours of the selected panel")) style=(place(panel, core, zoom))
                    class="pointer-events-auto absolute flex w-max max-w-full flex-wrap items-center gap-1 rounded-app-sm border border-app-border-bright bg-app-bg p-1 text-[11px]" {
                    @for slot in &slots {
                        @let id = id_of(&slot.key);
                        @let is_open = picker.is_open(&id);
                        @let name = label(&slot.key);
                        button type="button" id=(id) data-key=(slot.key) aria-label=(t.with("color-edit", "Change {{what}}", &[("what", &name)]))
                            aria-expanded=(if is_open { "true" } else { "false" }) data-do=(picker::open(For::Key(panel.id.clone(), slot.key.clone()), &id))
                            class={ (CHIP) "gap-1.5 text-app-text " (if is_open { "bg-app-accent-dim" } else { "" }) } {
                            (swatch(slot.rgba, "size-4"))
                            span { (name) }
                            @if let Some(hop) = slot.hops.first() { span class="font-mono text-app-text-dim" { (hop.name) } }
                        }
                    }
                    @if slots.is_empty() {
                        button type="button" data-do=(on(Msg::Add)) class={ (CHIP) "gap-1 text-app-text-muted" } {
                            (icon(icons::PLUS, "size-3.5"))
                            (t.s("color-add", "Add a colour"))
                        }
                    }
                }
            }
            // Beside the picture and not in it, which hides what stands out.
            @for slot in &slots {
                @if picker.is_open(&id_of(&slot.key)) { (self.open(core, picker, panel, slot)) }
            }
        }
    }

    fn open(&self, core: &Core, picker: &Picker, panel: &Panel, slot: &Slot) -> Html {
        let t = t();
        let id = id_of(&slot.key);
        let now = picker.is_for(&id);
        let key = For::Key(panel.id.clone(), slot.key.clone());
        let row = |to: For, name: &str, about: &str| {
            html! {
                label class="flex cursor-pointer items-start gap-2 text-xs pointer-coarse:min-h-11 pointer-coarse:items-center" {
                    input type="radio" name="color-target" class="mt-0.5 accent-app-accent" checked[now == Some(&to)] data-change=(act(&All::Picker(picker::Msg::Aim(to))));
                    span { (name) span class="block text-app-text-dim" { (about) } }
                }
            }
        };
        let close = act(&All::Picker(picker::Msg::Close));
        Float { beside: &id, label: t.s("color-popover", "Change colour"), width: 300, close: &close, class: "max-h-[calc(100dvh-1rem)] overflow-y-auto p-3" }.html(html! {
            p class="mb-2 truncate text-xs text-app-text-muted" { strong class="text-app-text" { (panel.name) } " · " (label(&slot.key)) }
            @if let Some(first) = slot.hops.first() {
                @let counted = self.counted(core, slot);
                fieldset class="mb-3 space-y-1" {
                    legend class="sr-only" { (t.s("color-changes", "What to change")) }
                    (row(key, t.s("color-this-element", "This element only"), &t.with("color-this-element-hint", "Choosing a number detaches it from {{name}}.", &[("name", &first.name)])))
                    @for (hop, usage) in slot.hops.iter().zip(&counted.2) {
                        @let to = if hop.section == Section::Base { For::Base(hop.name.clone()) } else { For::Color(hop.name.clone()) };
                        @let others = usage.panels + usage.scheme;
                        @let about = if others == 0 {
                            t.s("color-used-none", "Nothing else on this page uses it.").to_owned()
                        } else {
                            t.count("color-used", "Also used by {{count}} other place on this page and in the scheme.", "Also used by {{count}} other places on this page and in the scheme.", others as i64).to_string()
                        };
                        (row(to, &t.with("color-everywhere", "{{name}}, everywhere", &[("name", &hop.name)]), &about))
                    }
                }
            }
            // Another aim is another colour, and its picker begins afresh.
            div data-key=(now.map(act).unwrap_or_default()) { (picker.body(core, &id)) }
            button type="button" data-do=(on(Msg::Ask(slot.key.clone())))
                class="mt-3 flex w-full items-center gap-1.5 rounded-app-sm px-1.5 py-1 text-start text-xs text-app-accent-text hover:bg-app-surface-hover pointer-coarse:min-h-11" {
                (icon(icons::SPARKLES, "size-3.5"))
                (t.s("color-ai", "Suggest a colour with the assistant"))
            }
        })
    }
}
