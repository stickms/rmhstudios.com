//! The settings of the panel that is picked (`Inspector.tsx`), and the control for one setting (`PropControl.tsx`), which
//! the blocks use too. Every control writes the panel's file, so that the text and the preview say the same.

mod thumb;

use std::borrow::Cow;

use kit::js::{round, short};
use kit::{Cx, Html, act, html};
use serde::{Deserialize, Serialize};
use tf2_hud::blocks::actions::{block_of, follow};
use tf2_hud::blocks::{Block, Member, is_sharable};
use tf2_hud::completions::WORDS;
use tf2_hud::js::{Named, same};
use tf2_hud::kv;
use tf2_hud::layout::Pin;
use tf2_hud::props::Props;
use tf2_hud::scene::{HUD_LAYOUT_FILE, Panel, TEXT_KEYS, label_text, read_cached};
use tf2_hud::scheme::{Meaning, explain};
use tf2_hud::view::{BlockScope, Tab};
use tf2_hud::{ai, gate};
use tf2_ui::{Btn, Choice, FIELD, Hue, IconBtn, Select, empty_note, icon, icons, panel_head, pill, t, tick};

use crate::Msg as All;
use crate::blocks;
use crate::core::{Core, Question, Side};
use crate::picker::{self, For, Picker, border_swatch, color_field, font_field, names};

const LAYOUT: [&str; 5] = ["xpos", "ypos", "wide", "tall", "zpos"];
const FLAGS: [&str; 2] = ["visible", "enabled"];
const TEXT: [&str; 7] = ["labelText", "font", "textAlignment", "wrap", "centerwrap", "textinsetx", "textinsety"];
const LOOK: [&str; 5] = ["fgcolor", "fgcolor_override", "bgcolor_override", "border", "PaintBackgroundType"];
const IMAGE: [&str; 4] = ["image", "scaleImage", "drawcolor", "fillcolor"];

/// How a setting is edited, which its name says.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Flag,
    Font,
    Align,
    Border,
    Color,
    /// `PaintBackgroundType`.
    Fill,
    Text,
}

pub fn kind_of(key: &str) -> Kind {
    let key = key.to_lowercase();
    match key.as_str() {
        "visible" | "enabled" | "wrap" | "centerwrap" | "scaleimage" => Kind::Flag,
        "font" => Kind::Font,
        "textalignment" => Kind::Align,
        "border" => Kind::Border,
        "paintbackgroundtype" => Kind::Fill,
        _ if key.contains("color") => Kind::Color,
        _ => Kind::Text,
    }
}

fn is_known(key: &str) -> bool {
    let known = [&LAYOUT[..], &FLAGS, &TEXT, &LOOK, &IMAGE, &["ControlName", "fieldName"]];
    known.into_iter().flatten().any(|one| same(one, key))
}

fn side_of(key: &str) -> Option<Side> {
    Some(match key {
        "xpos" => Side::X,
        "ypos" => Side::Y,
        "wide" => Side::Wide,
        "tall" => Side::Tall,
        _ => return None,
    })
}

/// What a panel's file says of it, on the platform and in the layout that is looked at.
pub fn props_of(core: &Core, panel: &Panel) -> Option<Props> {
    let text = core.text(&panel.file)?;
    let doc = read_cached(Cow::Borrowed(&text));
    Some(Props::of(doc.at(&panel.key_path)?, core.reading()))
}

/// What the assistant is told of a panel.
pub fn about(core: &Core, panel: &Panel, props: &Props, block: Option<&Block>) -> ai::Context {
    let about = ai::About {
        name: &panel.name,
        control: &panel.control,
        file: &panel.file,
        key_path: &panel.key_path,
        props,
        block: block.map(|block| (block.name.as_str(), block.members.len())),
    };
    ai::panel_context(&about, core.scheme())
}

/// A select of what a value can be. `all`, each with its words, is only asked for when it is open.
fn select(
    core: &Core,
    what: &For,
    id: &str,
    label: &str,
    value: &str,
    shown: &str,
    all: impl FnOnce() -> Vec<(String, String)>,
) -> Html {
    let pick = |value: &str| act(&All::Picker(picker::Msg::Choose(what.clone(), value.to_owned())));
    let open = core.menu.as_deref() == Some(id);
    let all = if open { all() } else { vec![(value.to_owned(), shown.to_owned())] };
    let choices =
        all.iter().map(|(one, label)| Choice { label, pick: pick(one), on: one == value, group: "" }).collect();
    Select {
        id,
        label,
        open,
        toggle: act(&All::Menu(id.to_owned())),
        close: act(&All::Close),
        choices,
        class: "h-8 w-full",
        off: false,
    }
    .html()
}

fn words(all: &[&str]) -> Vec<(String, String)> {
    all.iter().map(|word| ((*word).to_owned(), (*word).to_owned())).collect()
}

/// The control for the setting `what`, which has this value. `side` is the measure the preview shows while its field is
/// looked at.
pub fn control(core: &Core, picker: &Picker, what: &For, id: &str, key: &str, value: &str, side: Option<Side>) -> Html {
    let t = t();
    match kind_of(key) {
        Kind::Flag => {
            tick(key, !matches!(value, "" | "0"), &act(&All::Picker(picker::Msg::Tick(what.clone(), "$value".into()))))
        }
        Kind::Font => font_field(core, picker, what, id, key, value),
        Kind::Color => color_field(core, picker, what, id, key, value),
        Kind::Align => {
            let value = if value.is_empty() { "west" } else { value };
            let all = || WORDS.alignments.iter().map(|word| (word.0.to_owned(), word.0.to_owned())).collect();
            select(core, what, id, key, value, value, all)
        }
        Kind::Fill => {
            let all = [t.s("bg-none", "0 — none"), t.s("bg-filled", "1 — filled"), t.s("bg-rounded", "2 — rounded")];
            let value = if value.is_empty() { "0" } else { value };
            let shown = value.parse().ok().and_then(|at: usize| all.get(at)).copied().unwrap_or(value);
            let all = || all.iter().enumerate().map(|(at, label)| (at.to_string(), (*label).to_owned())).collect();
            select(core, what, id, key, value, shown, all)
        }
        Kind::Border => {
            let scheme = core.scheme();
            let is = scheme.border(Some(value));
            let value = value.to_lowercase();
            let none = t.s("none", "(none)");
            let shown = match &is {
                _ if value.is_empty() => none.to_owned(),
                Some(_) => value.clone(),
                None => [&value, " ⚠"].concat(),
            };
            let all = || {
                let mut all = vec![(String::new(), none.to_owned())];
                if is.is_none() && !value.is_empty() {
                    all.push((value.clone(), shown.clone()));
                }
                all.extend(names(scheme).borders().iter().map(|name| (name.clone(), name.clone())));
                all
            };
            html! {
                div class="min-w-0 space-y-1" {
                    (select(core, what, id, key, &value, &shown, all))
                    @if let Some(border) = is { (border_swatch(scheme, border)) }
                }
            }
        }
        Kind::Text => {
            let mono = if side.is_some() { "h-8 w-full font-mono" } else { "h-8 w-full" };
            html! {
                input id=(id) value=(value) spellcheck="false" autocomplete="off" aria-label=(key) data-input=(picker::put(what)) placeholder=[LAYOUT.contains(&key).then_some("0")]
                    data-looks=[side.map(|side| on(Msg::Looks(side)))] data-unlooks=[side.map(|_| on(Msg::Unlooks))] class={ (FIELD) (mono) };
            }
        }
    }
}

/// `120 units from the bottom edge → 270 px from the top`.
fn explained(side: Side, value: &str, scale: f64, parent: f64, pin: Option<&Pin>) -> String {
    let t = t();
    let size = matches!(side, Side::Wide | Side::Tall);
    let across = matches!(side, Side::X | Side::Wide);
    let (meaning, number, px) = explain(size, Some(value), scale, parent, pin.is_some());
    let units = if number.fract() == 0.0 {
        t.count("dim-units", "{{count}} unit", "{{count}} units", number as i64).into_owned()
    } else {
        t.with("dim-units_other", "{{count}} units", &[("count", &short(number))]).into_owned()
    };
    let px = px.map(short).unwrap_or_default();
    let (key, english) = match (meaning, across) {
        (Meaning::Fill, true) => ("dim-fill-wide", "parent width − {{units}} → {{px}} px"),
        (Meaning::Fill, false) => ("dim-fill-tall", "parent height − {{units}} → {{px}} px"),
        (Meaning::Size, _) => ("dim-size", "{{units}} → {{px}} px"),
        (Meaning::Pinned, _) => ("dim-pinned", "{{units}} offset from “{{name}}” (pinned)"),
        (Meaning::FromEnd, true) => ("dim-end-x", "{{units}} from the right edge → {{px}} px from the left"),
        (Meaning::FromEnd, false) => ("dim-end-y", "{{units}} from the bottom edge → {{px}} px from the top"),
        (Meaning::FromCenter, true) => ("dim-center-x", "{{units}} from the centre → {{px}} px from the left"),
        (Meaning::FromCenter, false) => ("dim-center-y", "{{units}} from the centre → {{px}} px from the top"),
        (Meaning::FromStart, true) => ("dim-start-x", "{{units}} from the left edge → {{px}} px"),
        (Meaning::FromStart, false) => ("dim-start-y", "{{units}} from the top edge → {{px}} px"),
    };
    let name = pin.map_or("", |pin| &pin.sibling);
    t.with(key, english, &[("units", &units), ("px", &px), ("name", &name)]).into_owned()
}

#[derive(Default)]
pub struct Inspector {
    /// The key to be added.
    adding: String,
    thumb: thumb::Thumb,
}

#[derive(Serialize, Deserialize)]
pub enum Msg {
    /// Shows or hides the panel, whatever its file says.
    Force(bool),
    Ask,
    Code,
    /// A key that has no control of its own.
    Other(String, String),
    Remove(String),
    Adding(String),
    Add,
    /// The number that the preview shows the measure of.
    Looks(Side),
    Unlooks,
    /// The panel follows its block again in a key.
    Follow(String),
    Scope(BlockScope),
}

fn on(msg: Msg) -> String {
    act(&All::Inspector(msg))
}

fn member(panel: &Panel) -> Member {
    Member::new(&panel.file, &panel.key_path)
}

impl Inspector {
    pub fn update(&mut self, msg: Msg, core: &mut Core, cx: &mut Cx<All>) {
        match msg {
            Msg::Adding(key) => (self.adding, core.menu) = (key, None),
            Msg::Unlooks => core.measured = None,
            Msg::Scope(scope) => {
                core.menu = None;
                core.prefer(cx, |prefs| prefs.block_scope = scope);
            }
            msg => {
                if let Some(panel) = core.picked().cloned() {
                    self.edit(msg, &panel, core, cx);
                }
            }
        }
    }

    fn edit(&mut self, msg: Msg, panel: &Panel, core: &mut Core, cx: &mut Cx<All>) {
        let path = |key: &str| panel.key_path.iter().cloned().chain([key.to_owned()]).collect::<Vec<_>>();
        let write = |core: &mut Core, cx: &mut Cx<All>, key: &str, value: &str, env| {
            if let Some(text) = core.text(&panel.file) {
                let text = kv::set(&text, &path(key), value, env);
                core.write(cx, &panel.file, &text, Some(&["inspect:", &panel.id, ":", key].concat()));
            }
        };
        match msg {
            Msg::Force(shown) => core.force(&panel.id, shown),
            Msg::Looks(side) => core.measured = Some((panel.id.clone(), side)),
            Msg::Code => {
                core.jump(cx, &panel.file, panel.source.start);
                core.prefer(cx, |prefs| (prefs.right_tab, prefs.right_open) = (Tab::Code, true));
            }
            Msg::Ask => {
                let Some(props) = props_of(core, panel) else { return };
                let blocks = core.blocks();
                let block = block_of(&blocks, &member(panel)).map(|(block, _)| block);
                let about = Some(about(core, panel, &props, block));
                core.question = Some(Question { prompt: String::new(), send: false, about });
            }
            Msg::Other(key, value) => {
                let env = Some(core.reading().env);
                write(core, cx, &key, &value, env);
            }
            Msg::Remove(key) => {
                if let Some(text) = core.text(&panel.file) {
                    let text = kv::remove(&text, &path(&key), Some(core.reading().env));
                    core.write(cx, &panel.file, &text, None);
                }
            }
            Msg::Add => {
                let key = std::mem::take(&mut self.adding);
                if !key.is_empty() {
                    let value = if kind_of(&key) == Kind::Flag { "1" } else { "" };
                    write(core, cx, &key, value, None);
                }
            }
            Msg::Follow(key) => {
                let blocks = core.blocks();
                let found = block_of(&blocks, &member(panel));
                let change = found.and_then(|(block, member)| core.desk(|desk| follow(desk, &block.id, member, &key)));
                core.apply(cx, change);
            }
            Msg::Adding(_) | Msg::Unlooks | Msg::Scope(_) => {}
        }
    }

    /// After every message: the picture that is named has to be fetched and read.
    pub fn follow(&mut self, core: &mut Core, cx: &mut Cx<All>) {
        let name = (core.prefs.right_tab == Tab::Inspector).then(|| core.picked()).flatten();
        let name = name.and_then(|panel| props_of(core, panel)?.get("image").map(str::to_owned));
        self.thumb.follow(name.as_deref().unwrap_or_default(), core, cx);
    }

    pub fn view(&self, core: &Core, picker: &Picker) -> Html {
        let t = t();
        let found = core.picked().and_then(|panel| {
            let text = core.text(&panel.file)?;
            let doc = read_cached(Cow::Borrowed(&text));
            // What has no control of its own, each as often as it is there.
            let others = doc.at(&panel.key_path)?.live(core.reading().env).filter(|child| !is_known(child.key()));
            let others: Vec<_> =
                others.filter_map(|child| Some((child.key().to_owned(), child.value()?.to_owned()))).collect();
            Some((panel, props_of(core, panel)?, others))
        });
        let Some((panel, props, others)) = found else {
            return html! {
                div class="flex h-full min-h-0 flex-col" {
                    (panel_head(t.s("inspector", "Inspector"), html! {}))
                    (empty_note(t.s("inspector-empty", "Click a panel in the preview, or pick one from the outline, to edit its properties.")))
                }
            };
        };
        let blocks = core.blocks();
        let block = block_of(&blocks, &member(panel));
        let shown = panel.shown && !core.hidden.contains(&panel.id);
        let look =
            if shown { t.s("hide-in-preview", "Hide in preview") } else { t.s("show-in-preview", "Show in preview") };
        let rect = panel.rect;
        let size = [rect.w, rect.h, rect.x, rect.y].map(|n| round(n).to_string());
        let sheet = Sheet { inspector: self, core, picker, panel, props: &props, block, vars: gate::vars(&core.state) };
        html! {
            div class="flex h-full min-h-0 flex-col" {
                (panel_head(&panel.name, html! {
                    (IconBtn { icon: Some(if shown { icons::EYE } else { icons::EYE_OFF }), label: look, press: on(Msg::Force(!shown)), ..IconBtn::default() }.html())
                    (IconBtn { icon: Some(icons::SPARKLES), label: t.s("ask-ai-panel", "Ask the assistant about this panel"), press: on(Msg::Ask), ..IconBtn::default() }.html())
                    (IconBtn { icon: Some(icons::CODE_2), label: t.s("show-in-code", "Show in code"), press: on(Msg::Code), ..IconBtn::default() }.html())
                }))
                div data-key=(panel.id) class="min-h-0 flex-1 space-y-1 overflow-y-auto px-3 pb-4" {
                    div class="flex flex-wrap items-center gap-1.5 pt-2" {
                        (pill(Hue::Accent, &panel.control))
                        @if panel.is_frame { (pill(Hue::Neutral, t.s("frame", "frame"))) }
                        @if panel.file == HUD_LAYOUT_FILE { (pill(Hue::Info, t.s("from-hudlayout", "positioned by hudlayout.res"))) }
                        @if !panel.visible { (pill(Hue::Warning, t.s("hidden", "hidden"))) }
                        span class="truncate font-mono text-[11px] text-app-text-dim" { (panel.file.replacen("resource/", "", 1)) }
                    }
                    (blocks::bar(core, panel, block))
                    p class="text-[11px] text-app-text-dim" {
                        (t.with("panel-size", "{{w}}×{{h}} px at ({{x}}, {{y}})", &[("w", &size[0]), ("h", &size[1]), ("x", &size[2]), ("y", &size[3])]))
                    }
                    (sheet.section("layout", t.s("layout", "Layout"), &LAYOUT))
                    (sheet.section("flags", t.s("flags", "Visibility"), &FLAGS))
                    (sheet.section("text", t.s("text", "Text"), &TEXT))
                    (sheet.section("appearance", t.s("appearance", "Appearance"), &LOOK))
                    (sheet.section("image", t.s("image", "Image"), &IMAGE))
                    @if !others.is_empty() {
                        div data-key="other" class="space-y-1.5" {
                            h3 class="tf2hud-panel-head pt-2" { (t.s("other", "Other properties")) }
                            @for (key, value) in &others {
                                div class="grid grid-cols-[6.5rem_minmax(0,1fr)_auto] items-center gap-2" {
                                    span class="truncate text-xs text-app-text-muted" title=(key) { (key) }
                                    input value=(value) spellcheck="false" autocomplete="off" aria-label=(key) data-input=(on(Msg::Other(key.clone(), "$value".into()))) class={ (FIELD) "h-8 w-full" };
                                    (IconBtn { icon: Some(icons::TRASH_2), label: &t.with("remove-prop", "Remove {{key}}", &[("key", key)]), small: true, press: on(Msg::Remove(key.clone())), ..IconBtn::default() }.html())
                                }
                            }
                        }
                    }
                    div data-key="add" class="flex items-center gap-1.5 pt-3" {
                        (add(core, "add-key", t.s("add-property-label", "Add property"), t.s("add-property", "Add property…"), &self.adding, |key| on(Msg::Adding(key.to_owned())),
                            || WORDS.properties.iter().map(|word| word.0).filter(|key| !props.has(key)).collect()))
                        (Btn { icon: Some(icons::PLUS), text: t.s("add", "Add"), off: self.adding.is_empty(), press: on(Msg::Add), ..Btn::default() }.html())
                    }
                }
                (picker::name_list(core))
            }
        }
    }
}

/// A select of keys to add one of. `none` is what it says before one is chosen.
pub fn add<'a>(
    core: &Core,
    id: &str,
    label: &str,
    none: &str,
    chosen: &str,
    pick: impl Fn(&str) -> String,
    all: impl FnOnce() -> Vec<&'a str>,
) -> Html {
    let open = core.menu.as_deref() == Some(id);
    let mut lines = vec![(String::new(), none.to_owned())];
    if open {
        lines.extend(words(&all()));
    } else if !chosen.is_empty() {
        lines.extend(words(&[chosen]));
    }
    let choices =
        lines.iter().map(|(key, label)| Choice { label, pick: pick(key), on: key == chosen, group: "" }).collect();
    Select {
        id,
        label,
        open,
        toggle: act(&All::Menu(id.to_owned())),
        close: act(&All::Close),
        choices,
        class: "h-8 w-full",
        off: false,
    }
    .html()
}

/// What the settings of one panel are drawn from.
struct Sheet<'a> {
    inspector: &'a Inspector,
    core: &'a Core,
    picker: &'a Picker,
    panel: &'a Panel,
    props: &'a Props,
    block: Option<(&'a Block, &'a Member)>,
    vars: Named<String>,
}

impl Sheet<'_> {
    /// Those of `keys` that the panel has. Where it stands is always shown.
    fn section(&self, name: &str, title: &str, keys: &[&'static str]) -> Html {
        let keys: Vec<_> = keys.iter().filter(|key| LAYOUT.contains(*key) || self.props.has(key)).collect();
        html! {
            @if !keys.is_empty() {
                div data-key=(name) class="space-y-1.5" {
                    h3 class="tf2hud-panel-head pt-2" { (title) }
                    @for key in keys { (self.setting(key)) }
                }
            }
        }
    }

    /// What a value comes to, where the value itself does not say.
    fn detail(&self, key: &str, side: Option<Side>, value: &str) -> Option<String> {
        let Some(side) = side else {
            if value.is_empty() || !TEXT_KEYS.iter().any(|text| same(text, key)) {
                return None;
            }
            let shown = label_text(value, &self.vars, Some(self.core.tokens()));
            return (shown != value).then(|| ["→ ", &shown].concat());
        };
        let screen = self.core.scene().map_or_else(|| self.core.view.screen(), |scene| scene.screen);
        let parent = self.panel.parent_id.as_ref().and_then(|id| self.core.panel(id));
        let (wide, tall) = parent.map_or((screen.w, screen.h), |parent| (parent.rect.w, parent.rect.h));
        let parent = if matches!(side, Side::X | Side::Wide) { wide } else { tall };
        let pin = Pin::of(self.props).filter(|_| matches!(side, Side::X | Side::Y));
        Some(explained(side, value, screen.scale(), parent, pin.as_ref()))
    }

    fn setting(&self, key: &'static str) -> Html {
        let t = t();
        let value = self.props.get(key).unwrap_or_default();
        let side = side_of(key);
        let small = [key, "_minmode"].concat();
        let is_small = self.core.view.minmode && self.props.has(&small);
        let what = For::Key(self.panel.id.clone(), key.to_owned());
        let detail = self.detail(key, side, value);
        let block = self.block.filter(|_| is_sharable(key));
        let own = block.is_some_and(|(_, member)| member.is_pinned(key));
        let follows = block.is_some_and(|(block, _)| block.shared.has(key));
        html! {
            div data-key=(key) class="space-y-0.5" {
                div class="grid grid-cols-[6.5rem_minmax(0,1fr)] items-center gap-2" {
                    span class="flex min-w-0 items-center gap-1 text-xs text-app-text-muted" {
                        span class="truncate" title=(if is_small { &small } else { key }) {
                            (key)
                            @if is_small { span class="text-app-text-dim" { " ·min" } }
                        }
                        @if own {
                            button type="button" title=(t.s("override-reset", "Overrides the block. Click to follow the block again."))
                                aria-label=(t.with("override-reset-label", "Follow the block again: {{key}}", &[("key", &key)])) data-do=(on(Msg::Follow(key.to_owned())))
                                class="inline-flex shrink-0 items-center justify-center text-app-info pointer-coarse:size-11" { (icon(icons::ROTATE_CCW, "size-3")) }
                        } @else if follows {
                            span role="img" aria-label=(t.s("follows-block", "Follows the block")) title=(t.s("follows-block", "Follows the block")) class="size-1.5 shrink-0 rounded-full bg-app-accent" {}
                        }
                    }
                    (control(self.core, self.picker, &what, &["set-", key].concat(), key, value, side))
                }
                @if let Some(detail) = detail { p class="ps-[7rem] text-[11px] leading-snug text-app-text-dim" { (detail) } }
                @if key == "image" && !value.is_empty() { div class="ps-[7rem]" { (self.inspector.thumb.view()) } }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_explained_as_react_does() {
        let say = |side, value: &str| explained(side, value, 2.25, 1920.0, None);
        assert_eq!(say(Side::X, "r120"), "120 units from the right edge → 1650 px from the left");
        assert_eq!(say(Side::X, "c-1"), "-1 units from the centre → 958 px from the left");
        assert_eq!(say(Side::Y, "1"), "1 unit from the top edge → 2 px");
        assert_eq!(say(Side::Wide, "f0"), "parent width − 0 units → 1920 px");
        assert_eq!(say(Side::Tall, "2.5"), "2.5 units → 5 px");
        let pin = Pin { sibling: "Bar".into(), own: 0.0, target: 0.0 };
        assert_eq!(explained(Side::X, "4", 2.25, 9.0, Some(&pin)), "4 units offset from “Bar” (pinned)");
    }

    #[test]
    fn a_name_says_how_a_setting_is_edited() {
        let kinds =
            ["Visible", "font", "Border", "armedFgColor_override", "PaintBackgroundType", "labelText"].map(kind_of);
        assert_eq!(kinds, [Kind::Flag, Kind::Font, Kind::Border, Kind::Color, Kind::Fill, Kind::Text]);
    }
}
