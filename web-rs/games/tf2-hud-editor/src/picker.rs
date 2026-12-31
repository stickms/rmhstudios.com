//! The colour picker (`ColorPicker.tsx`), and the lists of fonts and faces (`FontPicker.tsx`). One is open at a time in
//! the whole editor, beside the element that opened it, and what it changes ([`For`]) is part of its state: whoever
//! opens it has nothing to do with what is picked.
//!
//! A colour is numbers (`235 227 203 255`) or the name of a colour of the scheme, which may name another. The square and
//! the bars write numbers, a colour of the scheme writes its name.

mod names;
#[cfg(target_arch = "wasm32")]
pub(crate) mod web;

use kit::js::short;
use kit::{Cx, Html, act, html};
use serde::{Deserialize, Serialize};
use tf2_hud::assets::fonts::{self, Fonts, Status};
use tf2_hud::blocks;
use tf2_hud::blocks::actions::Change;
use tf2_hud::color::Hsv;
use tf2_hud::color_vars::would_cycle;
use tf2_hud::js::{Named, trim};
use tf2_hud::scheme::{self, ColorKind, Font, FontFace, Rgba, Scheme};
use tf2_hud::{panel_edit, scene};
use tf2_ui::{Btn, FIELD, Float, Hue, LABEL, Tone, icon, icons, pill, t};

use crate::Msg as All;
use crate::core::{Core, SCHEME};
use crate::inspector::{Kind, kind_of, props_of};

pub use names::{Names, names};

/// How many more of a list are drawn as its end comes near.
const COLORS: usize = 120;
const FONTS: usize = 40;
/// Steps of the arrow keys in the square, alone and with Shift.
const STEP: f64 = 0.02;
const LONG_STEP: f64 = 0.1;
const SAMPLE: &str = "Health 125 · Quick brown fox 0123";
const BLACK: Rgba = Rgba { r: 0.0, g: 0.0, b: 0.0, a: 255.0 };
const WHITE: Rgba = Rgba { r: 255.0, g: 255.0, b: 255.0, a: 255.0 };

/// A value that is edited, wherever it stands.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum For {
    /// A key of a panel, by the panel's id.
    Key(String, String),
    /// A key that the panels of a block share, by the block's id.
    Shared(String, String),
    /// A colour of the scheme.
    Color(String),
    /// One of its `BaseSettings`.
    Base(String),
    /// The typeface of a font of the scheme, by the place among its faces.
    Face(String, usize),
}

impl For {
    /// What it is now. Nothing for a key that a panel does not have, and None when there is no such panel, block or
    /// colour here.
    pub fn value(&self, core: &Core) -> Option<String> {
        let scheme = core.scheme();
        match self {
            Self::Key(panel, key) => Some(props_of(core, core.panel(panel)?)?.get(key).unwrap_or_default().to_owned()),
            Self::Shared(block, key) => {
                core.blocks().into_iter().find(|one| one.id == *block)?.shared.get(key).cloned()
            }
            Self::Color(name) => scheme.colors.get(&name.to_lowercase()).cloned(),
            Self::Base(name) => scheme.base.get(&name.to_lowercase()).cloned(),
            Self::Face(font, face) => Some(scheme.fonts.get(&font.to_lowercase())?.get(*face)?.name.clone()),
        }
    }

    fn change(&self, core: &Core, value: &str) -> Option<Change> {
        let of_scheme = |text: String, together: &[&str]| {
            let mut files = Named::default();
            files.set(SCHEME, text);
            Change { label: ["Edit ", SCHEME].concat(), files, key: Some(together.concat()), focus: None }
        };
        match self {
            Self::Key(panel, key) => {
                let panel = core.panel(panel)?;
                core.desk(|desk| panel_edit::set(desk, panel, key, value, core.prefs.block_scope))
            }
            Self::Shared(block, key) => core.desk(|desk| blocks::actions::set_value(desk, block, key, value)),
            Self::Color(name) => {
                Some(of_scheme(scheme::set_color(&core.text(SCHEME)?, name, value), &["scheme-color:", name]))
            }
            Self::Base(name) => {
                Some(of_scheme(scheme::set_base(&core.text(SCHEME)?, name, value), &["scheme-color:", name]))
            }
            Self::Face(font, face) => {
                let text = scheme::set_font(&core.text(SCHEME)?, font, face + 1, "name", value);
                Some(of_scheme(text, &["scheme-font:", font, ":", &face.to_string(), ":name"]))
            }
        }
    }

    /// Writes it. Writes with one `key` are one step of the history, and those without have the key of what they change.
    pub fn put(&self, core: &mut Core, cx: &mut Cx<All>, value: &str, key: Option<&str>) {
        if self.value(core).as_deref() == Some(value) {
            return;
        }
        if let Self::Color(name) | Self::Base(name) = self
            && would_cycle(core.scheme(), name, value)
        {
            let said = t().with(
                "color-cycle",
                "{{name}} cannot point at itself, directly or through another colour.",
                &[("name", name)],
            );
            return core.say(cx, Tone::Error, said);
        }
        // A face without a name is none, and its place in the font would go with it.
        if matches!(self, Self::Face(..)) && trim(value).is_empty() {
            return;
        }
        let mut change = self.change(core, value);
        if let (Some(change), Some(key)) = (&mut change, key) {
            change.key = Some(key.to_owned());
        }
        core.apply(cx, change);
    }

    /// Gives the colour a name in the scheme, and has the name written here, in one step.
    fn name(&self, core: &mut Core, cx: &mut Cx<All>, name: &str, color: &str) {
        let Some(text) = core.text(SCHEME) else { return };
        let mut change = self.change(core, name);
        if let Some(change) = &mut change {
            change.files.set(SCHEME, scheme::set_color(&text, name, color));
            change.key = None;
        }
        core.apply(cx, change);
    }
}

#[derive(Serialize, Deserialize)]
pub enum Msg {
    /// A field or a list says what a value is to be.
    Put(For, String),
    /// The same, from the list of a select, which closes.
    Choose(For, String),
    /// A tick-box: `true` or `false`.
    Tick(For, String),
    /// Opens the picker beside an element, or closes the one that is there.
    Open(For, String),
    /// The open one is for something else now.
    Aim(For),
    Close,
    Hue(String),
    Alpha(String),
    /// A bar is held, and let go.
    Hold,
    LetGo,
    /// A colour as people type it.
    Typed(String),
    /// Numbers, the name of a colour or of a font.
    Set(String),
    Eyedropper,
    Search(String),
    More,
    Name(String),
    Keep,
}

struct Open {
    what: For,
    beside: String,
    /// The colour as it was last set here. Of a grey, numbers do not say the hue.
    hsv: Hsv,
    alpha: f64,
    /// What is searched for, and how much of what is found is drawn.
    search: String,
    drawn: usize,
    /// For a new colour of the scheme.
    name: String,
    /// The key of a drag that goes on, and whether it is one of the bars'.
    drag: Option<(String, bool)>,
}

#[derive(Default)]
pub struct Picker {
    open: Option<Open>,
    drags: u32,
}

/// What a press on `beside` does to show the picker there, or to close it.
pub fn open(what: For, beside: &str) -> String {
    on(Msg::Open(what, beside.to_owned()))
}

/// What a field or a select does to write a value: `"$value"` in the message is what is typed or picked.
pub fn put(what: &For) -> String {
    on(Msg::Put(what.clone(), "$value".into()))
}

fn on(msg: Msg) -> String {
    act(&All::Picker(msg))
}

/// `next` in the picker's colours. What numbers cannot say of it stays as it was: a grey has no hue.
fn follow(had: Hsv, next: Rgba) -> Hsv {
    let next = next.hsv();
    if next.s == 0.0 { Hsv { h: had.h, ..next } } else { next }
}

/// Where in the square a pointer is, as parts of the whole from its upper left corner.
fn at_place(had: Hsv, x: f64, y: f64) -> Hsv {
    Hsv { s: x.clamp(0.0, 1.0), v: 1.0 - y.clamp(0.0, 1.0), ..had }
}

/// An arrow key in the square.
fn at_key(had: Hsv, key: &str, far: bool) -> Option<Hsv> {
    let step = if far { LONG_STEP } else { STEP };
    let (s, v) = match key {
        "ArrowLeft" => (-step, 0.0),
        "ArrowRight" => (step, 0.0),
        "ArrowUp" => (0.0, step),
        "ArrowDown" => (0.0, -step),
        _ => return None,
    };
    Some(Hsv { s: (had.s + s).clamp(0.0, 1.0), v: (had.v + v).clamp(0.0, 1.0), ..had })
}

/// What a colour's name may be made of.
pub fn plain_name(text: &str) -> String {
    text.chars().filter(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-')).collect()
}

impl Open {
    /// The colour that is shown: the one that was set here while that is what the value is, and else what it is.
    fn now(&self, core: &Core) -> (Hsv, f64) {
        let is = self.what.value(core).and_then(|value| core.scheme().color(Some(&value)));
        match is {
            Some(is) if is != Rgba::from_hsv(self.hsv, self.alpha) => (follow(self.hsv, is), is.a),
            _ => (self.hsv, self.alpha),
        }
    }

    fn set(&mut self, core: &mut Core, cx: &mut Cx<All>, hsv: Hsv, alpha: f64) {
        (self.hsv, self.alpha) = (hsv, alpha);
        let key = self.drag.as_ref().map(|(key, _)| key.as_str());
        self.what.put(core, cx, &Rgba::from_hsv(hsv, alpha).literal(), key);
    }

    /// A colour that was typed or found on the screen.
    fn take(&mut self, core: &mut Core, cx: &mut Cx<All>, text: &str) {
        if let Some(color) = Rgba::typed(text) {
            self.set(core, cx, follow(self.hsv, color), color.a);
            core.prefer(cx, |prefs| prefs.picked(&color.literal()));
        }
    }

    fn hold(&mut self, core: &mut Core, drags: &mut u32, bar: bool) {
        *drags += 1;
        let key = ["pick:", &drags.to_string()].concat();
        core.project.gesture = Some(key.clone());
        self.drag = Some((key, bar));
    }

    fn let_go(&mut self, core: &mut Core) {
        if self.drag.take().is_some() {
            core.project.gesture = None;
        }
    }
}

impl Picker {
    fn show(&mut self, core: &Core, what: For, beside: String) {
        let color = what.value(core).and_then(|value| core.scheme().color(Some(&value))).unwrap_or(WHITE);
        let drawn = if kind(&what) == Kind::Color { COLORS } else { FONTS };
        let (search, name) = (String::new(), String::new());
        self.open = Some(Open { what, beside, hsv: color.hsv(), alpha: color.a, search, drawn, name, drag: None });
    }

    pub fn update(&mut self, msg: Msg, core: &mut Core, cx: &mut Cx<All>) {
        // These come from fields, whether or not a picker is open.
        let msg = match msg {
            Msg::Put(what, value) => return what.put(core, cx, &value, None),
            Msg::Choose(what, value) => {
                core.menu = None;
                return what.put(core, cx, &value, None);
            }
            Msg::Tick(what, on) => return what.put(core, cx, if on == "true" { "1" } else { "0" }, None),
            Msg::Open(what, beside) => {
                if let Some(mut had) = self.open.take() {
                    had.let_go(core);
                    if had.beside == beside && had.what == what {
                        return;
                    }
                }
                core.menu = None;
                return self.show(core, what, beside);
            }
            Msg::Close => {
                if let Some(mut had) = self.open.take() {
                    had.let_go(core);
                    cx.command("picker:back", &had.beside);
                }
                return;
            }
            msg => msg,
        };
        let Some(open) = &mut self.open else { return };
        let (hsv, alpha) = open.now(core);
        (open.hsv, open.alpha) = (hsv, alpha);
        match msg {
            Msg::Aim(what) => {
                open.let_go(core);
                let beside = std::mem::take(&mut open.beside);
                self.show(core, what, beside);
            }
            Msg::Hue(value) => {
                if let Some(h) = tf2_ui::typed(&value, 0.0, 360.0) {
                    open.set(core, cx, Hsv { h, ..hsv }, alpha);
                }
            }
            Msg::Alpha(value) => {
                if let Some(alpha) = tf2_ui::typed(&value, 0.0, 255.0) {
                    open.set(core, cx, hsv, alpha);
                }
            }
            Msg::Hold => open.hold(core, &mut self.drags, true),
            Msg::LetGo => open.let_go(core),
            Msg::Typed(text) => open.take(core, cx, &text),
            Msg::Set(value) => {
                open.what.put(core, cx, &value, None);
                // A colour can be tried after another. A font or a face is picked once.
                if kind(&open.what) != Kind::Color {
                    self.update(Msg::Close, core, cx);
                }
            }
            Msg::Eyedropper => cx.command("picker:eye", &()),
            Msg::Search(text) => {
                open.search = text;
                open.drawn = if kind(&open.what) == Kind::Color { COLORS } else { FONTS };
            }
            Msg::More => open.drawn += if kind(&open.what) == Kind::Color { COLORS } else { FONTS },
            Msg::Name(name) => open.name = plain_name(&name),
            Msg::Keep => {
                let name = std::mem::take(&mut open.name);
                if !name.is_empty() {
                    open.what.name(core, cx, &name, &Rgba::from_hsv(hsv, alpha).literal());
                }
            }
            Msg::Put(..) | Msg::Choose(..) | Msg::Tick(..) | Msg::Open(..) | Msg::Close => {}
        }
    }

    /// What the square's listeners say (`picker/web.rs`).
    pub fn heard(&mut self, name: &str, data: &str, core: &mut Core, cx: &mut Cx<All>) {
        let Some(open) = &mut self.open else { return };
        let (hsv, alpha) = open.now(core);
        match name {
            "down" | "at" => {
                if name == "down" {
                    open.hold(core, &mut self.drags, false);
                }
                if let Some((x, y)) = kit::json::read(data).filter(|_| open.drag.is_some()) {
                    open.set(core, cx, at_place(hsv, x, y), alpha);
                }
            }
            "up" if open.drag.is_some() => {
                open.let_go(core);
                core.prefer(cx, |prefs| prefs.picked(&Rgba::from_hsv(hsv, alpha).literal()));
            }
            "key" => {
                if let Some(next) =
                    kit::json::read::<(String, bool)>(data).and_then(|(key, far)| at_key(hsv, &key, far))
                {
                    open.set(core, cx, next, alpha);
                }
            }
            "eye" => {
                if let Some(color) = kit::json::read::<String>(data) {
                    open.take(core, cx, &color);
                }
            }
            _ => {}
        }
    }

    pub fn is_open(&self, beside: &str) -> bool {
        self.open.as_ref().is_some_and(|open| open.beside == beside)
    }
    /// What the picker beside this element changes.
    pub fn is_for(&self, beside: &str) -> Option<&For> {
        self.open.as_ref().filter(|open| open.beside == beside).map(|open| &open.what)
    }

    /// The picker, if it is the one that stands by this element.
    pub fn view(&self, core: &Core, beside: &str) -> Html {
        let t = t();
        let Some(open) = self.open.as_ref().filter(|open| open.beside == beside) else { return html! {} };
        let Some(value) = open.what.value(core) else { return html! {} };
        let (label, width, inside) = match kind(&open.what) {
            Kind::Font => (t.s("font-picker", "Font picker"), 340, open.fonts(core, &value)),
            Kind::Text => (t.s("browse-faces", "Browse typefaces"), 360, faces(core, &value)),
            _ => (t.s("cp-title", "Colour picker"), 300, open.colors(core, &value)),
        };
        Float { beside, label, width, close: &on(Msg::Close), class: "max-h-[calc(100dvh-1rem)] overflow-y-auto p-3" }
            .html(inside)
    }

    /// The inside of the colour picker, for a panel of one's own around it (with [`Msg::Close`] as its way out).
    pub fn body(&self, core: &Core, beside: &str) -> Html {
        let open = self.open.as_ref().filter(|open| open.beside == beside);
        let Some((open, value)) = open.and_then(|open| Some((open, open.what.value(core)?))) else { return html! {} };
        open.colors(core, &value)
    }
}

/// Which of the lists it is: colours, the scheme's fonts, or faces for one of them.
fn kind(what: &For) -> Kind {
    match what {
        For::Key(_, key) | For::Shared(_, key) if kind_of(key) == Kind::Font => Kind::Font,
        For::Face(..) => Kind::Text,
        _ => Kind::Color,
    }
}

/// A whole number of hundredths.
fn percent(part: f64) -> String {
    kit::js::round(part * 100.0).to_string()
}

/// `toFixed(1)`.
fn tenths(n: f64) -> String {
    let n = (n * 10.0).round() as u32;
    [&(n / 10).to_string(), ".", &(n % 10).to_string()].concat()
}

/// A colour over a checkerboard, so that what it lets through is seen. `class` is its size.
pub fn swatch(color: Option<Rgba>, class: &str) -> Html {
    html! {
        span aria-hidden="true" class={ "relative block overflow-hidden rounded-app-sm border border-app-border-bright " (class) } {
            span class="tf2hud-checker absolute inset-0" {}
            @if let Some(color) = color { span class="absolute inset-0" style={ "background:" (color.css(1.0)) } {} }
        }
    }
}

/// The end of a list that goes on: more of it is drawn as this is seen.
pub fn more(drawn: usize, msg: &str) -> Html {
    html! { span data-key={ "more-" (drawn) } data-seen=(msg) aria-hidden="true" class="block h-6 w-px" {} }
}

const FOUND: &str = "size-6 pointer-coarse:size-11 ";
/// Bars and the square go from left to right in every language, as their colours do.
const BAR: &str = "mt-1 h-3 w-full cursor-pointer appearance-none rounded-full pointer-coarse:h-11 ";

impl Open {
    fn colors(&self, core: &Core, value: &str) -> Html {
        let t = t();
        let (hsv, alpha) = self.now(core);
        let color = Rgba::from_hsv(hsv, alpha);
        let (s, v) = (percent(hsv.s), percent(hsv.v));
        let hint = t.s("cp-search", "Search scheme colours");
        let new = t.s("cp-new-name", "New scheme colour name");
        let hex = color.hex(alpha < 255.0);
        let search = trim(&self.search).to_lowercase();
        let names = names(core.scheme());
        let colors = names.colors().iter().filter(|one| search.is_empty() || one.name.to_lowercase().contains(&search));
        let (mut some, mut goes_on) = (Vec::new(), false);
        for color in colors {
            if some.len() == self.drawn {
                goes_on = true;
                break;
            }
            some.push(color);
        }
        let recent = &core.prefs.recent_colors;
        let names_it = matches!(self.what, For::Key(..) | For::Shared(..));
        let bar_held = self.drag.as_ref().is_some_and(|(_, bar)| *bar);
        html! {
            div class="space-y-3" data-up=[bar_held.then(|| on(Msg::LetGo))] {
                div data-square role="slider" tabindex="0" dir="ltr" aria-label=(t.s("cp-area", "Saturation and brightness"))
                    aria-valuemin="0" aria-valuemax="100" aria-valuenow=(s)
                    aria-valuetext=(t.with("cp-area-value", "{{s}}% saturation, {{v}}% brightness", &[("s", &s), ("v", &v)]))
                    class="relative h-36 w-full cursor-crosshair touch-none rounded-app-sm"
                    style={ "background-color:hsl(" (short(hsv.h)) " 100% 50%);background-image:linear-gradient(to top,#000,transparent),linear-gradient(to right,#fff,transparent)" } {
                    span aria-hidden="true" class="pointer-events-none absolute size-3.5 -translate-x-1/2 -translate-y-1/2 rounded-full border-2 border-white shadow-[0_0_0_1px_rgb(0_0_0/0.6)]"
                        style={ "left:" (short(hsv.s * 100.0)) "%;top:" (short((1.0 - hsv.v) * 100.0)) "%" } {}
                }
                label class={ "block " (LABEL) } {
                    (t.s("cp-hue", "Hue"))
                    input type="range" dir="ltr" min="0" max="360" value=(kit::js::round(hsv.h)) data-input=(on(Msg::Hue("$value".into()))) data-down=(on(Msg::Hold))
                        class=(BAR) style="background:linear-gradient(to right,#f00,#ff0,#0f0,#0ff,#00f,#f0f,#f00)";
                }
                label class={ "block " (LABEL) } {
                    (t.s("cp-alpha", "Opacity")) " · " (percent(alpha / 255.0)) "%"
                    input type="range" dir="ltr" min="0" max="255" value=(short(alpha)) data-input=(on(Msg::Alpha("$value".into()))) data-down=(on(Msg::Hold))
                        class=(BAR)
                        style={ "background:linear-gradient(to right,transparent," (Rgba { a: 255.0, ..color }.css(1.0)) "),repeating-conic-gradient(var(--tf2-checker-b) 0 25%,var(--tf2-checker-a) 0 50%) 0 0/12px 12px" };
                }
                div class="flex gap-2" {
                    input value=(hex) spellcheck="false" autocomplete="off" aria-label=(t.s("cp-hex", "Hex or RGB value")) data-change=(on(Msg::Typed("$value".into())))
                        class={ (FIELD) "h-8 w-full font-mono" };
                    @if has_eyedropper() {
                        (Btn { icon: Some(icons::PIPETTE), label: Some(t.s("cp-eyedropper", "Pick a colour from the screen")), press: on(Msg::Eyedropper), ..Btn::default() }.html())
                    }
                }
                p class="font-mono text-[11px] text-app-text-dim" {
                    (color.literal()) " · "
                    (t.with("cp-contrast", "contrast {{dark}}:1 on black, {{light}}:1 on white", &[
                        ("dark", &tenths(color.over(BLACK).contrast(BLACK))), ("light", &tenths(color.over(WHITE).contrast(WHITE))),
                    ]))
                }
                @if !recent.is_empty() {
                    div data-key="recent" {
                        h4 class="tf2hud-panel-head mb-1" { (t.s("cp-recent", "Recent")) }
                        div class="flex flex-wrap gap-1" {
                            @for one in recent {
                                button type="button" data-key=(one) title=(one) aria-label=(one) data-do=(on(Msg::Set(one.clone()))) class=(FOUND) {
                                    (swatch(Rgba::typed(one), "size-full"))
                                }
                            }
                        }
                    }
                }
                div data-key="scheme" {
                    h4 class="tf2hud-panel-head mb-1" { (t.s("cp-scheme", "Scheme colours")) }
                    input type="search" value=(self.search) placeholder=(hint) aria-label=(hint) data-input=(on(Msg::Search("$value".into()))) class={ (FIELD) "h-8 w-full" };
                    div class="mt-2 grid max-h-32 grid-cols-9 gap-1 overflow-y-auto p-0.5 pointer-coarse:grid-cols-5" {
                        @for one in &some {
                            @let is = value.eq_ignore_ascii_case(&one.name);
                            button type="button" data-key=(one.name) title={ (one.name) (if one.alias { " → " } else { " · " }) (one.raw) } aria-label=(one.name)
                                aria-pressed=(if is { "true" } else { "false" }) data-do=(on(Msg::Set(one.name.clone())))
                                class={ (FOUND) "rounded-app-sm " (if is { "ring-2 ring-app-accent" } else { "" }) } {
                                (swatch(one.rgba, "size-full"))
                            }
                        }
                        @if goes_on { (more(self.drawn, &on(Msg::More))) }
                    }
                }
                @if names_it {
                    div data-key="new" class="flex gap-2" {
                        input value=(self.name) placeholder=(new) aria-label=(new) data-input=(on(Msg::Name("$value".into()))) data-enter=(on(Msg::Keep)) class={ (FIELD) "h-8 w-full" };
                        (Btn { icon: Some(icons::PLUS), text: t.s("cp-save-scheme", "Save"), off: self.name.is_empty(), press: on(Msg::Keep), ..Btn::default() }.html())
                    }
                }
            }
        }
    }

    fn fonts(&self, core: &Core, value: &str) -> Html {
        let t = t();
        let hint = t.s("font-search", "Search scheme fonts");
        let search = trim(&self.search).to_lowercase();
        let names = names(core.scheme());
        let mut all = names.fonts().iter().filter(|name| search.is_empty() || name.to_lowercase().contains(&search));
        let some: Vec<&String> = all.by_ref().take(self.drawn).collect();
        let high = core.view.screen().h;
        html! {
            div data-menu {
                input type="search" autocomplete="off" value=(self.search) placeholder=(hint) aria-label=(hint) data-input=(on(Msg::Search("$value".into()))) class={ (FIELD) "h-8 w-full" };
                div role="listbox" aria-label=(t.s("font-picker", "Font picker")) class="mt-2 max-h-72 space-y-0.5 overflow-y-auto" {
                    @for name in some {
                        @let is = name.eq_ignore_ascii_case(value);
                        @let face = face_of(core.scheme(), name, high);
                        button type="button" role="option" tabindex="-1" data-key=(name) aria-selected=(if is { "true" } else { "false" }) data-do=(on(Msg::Set(name.clone())))
                            class={ (LINE) (if is { "bg-app-accent-dim" } else { "" }) } {
                            span class="flex items-baseline justify-between gap-2 text-[11px] text-app-text-muted" {
                                span class="truncate font-semibold" { (name) }
                                @if let Some(face) = &face { span class="shrink-0 font-mono text-app-text-dim" { (kit::js::round(face.px)) "px" } }
                            }
                            @if let Some(face) = &face { (sample(&core.fonts, &face.def, face.px)) }
                        }
                    }
                    @if all.next().is_some() { (more(self.drawn, &on(Msg::More))) }
                }
            }
        }
    }
}

const LINE: &str =
    "block w-full rounded-app-sm px-2 py-1 text-start hover:bg-app-surface-hover focus-visible:bg-app-surface-hover ";

/// The game's faces, those of the HUD, and common ones of a system, each written in itself.
fn faces(core: &Core, value: &str) -> Html {
    let t = t();
    let custom = core.fonts.custom_names();
    let groups: [(&str, Vec<&str>); 3] = [
        (t.s("faces-bundled", "TF2 faces"), fonts::bundled().collect()),
        (t.s("faces-custom", "This HUD’s fonts"), custom),
        (t.s("faces-system", "System fonts"), fonts::system_names().collect()),
    ];
    html! {
        div data-menu role="listbox" aria-label=(t.s("browse-faces", "Browse typefaces")) class="max-h-80 space-y-2 overflow-y-auto" {
            @for (title, names) in groups.iter().filter(|(_, names)| !names.is_empty()) {
                div role="group" aria-label=(title) {
                    h4 class="tf2hud-panel-head mb-1" { (title) }
                    @for name in names {
                        @let is = name.eq_ignore_ascii_case(value);
                        button type="button" role="option" tabindex="-1" aria-selected=(if is { "true" } else { "false" }) data-do=(on(Msg::Set((*name).to_owned())))
                            class={ (LINE) (if is { "bg-app-accent-dim" } else { "" }) } {
                            span class="block text-[11px] text-app-text-muted" { (name) }
                            span class="block truncate text-lg text-app-text" style={ "font-family:" (core.fonts.family(name)) } { (fonts::sample(name).unwrap_or(SAMPLE)) }
                        }
                    }
                }
            }
        }
    }
}

/// The face a font has on a screen that high, or its last one.
pub fn face_of(scheme: &Scheme, name: &str, high: f64) -> Option<FontFace> {
    let mut faces = scheme.describe_font(name, high)?.faces;
    let at = faces.iter().position(|face| face.active).unwrap_or(faces.len().checked_sub(1)?);
    Some(faces.swap_remove(at))
}

/// Words in a face of the scheme, no larger than a line of a list has room for.
pub fn sample(fonts: &Fonts, def: &Font, px: f64) -> Html {
    let mut style = [
        "font-family:",
        &fonts.family(&def.name),
        ";font-weight:",
        &short(fonts::css_weight(def.weight)),
        ";font-size:",
        &short(px.clamp(11.0, 30.0)),
        "px;line-height:1.25",
    ]
    .concat();
    for (on, says) in [
        (def.italic, ";font-style:italic"),
        (def.underline, ";text-decoration:underline"),
        (def.dropshadow, ";text-shadow:1px 1px 0 rgb(0 0 0 / 0.85)"),
        (def.outline, ";-webkit-text-stroke:0.6px rgb(0 0 0 / 0.9)"),
    ] {
        if on {
            style.push_str(says);
        }
    }
    html! { span class="block truncate text-app-text" style=(style) { (fonts::sample(&def.name).unwrap_or(SAMPLE)) } }
}

/// Where a face comes from, in a word.
pub fn status(fonts: &Fonts, face: &str) -> Html {
    let t = t();
    let (hue, word) = match fonts.status(face, installed) {
        Status::Custom => (Hue::Success, t.s("font-custom", "custom file")),
        Status::Bundled => (Hue::Success, t.s("font-bundled", "TF2 face")),
        Status::System => (Hue::Neutral, t.s("font-system", "system font")),
        Status::Missing => (Hue::Danger, t.s("font-missing", "not installed")),
    };
    pill(hue, word)
}

/// Whether the device has a face. Where there is no device it has all.
#[cfg(not(target_arch = "wasm32"))]
fn installed(_: &str) -> bool {
    true
}
#[cfg(target_arch = "wasm32")]
use web::installed;

#[cfg(not(target_arch = "wasm32"))]
fn has_eyedropper() -> bool {
    false
}
#[cfg(target_arch = "wasm32")]
use web::has_eyedropper;

/// The names of the scheme's colours, for the fields that take one (`list="tf2hud-scheme-colors"`). Once in a panel.
pub fn name_list(core: &Core) -> Html {
    html! { datalist id="tf2hud-scheme-colors" { (names(core.scheme()).options()) } }
}

/// A colour as text, with a swatch that opens the picker, and what the text comes to.
pub fn color_field(core: &Core, picker: &Picker, what: &For, id: &str, label: &str, value: &str) -> Html {
    let t = t();
    let chain = core.scheme().color_chain(Some(value));
    let unknown = chain.kind == ColorKind::Unknown;
    let says = match (&chain.chain[..], chain.rgba) {
        _ if unknown => t.s("cp-unknown", "Not a colour or a scheme colour").to_owned(),
        ([names @ .., _], Some(color)) if !names.is_empty() => [&names.join(" → "), " → ", &color.literal()].concat(),
        (_, Some(color)) => color.hex(color.a < 255.0),
        _ => String::new(),
    };
    html! {
        div class="min-w-0 space-y-1" {
            div class="flex items-center gap-1.5" {
                button type="button" id=(id) aria-label=(t.with("cp-open", "Pick colour for {{label}}", &[("label", &label)])) aria-expanded=(if picker.is_open(id) { "true" } else { "false" })
                    data-do=(open(what.clone(), id)) class="size-8 shrink-0 pointer-coarse:size-11" {
                    (swatch(chain.rgba, "size-full"))
                }
                input list="tf2hud-scheme-colors" spellcheck="false" autocomplete="off" aria-label=(label) value=(value) data-input=(put(what)) class={ (FIELD) "h-8 w-full font-mono" };
            }
            @if !value.is_empty() {
                p class={ "truncate font-mono text-[11px] " (if unknown { "text-app-warning" } else { "text-app-text-dim" }) } { (says) }
            }
            (picker.view(core, id))
        }
    }
}

/// A font of the scheme: a button that opens the list of them, and how it looks.
pub fn font_field(core: &Core, picker: &Picker, what: &For, id: &str, label: &str, value: &str) -> Html {
    let t = t();
    let is_open = if picker.is_open(id) { "true" } else { "false" };
    let shown = if value.is_empty() { t.s("none", "(none)") } else { value };
    html! {
        div class="min-w-0 space-y-1" {
            button type="button" id=(id) aria-label={ (label) ": " (shown) } aria-haspopup="listbox" aria-expanded=(is_open) data-do=(open(what.clone(), id)) data-menu-button
                class="flex h-8 w-full items-center justify-between gap-2 rounded-app-sm border border-app-border-bright bg-app-bg px-2 text-start text-xs text-app-text hover:border-app-accent pointer-coarse:h-11" {
                span class="truncate" { (shown) }
                (icon(icons::CHEVRON_DOWN, "size-3.5 shrink-0 text-app-text-dim"))
            }
            @if !value.is_empty() {
                @match face_of(core.scheme(), value, core.view.screen().h) {
                    None => { p class="text-[11px] text-app-warning" { (t.with("font-unknown", "No scheme font named “{{name}}”", &[("name", &value)])) } }
                    Some(face) => {
                        div class="min-w-0 space-y-0.5" {
                            (sample(&core.fonts, &face.def, face.px))
                            p class="flex flex-wrap items-center gap-x-1.5 gap-y-0.5 text-[11px] text-app-text-dim" {
                                span class="font-mono" { (size_of(&face)) " · " (short(face.def.weight)) }
                                (status(&core.fonts, &face.def.name))
                            }
                        }
                    }
                }
            }
            (picker.view(core, id))
        }
    }
}

/// `Verdana · 24.8px (scales)`.
pub fn size_of(face: &FontFace) -> String {
    let scales = if face.proportional { [" (", t().s("font-scales", "scales"), ")"].concat() } else { String::new() };
    [&face.def.name, " · ", &short((face.px * 10.0).round() / 10.0), "px", &scales].concat()
}

/// A border of the scheme as the preview draws it, small.
pub fn border_swatch(scheme: &Scheme, border: &scheme::Border) -> Html {
    let colors = |layers: &[scheme::Layer]| {
        layers.iter().map(|layer| scheme.color(Some(&layer.color)).unwrap_or_default()).collect()
    };
    let op = scene::BorderOp {
        rect: tf2_hud::layout::Rect { x: 4.0, y: 4.0, w: 88.0, h: 40.0 },
        colors: scene::Sides {
            left: colors(&border.left),
            right: colors(&border.right),
            top: colors(&border.top),
            bottom: colors(&border.bottom),
        },
        border: border.clone(),
        scale: 1.0,
    };
    let mut lines = Vec::new();
    scene::paint::border_lines(&op, |line, color| lines.push((line, color)));
    html! {
        svg viewBox="0 0 96 48" width="96" height="48" aria-hidden="true" shape-rendering="crispEdges" class="shrink-0 rounded-app-sm bg-[rgb(60_70_80)]" {
            @for (line, color) in &lines {
                @if line.w > 0.0 && line.h > 0.0 {
                    rect x=(short(line.x)) y=(short(line.y)) width=(short(line.w)) height=(short(line.h)) fill=(color.css(1.0)) {}
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ORANGE: Hsv = Hsv { h: 30.0, s: 0.5, v: 0.8 };

    #[test]
    fn a_place_in_the_square_is_a_colour() {
        assert_eq!(at_place(ORANGE, 0.25, 0.25), Hsv { h: 30.0, s: 0.25, v: 0.75 });
        // The pointer may leave the square while it is held.
        assert_eq!(at_place(ORANGE, -3.0, 7.0), Hsv { h: 30.0, s: 0.0, v: 0.0 });
        assert_eq!(at_place(ORANGE, 2.0, -1.0), Hsv { h: 30.0, s: 1.0, v: 1.0 });
    }

    #[test]
    fn arrow_keys_step_and_stop_at_the_edge() {
        assert_eq!(at_key(ORANGE, "ArrowRight", false).map(|to| to.s), Some(0.52));
        assert_eq!(at_key(ORANGE, "ArrowDown", true).map(|to| percent(to.v)), Some("70".into()));
        assert_eq!(at_key(Hsv { s: 0.99, ..ORANGE }, "ArrowRight", true).map(|to| to.s), Some(1.0));
        assert_eq!(at_key(ORANGE, "Enter", false), None);
    }

    #[test]
    fn a_grey_keeps_the_hue_it_had() {
        let grey = Rgba { r: 128.0, g: 128.0, b: 128.0, a: 255.0 };
        assert_eq!((follow(ORANGE, grey).h, follow(ORANGE, grey).s), (30.0, 0.0));
        assert_eq!(follow(ORANGE, Rgba { r: 0.0, g: 0.0, b: 255.0, a: 255.0 }), Hsv { h: 240.0, s: 1.0, v: 1.0 });
    }

    #[test]
    fn words_for_numbers() {
        assert_eq!([tenths(21.0), tenths(1.04), tenths(4.56)], ["21.0", "1.0", "4.6"]);
        assert_eq!(plain_name("My colour-1.a é\"}"), "Mycolour-1.a");
    }
}
