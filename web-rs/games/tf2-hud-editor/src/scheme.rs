//! The colours, fonts and borders of `clientscheme.res` (`SchemePanel.tsx`). Panels name them, so a change here is seen
//! wherever the name is used. What the picked panel uses is marked.

use std::collections::BTreeMap;

use kit::js::short;
use kit::{Cx, Html, act, html};
use serde::{Deserialize, Serialize};
use tf2_hud::ai::scheme_context;
use tf2_hud::js::{show, trim};
use tf2_hud::scheme::{self, Font};
use tf2_ui::{
    Btn, FIELD, Hue, IconBtn, Kind, Modal, Number, Size, Tab as Leaf, Tabs, empty_note, icons, panel_head, pill, t,
    tick,
};

use crate::Msg as All;
use crate::core::{Core, Question, SCHEME};
use crate::inspector::props_of;
use crate::picker::{
    self, For, Picker, border_swatch, face_of, more, names, plain_name, sample, size_of, status, swatch,
};

/// How many more of a list are drawn as its end comes near.
const SOME: usize = 60;
const MOST_LOOK: usize = 300;
const TALLEST_SCREEN: f64 = 10_000.0;

#[derive(Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub enum Tab {
    #[default]
    Colors,
    Fonts,
    Borders,
}

pub struct SchemePanel {
    tab: Tab,
    search: String,
    drawn: usize,
    /// `BaseSettings` are listed, and not the colours.
    base: bool,
    /// The name of a new colour or font.
    name: String,
    /// What the assistant is to make of the colours.
    look: String,
    /// The font that is edited.
    font: Option<String>,
}

impl Default for SchemePanel {
    fn default() -> Self {
        let none = String::new;
        Self { tab: Tab::Colors, search: none(), drawn: SOME, base: false, name: none(), look: none(), font: None }
    }
}

/// A number of a font's face.
#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum Measure {
    Tall,
    Weight,
    /// The heights of screen it is for.
    From,
    To,
}

/// A face is counted from 0.
#[derive(Serialize, Deserialize)]
pub enum Msg {
    Tab(Tab),
    Search(String),
    More,
    Base(String),
    Name(String),
    Add,
    Look(String),
    Recolour,
    Edit(String),
    Done,
    Number(usize, Measure, String),
    Flag(usize, String, String),
    /// The face grows with the screen again.
    Scales(usize),
    AddFace,
}

fn on(msg: Msg) -> String {
    act(&All::Scheme(msg))
}

fn flags(def: &Font) -> [(&'static str, bool); 6] {
    [
        ("antialias", def.antialias),
        ("outline", def.outline),
        ("dropshadow", def.dropshadow),
        ("italic", def.italic),
        ("underline", def.underline),
        ("additive", def.additive),
    ]
}

/// The names the picked panel's settings hold, in small letters, and the keys that do.
fn used(core: &Core) -> BTreeMap<String, String> {
    let mut out: BTreeMap<String, String> = BTreeMap::new();
    let Some(props) = core.picked().and_then(|panel| props_of(core, panel)) else { return out };
    for key in props.keys() {
        let Some(value) = props.get(key).filter(|value| !value.is_empty()) else { continue };
        let keys = out.entry(value.to_lowercase()).or_default();
        if !keys.is_empty() {
            keys.push_str(", ");
        }
        keys.push_str(key);
    }
    out
}

fn used_by(keys: &str) -> String {
    t().with("used-by", "used by {{props}}", &[("props", &keys)]).into_owned()
}

impl SchemePanel {
    /// Changes the font that is edited. `what` is the key that edits of the same thing share.
    fn font(&self, core: &mut Core, cx: &mut Cx<All>, what: &str, with: impl FnOnce(&str, &str, &[Font]) -> String) {
        let (Some(font), Some(text)) = (&self.font, core.text(SCHEME)) else { return };
        let faces = core.scheme().fonts.get(&font.to_lowercase()).cloned().unwrap_or_default();
        let text = with(&text, font, &faces);
        core.write(cx, SCHEME, &text, Some(&["scheme-font:", font, ":", what].concat()));
    }

    pub fn update(&mut self, msg: Msg, core: &mut Core, cx: &mut Cx<All>) {
        let key = |face: usize, prop: &str| [&face.to_string(), ":", prop].concat();
        match msg {
            Msg::Tab(tab) => *self = Self { tab, look: std::mem::take(&mut self.look), ..Self::default() },
            Msg::Search(text) => (self.search, self.drawn) = (text, SOME),
            Msg::More => self.drawn += SOME,
            Msg::Base(on) => (self.base, self.drawn) = (on == "true", SOME),
            Msg::Name(name) => self.name = plain_name(&name),
            Msg::Add => {
                let name = std::mem::take(&mut self.name);
                let Some(text) = core.text(SCHEME).filter(|_| !name.is_empty()) else { return };
                if self.tab == Tab::Fonts {
                    if !core.scheme().fonts.has(&name.to_lowercase()) {
                        core.write(cx, SCHEME, &scheme::add_font(&text, &name, "Verdana", "14", "400"), None);
                        self.font = Some(name);
                    }
                } else if !self.base {
                    let together = ["scheme-color:", &name].concat();
                    core.write(cx, SCHEME, &scheme::set_color(&text, &name, "255 255 255 255"), Some(&together));
                }
            }
            Msg::Look(text) => self.look = text,
            Msg::Recolour => {
                let look = std::mem::take(&mut self.look);
                let look: String = trim(&look).chars().take(MOST_LOOK).collect();
                if look.is_empty() {
                    return;
                }
                let t = t();
                let note = t.s("look-note", "The player wants the HUD recoloured. Change scheme colours so the whole HUD follows the look they describe.");
                let prompt = t.with("look-prompt", "Recolour the HUD: {{look}}", &[("look", &look)]).into_owned();
                core.question = Some(Question { prompt, send: true, about: Some(scheme_context(note)) });
            }
            Msg::Edit(font) => self.font = Some(font),
            Msg::Done => self.font = None,
            Msg::Number(face, size, value) => {
                let (least, most) = match size {
                    Measure::Tall => (1.0, 400.0),
                    Measure::Weight => (0.0, 1000.0),
                    Measure::From | Measure::To => (0.0, TALLEST_SCREEN),
                };
                let Some(value) = tf2_ui::typed(&value, least, most) else { return };
                let prop = match size {
                    Measure::Tall => "tall",
                    Measure::Weight => "weight",
                    Measure::From | Measure::To => "yres",
                };
                self.font(core, cx, &key(face, prop), |text, font, faces| {
                    let window = faces.get(face).and_then(|face| face.yres);
                    let value = match size {
                        Measure::Tall | Measure::Weight => show(value),
                        Measure::From => [show(value), show(window.map_or(TALLEST_SCREEN, |[_, to]| to))].join(" "),
                        Measure::To => [show(window.map_or(0.0, |[from, _]| from)), show(value)].join(" "),
                    };
                    scheme::set_font(text, font, face + 1, prop, &value)
                });
            }
            Msg::Flag(face, prop, on) => self.font(core, cx, &key(face, &prop), |text, font, _| {
                if on == "true" {
                    scheme::set_font(text, font, face + 1, &prop, "1")
                } else {
                    scheme::remove_font_prop(text, font, face + 1, &prop)
                }
            }),
            Msg::Scales(face) => {
                self.font(core, cx, &key(face, "yres"), |text, font, _| {
                    scheme::remove_font_prop(text, font, face + 1, "yres")
                });
            }
            Msg::AddFace => self.font(core, cx, "add-face", |text, font, faces| {
                let at = scheme::face_count(text, font) + 1;
                let last = faces.last();
                let (tall, weight) = last.map_or((12.0, 400.0), |last| (last.tall, last.weight));
                let props = [
                    ("name", last.map_or("Verdana".to_owned(), |last| last.name.clone())),
                    ("tall", show(tall)),
                    ("weight", show(weight)),
                ];
                props.iter().fold(text.to_owned(), |text, (prop, value)| scheme::set_font(&text, font, at, prop, value))
            }),
        }
    }

    fn find(&self, hint: &str) -> Html {
        html! {
            input type="search" value=(self.search) placeholder=(hint) aria-label=(hint) data-input=(on(Msg::Search("$value".into()))) class={ (FIELD) "h-8 w-full" };
        }
    }

    /// The field for a new name, and its button.
    fn adder(&self, hint: &str, off: bool) -> Html {
        html! {
            div class="flex gap-2" {
                input value=(self.name) placeholder=(hint) aria-label=(hint) autocomplete="off" spellcheck="false" data-input=(on(Msg::Name("$value".into()))) data-enter=(on(Msg::Add)) class={ (FIELD) "h-8 w-full" };
                (Btn { icon: Some(icons::PLUS), text: t().s("add", "Add"), off: off || self.name.is_empty(), press: on(Msg::Add), ..Btn::default() }.html())
            }
        }
    }

    pub fn view(&self, core: &Core, picker: &Picker) -> Html {
        let t = t();
        let scheme = core.scheme();
        let tab = |tab, label, count| Leaf {
            label,
            icon: None,
            count: Some(count),
            press: on(Msg::Tab(tab)),
            on: self.tab == tab,
        };
        html! {
            section class="flex h-full min-h-0 flex-col" aria-label=(t.s("scheme", "Scheme")) {
                (panel_head(t.s("scheme", "Scheme"), html! {}))
                div class="border-b border-app-border p-1.5" {
                    (Tabs {
                        id: "scheme-part", label: t.s("scheme-section", "Scheme section"), small: true, open: core.menu.as_deref() == Some("scheme-part"),
                        toggle: act(&All::Menu("scheme-part".into())), close: act(&All::Close),
                        tabs: vec![
                            tab(Tab::Colors, t.s("colors", "Colours"), scheme.colors.len()),
                            tab(Tab::Fonts, t.s("fonts", "Fonts"), scheme.font_names.len()),
                            tab(Tab::Borders, t.s("borders", "Borders"), scheme.borders.len()),
                        ],
                    }.html())
                }
                @match self.tab {
                    Tab::Colors => { (self.colors(core, picker)) }
                    Tab::Fonts => { (self.fonts(core, picker)) }
                    Tab::Borders => { (self.borders(core)) }
                }
            }
        }
    }

    fn colors(&self, core: &Core, picker: &Picker) -> Html {
        let t = t();
        let used = used(core);
        let names = names(core.scheme());
        let typed = trim(&self.search).to_lowercase();
        let fits = |text: &str| text.to_lowercase().contains(&typed);
        let all = if self.base { names.base() } else { names.colors() };
        let mut found = all.iter().filter(|one| typed.is_empty() || fits(&one.name) || fits(&one.raw));
        let some: Vec<_> = found.by_ref().take(self.drawn).collect();
        let base = t.s("base-settings", "BaseSettings");
        let look = t.s("look-label", "Describe a colour look for the assistant");
        html! {
            div data-key="colors" class="flex min-h-0 flex-1 flex-col" {
                div class="space-y-2 border-b border-app-border p-2" {
                    div class="flex gap-2" {
                        (self.find(t.s("search-colors", "Search colours")))
                        label class="flex shrink-0 items-center gap-1.5 text-[11px] text-app-text-muted" { (tick(base, self.base, &on(Msg::Base("$value".into())))) (base) }
                    }
                    div class="flex gap-2" {
                        input value=(self.look) maxlength=(MOST_LOOK) placeholder=(t.s("look-ph", "Describe a look: dark teal with amber")) aria-label=(look) data-input=(on(Msg::Look("$value".into()))) data-enter=(on(Msg::Recolour))
                            class={ (FIELD) "h-8 w-full" };
                        (Btn { icon: Some(icons::SPARKLES), text: t.s("look-go", "Recolour"), off: trim(&self.look).is_empty(), press: on(Msg::Recolour), ..Btn::default() }.html())
                    }
                    (self.adder(t.s("new-color-name", "New colour name"), self.base))
                }
                div class="min-h-0 flex-1 overflow-y-auto p-2" {
                    @if some.is_empty() { (empty_note(t.s("no-colors", "No colours match."))) } @else {
                        ul class="grid grid-cols-2 gap-1.5" {
                            @for one in &some {
                                @let name = one.name.to_lowercase();
                                @let id = ["scheme-", if self.base { "base-" } else { "color-" }, &name].concat();
                                @let keys = used.get(&name);
                                @let what = if self.base { For::Base(one.name.clone()) } else { For::Color(one.name.clone()) };
                                li data-key=(id) {
                                    // Not all of the base's settings are colours.
                                    button type="button" id=(id) disabled[self.base && one.rgba.is_none()] data-do=(picker::open(what, &id)) aria-expanded=(if picker.is_open(&id) { "true" } else { "false" })
                                        class={ "flex w-full items-center gap-2 rounded-app-sm border p-1.5 text-start hover:bg-app-surface-hover " (if keys.is_some() { "border-app-accent" } else { "border-app-border" }) } {
                                        (swatch(one.rgba, "size-8 shrink-0"))
                                        span class="min-w-0" {
                                            span class="block truncate text-xs font-semibold text-app-text" { (one.name) }
                                            span class="block truncate font-mono text-[10px] text-app-text-dim" { @if one.alias { "→ " } (one.raw) }
                                            @if let Some(keys) = keys { span class="block truncate text-[10px] text-app-accent-text" { (used_by(keys)) } }
                                        }
                                    }
                                    (picker.view(core, &id))
                                }
                            }
                        }
                        @if found.next().is_some() { (more(self.drawn, &on(Msg::More))) }
                    }
                }
            }
        }
    }

    fn fonts(&self, core: &Core, picker: &Picker) -> Html {
        let t = t();
        let used = used(core);
        let scheme = core.scheme();
        let names = names(scheme);
        let high = core.view.screen().h;
        let typed = trim(&self.search).to_lowercase();
        let mut found = names.fonts().iter().filter(|name| typed.is_empty() || name.to_lowercase().contains(&typed));
        let some: Vec<_> = found.by_ref().take(self.drawn).collect();
        html! {
            div data-key="fonts" class="flex min-h-0 flex-1 flex-col" {
                div class="space-y-2 border-b border-app-border p-2" {
                    (self.find(t.s("font-search", "Search scheme fonts")))
                    (self.adder(t.s("new-font-name", "New font name"), scheme.fonts.has(&self.name.to_lowercase())))
                    p class="text-[11px] text-app-text-dim" { (t.with("fonts-at", "Shown at {{h}}p", &[("h", &short(high))])) }
                }
                div class="min-h-0 flex-1 overflow-y-auto" {
                    @if some.is_empty() { (empty_note(t.s("no-fonts", "No fonts match."))) } @else {
                        ul {
                            @for name in &some {
                                @let face = face_of(scheme, name, high);
                                @let keys = used.get(&name.to_lowercase());
                                li data-key=(name) class={ "border-b border-app-border px-3 py-2" (if keys.is_some() { " bg-app-accent-dim" } else { "" }) } {
                                    div class="flex items-center justify-between gap-2" {
                                        span class="truncate text-xs font-semibold text-app-text" { (name) }
                                        span class="flex shrink-0 items-center gap-1.5" {
                                            @if let Some(face) = &face { (status(&core.fonts, &face.def.name)) }
                                            (Btn { size: Size::Xs, kind: Kind::Ghost, text: t.s("edit", "Edit"), label: Some(&t.with("edit-font", "Edit font “{{name}}”", &[("name", name)])), press: on(Msg::Edit((*name).clone())), ..Btn::default() }.html())
                                        }
                                    }
                                    @if let Some(face) = &face { (sample(&core.fonts, &face.def, face.px)) }
                                    p class="font-mono text-[10px] text-app-text-dim" {
                                        @if let Some(face) = &face { (size_of(face)) }
                                        @if let Some(keys) = keys { " · " (used_by(keys)) }
                                    }
                                }
                            }
                        }
                        @if found.next().is_some() { (more(self.drawn, &on(Msg::More))) }
                    }
                }
                @if let Some(font) = &self.font { (editor(core, picker, font)) }
            }
        }
    }

    fn borders(&self, core: &Core) -> Html {
        let t = t();
        let used = used(core);
        let scheme = core.scheme();
        let names = names(scheme);
        let typed = trim(&self.search).to_lowercase();
        let mut found = names.borders().iter().filter(|name| typed.is_empty() || name.contains(&typed));
        let some: Vec<_> =
            found.by_ref().take(self.drawn).filter_map(|name| Some((name, scheme.border(Some(name))?))).collect();
        html! {
            div data-key="borders" class="flex min-h-0 flex-1 flex-col" {
                div class="border-b border-app-border p-2" { (self.find(t.s("search-borders", "Search borders"))) }
                div class="min-h-0 flex-1 overflow-y-auto" {
                    @if some.is_empty() { (empty_note(t.s("no-borders", "No borders match."))) } @else {
                        ul {
                            @for (name, border) in &some {
                                @let keys = used.get(*name);
                                @let layers = [&border.left, &border.top, &border.right, &border.bottom].iter().map(|side| side.len()).max().unwrap_or(0);
                                li data-key=(name) class={ "flex items-center gap-3 border-b border-app-border px-3 py-2" (if keys.is_some() { " bg-app-accent-dim" } else { "" }) } {
                                    (border_swatch(scheme, border))
                                    span class="min-w-0" {
                                        span class="block truncate text-xs font-semibold text-app-text" { (name) }
                                        span class="block font-mono text-[10px] text-app-text-dim" {
                                            (t.with("border-layers", "{{n}} layer(s)", &[("n", &layers)]))
                                            @if let Some(keys) = keys { " · " (used_by(keys)) }
                                        }
                                    }
                                }
                            }
                        }
                        @if found.next().is_some() { (more(self.drawn, &on(Msg::More))) }
                    }
                }
            }
        }
    }
}

/// The faces of one font, each with all that can be set of it.
fn editor(core: &Core, picker: &Picker, font: &str) -> Html {
    let t = t();
    let faces = core.scheme().fonts.get(&font.to_lowercase()).map_or(&[][..], Vec::as_slice);
    let number = |label: &str, at: usize, which: Measure, value: f64, [least, most, step]: [f64; 3], class: &str| {
        Number { label, value, least, most, step, input: &on(Msg::Number(at, which, "$value".into())), class }.html()
    };
    let (size, weight, face) = (t.s("size", "Size"), t.s("weight", "Weight"), t.s("face", "Face"));
    let browse = t.s("browse-faces", "Browse typefaces");
    const WINDOW: [f64; 3] = [0.0, TALLEST_SCREEN, 1.0];
    const NAME: &str = "text-[11px] text-app-text-muted";
    let inside = html! {
        div class="space-y-4" {
            @for (at, def) in faces.iter().enumerate() {
                @let id = ["face-", &at.to_string()].concat();
                @let what = For::Face(font.to_owned(), at);
                @let [from, to] = def.yres.unwrap_or_default();
                section data-key=(id) aria-label={ (face) " " (at + 1) } class="space-y-2 rounded-app-sm border border-app-border p-3" {
                    (sample(&core.fonts, def, def.tall.max(12.0)))
                    div class="grid gap-2 sm:grid-cols-4" {
                        div class={ "flex flex-col gap-1 sm:col-span-2 " (NAME) } {
                            (face)
                            div class="flex gap-1" {
                                input value=(def.name) placeholder=(def.name) aria-label=(face) autocomplete="off" spellcheck="false" data-input=(picker::put(&what)) class={ (FIELD) "h-8 w-full" };
                                (IconBtn { id: Some(&id), icon: Some(icons::CHEVRON_DOWN), label: browse, opens: Some(picker.is_open(&id)), press: picker::open(what, &id), ..IconBtn::default() }.html())
                            }
                            (picker.view(core, &id))
                        }
                        div class={ "flex flex-col gap-1 " (NAME) } { (size) (number(size, at, Measure::Tall, def.tall, [1.0, 400.0, 1.0], "w-full")) }
                        div class={ "flex flex-col gap-1 " (NAME) } { (weight) (number(weight, at, Measure::Weight, def.weight, [0.0, 1000.0, 100.0], "w-full")) }
                    }
                    div class="flex flex-wrap gap-x-4 gap-y-1" {
                        @for (flag, is) in flags(def) {
                            label class={ "flex items-center gap-1.5 " (NAME) } { (tick(flag, is, &on(Msg::Flag(at, flag.to_owned(), "$value".into())))) (flag) }
                        }
                    }
                    div class={ "flex flex-wrap items-center gap-2 " (NAME) } {
                        (t.s("window", "Screen-height window"))
                        (number(t.s("window-from", "Lowest screen height"), at, Measure::From, from, WINDOW, "w-20"))
                        "–"
                        (number(t.s("window-to", "Highest screen height"), at, Measure::To, to, WINDOW, "w-20"))
                        @if def.yres.is_some() {
                            (Btn { size: Size::Xs, kind: Kind::Ghost, text: t.s("scales", "Make it scale"), press: on(Msg::Scales(at)), ..Btn::default() }.html())
                        } @else { (pill(Hue::Neutral, t.s("proportional", "scales with screen"))) }
                    }
                }
            }
            (Btn { icon: Some(icons::PLUS), text: t.s("add-face", "Add a face"), press: on(Msg::AddFace), ..Btn::default() }.html())
        }
    };
    let done = on(Msg::Done);
    Modal {
        title: &t.with("edit-font", "Edit font “{{name}}”", &[("name", &font)]),
        about: t.s("edit-font-hint", "Faces are tried in order; a face with a screen-height window is used only inside it, others scale with the screen."),
        close: &done,
        wide: true,
        ..Modal::default()
    }
    .html(inside, Some(Btn { kind: Kind::Primary, text: t.s("done", "Done"), press: done.clone(), ..Btn::default() }.html()))
}
