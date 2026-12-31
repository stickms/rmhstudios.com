//! Paint (`PaintApp.tsx`): one Home ribbon and the File button. Pictures are PNG `data:` addresses in the sandbox,
//! saved to Pictures. The picture is drawn here (`paint/raster.rs`), one pixel for one of CSS, and shown on the
//! `canvas data-pixels`; a shape is shown on a copy until it is let go. The overlay takes the pointer.

pub(crate) mod glyphs;
mod raster;

use std::borrow::Cow;

use kit::{Html, Picture, Pixels};
use maud::html;
use serde::{Deserialize, Serialize, Serializer};

use self::glyphs::glyph;
use self::raster::{Bitmap, Cap, Point, Rgb, hex, rgb};
use crate::engine::apps::AppId;
use crate::engine::vfs::{self, Code, Kind, New, PICTURES, RECYCLE};
use crate::ui::app::{App, At, Ctx};
use crate::ui::desk::{Desk, is_image};
use crate::ui::icons::icon;
use crate::ui::sfx::Sfx;
use crate::ui::titles::app_title;

const BLANK: (u32, u32) = (640, 400);
const MAX_SIDE: u32 = 1600;
const MAX_HISTORY: usize = 30;
const SIZES: [u32; 4] = [1, 3, 5, 8];
/// The Windows 7 Paint palette, two rows of ten.
const PALETTE: [&str; 20] = [
    "#000000", "#7f7f7f", "#880015", "#ed1c24", "#ff7f27", "#fff200", "#22b14c", "#00a2e8", "#3f48cc", "#a349a4",
    "#ffffff", "#c3c3c3", "#b97a57", "#ffaec9", "#ffc90e", "#efe4b0", "#b5e61d", "#99d9ea", "#7092be", "#c8bfe7",
];
const CANNOT_READ: &str =
    "Paint cannot read this file. This is not a valid bitmap file, or its format is not currently supported.";
const QUOTA: &str =
    "There is not enough space on Local Disk (C:) to save this picture. Delete some files and try again.";

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Tool {
    Pencil,
    Brush,
    Eraser,
    Fill,
    Picker,
    Line,
    Rect,
    Ellipse,
}

impl Tool {
    fn freehand(self) -> bool {
        matches!(self, Self::Pencil | Self::Brush | Self::Eraser)
    }
    fn class(self) -> &'static str {
        match self {
            Self::Pencil => "ds-paint-overlay ds-paint-overlay--pencil",
            Self::Brush => "ds-paint-overlay ds-paint-overlay--brush",
            Self::Eraser => "ds-paint-overlay ds-paint-overlay--eraser",
            Self::Fill => "ds-paint-overlay ds-paint-overlay--fill",
            Self::Picker => "ds-paint-overlay ds-paint-overlay--picker",
            Self::Line => "ds-paint-overlay ds-paint-overlay--line",
            Self::Rect => "ds-paint-overlay ds-paint-overlay--rect",
            Self::Ellipse => "ds-paint-overlay ds-paint-overlay--ellipse",
        }
    }
}

/// What `data-drag` puts where the markup says `"$drag"`.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Stroke {
    pub phase: String,
    /// The pointer's x and y, the time, the canvas's left, top, right and bottom.
    pub at: Vec<f64>,
    pub shift: bool,
    /// 2 is the other button: colour 2.
    pub button: i16,
}

impl Serialize for Stroke {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        to.serialize_str("$drag")
    }
}

/// `"$hover"` in the markup: x, y, left, top, right and bottom; empty as the pointer leaves.
#[derive(Clone, Debug, Default, Deserialize)]
pub struct Hover(pub Vec<f64>);

impl Serialize for Hover {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        to.serialize_str("$hover")
    }
}

#[derive(Serialize, Deserialize)]
pub enum Msg {
    Ignore,
    FileMenu,
    CloseMenu,
    MenuKey(String),
    New,
    Open,
    Save,
    SaveAs,
    Key(String),
    Tool(Tool),
    Size(u32),
    Slot(u8),
    Colour(String),
    Colour2(String),
    FillShapes,
    Undo,
    Redo,
    Clear,
    Zoom,
    Draw(Stroke),
    Hover(Hover),
    Select(String),
    Chosen(String),
    OpenSelected,
    Name(String),
    SubmitName,
    Replace,
    KeepName,
    CancelDialog,
    SaveFirst,
    DontSave,
    #[serde(skip)]
    Loaded(String, String, Option<Picture>),
}

/// What waits for unsaved work to be dealt with.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Next {
    New,
    Open,
}

enum Dialog {
    Open(Option<String>),
    SaveAs { name: String, error: Option<String> },
    Overwrite { name: String, id: String },
    Unsaved(Next),
}

struct Drawing {
    tool: Tool,
    colour: Rgb,
    start: Point,
    last: Point,
}

pub struct Paint {
    picture: Bitmap,
    /// The picture with the shape being drawn.
    preview: Option<Bitmap>,
    version: u32,
    undo: Vec<Vec<u8>>,
    redo: Vec<Vec<u8>>,
    drawing: Option<Drawing>,
    tool: Tool,
    draw_tool: Tool,
    size: u32,
    colour1: String,
    colour2: String,
    slot: u8,
    fill: bool,
    zoom: u32,
    file: Option<String>,
    name: Option<String>,
    dirty: bool,
    /// The File menu, and the item the keyboard is on.
    menu: Option<usize>,
    dialog: Option<Dialog>,
    after_save: Option<Next>,
    at: Option<(i64, i64)>,
}

impl App for Paint {
    type Msg = Msg;

    fn open(ctx: &mut Ctx<Msg>) -> Self {
        let mut paint = Self {
            picture: Bitmap::new(BLANK.0, BLANK.1),
            preview: None,
            version: 0,
            undo: Vec::new(),
            redo: Vec::new(),
            drawing: None,
            tool: Tool::Pencil,
            draw_tool: Tool::Pencil,
            size: 3,
            colour1: "#000000".to_owned(),
            colour2: "#ffffff".to_owned(),
            slot: 1,
            fill: false,
            zoom: 1,
            file: None,
            name: None,
            dirty: false,
            menu: None,
            dialog: None,
            after_save: None,
            at: None,
        };
        if let Some(file) = ctx.param("file") {
            paint.load(&file, ctx);
        }
        paint.retitle(ctx);
        paint
    }

    fn update(&mut self, msg: Msg, ctx: &mut Ctx<Msg>) {
        match msg {
            Msg::Ignore => {}
            Msg::FileMenu => {
                self.menu = self.menu.is_none().then_some(0);
                focus_item(ctx);
            }
            Msg::CloseMenu => self.menu = None,
            Msg::MenuKey(key) => {
                let Some(at) = self.menu else { return };
                match key.as_str() {
                    "arrowdown" => self.menu = Some((at + 1) % 4),
                    "arrowup" => self.menu = Some((at + 3) % 4),
                    "home" => self.menu = Some(0),
                    "end" => self.menu = Some(3),
                    _ => self.menu = None,
                }
                focus_item(ctx);
            }
            Msg::New => self.ask(Next::New),
            Msg::Open => self.ask(Next::Open),
            Msg::Save => self.save(ctx),
            Msg::SaveAs => self.save_as(ctx),
            Msg::Key(key) => {
                if self.dialog.is_none() && self.menu.is_none() {
                    match key.as_str() {
                        "ctrl+z" => self.step(false),
                        "ctrl+y" | "ctrl+shift+z" => self.step(true),
                        "ctrl+s" => self.save(ctx),
                        "ctrl+n" => self.ask(Next::New),
                        "ctrl+o" => self.ask(Next::Open),
                        _ => {}
                    }
                }
            }
            Msg::Tool(tool) => {
                self.tool = tool;
                if tool != Tool::Picker {
                    self.draw_tool = tool;
                }
                ctx.sfx(Sfx::Tick);
            }
            Msg::Size(size) => self.size = size,
            Msg::Slot(slot) => self.slot = slot,
            Msg::Colour(colour) if self.slot == 1 => self.colour1 = colour,
            Msg::Colour(colour) | Msg::Colour2(colour) => self.colour2 = colour,
            Msg::FillShapes => self.fill = !self.fill,
            Msg::Undo => self.step(false),
            Msg::Redo => self.step(true),
            Msg::Clear => {
                self.snapshot();
                self.picture.clear();
                self.changed();
            }
            Msg::Zoom => self.zoom = if self.zoom == 1 { 2 } else { 1 },
            Msg::Draw(stroke) => self.draw(&stroke),
            Msg::Hover(Hover(at)) => {
                // x, y, then the canvas's box.
                let point = at.get(..2).zip(at.get(2..6)).and_then(|(p, canvas)| self.point(p, canvas));
                self.at = point.map(|(x, y)| (x.floor() as i64, y.floor() as i64));
            }
            Msg::Select(id) => self.dialog = Some(Dialog::Open(Some(id))),
            Msg::Chosen(id) => {
                self.dialog = None;
                self.load(&id, ctx);
            }
            Msg::OpenSelected => {
                if let Some(Dialog::Open(Some(id))) = self.dialog.take() {
                    self.load(&id, ctx);
                }
            }
            Msg::Name(name) => self.dialog = Some(Dialog::SaveAs { name, error: None }),
            Msg::SubmitName => {
                if let Some(Dialog::SaveAs { name, .. }) = &self.dialog {
                    let name = name.clone();
                    self.confirm_name(&name, ctx);
                }
            }
            Msg::Replace => {
                if let Some(Dialog::Overwrite { name, id }) = &self.dialog {
                    let (name, id) = (name.clone(), id.clone());
                    self.write_to(&id, name, ctx);
                }
            }
            Msg::KeepName => {
                if let Some(Dialog::Overwrite { name, .. }) = &self.dialog {
                    self.dialog = Some(Dialog::SaveAs { name: name.clone(), error: None });
                }
            }
            Msg::CancelDialog => {
                (self.dialog, self.after_save) = (None, None);
            }
            Msg::SaveFirst => {
                if let Some(Dialog::Unsaved(next)) = self.dialog {
                    (self.dialog, self.after_save) = (None, Some(next));
                    self.save(ctx);
                }
            }
            Msg::DontSave => {
                if let Some(Dialog::Unsaved(next)) = self.dialog {
                    self.dialog = None;
                    self.go_on(next);
                }
            }
            Msg::Loaded(id, name, picture) => match picture {
                Some(picture) => {
                    self.reset(Bitmap::over_white(picture.width, picture.height, &picture.rgba));
                    (self.file, self.name) = (Some(id), Some(name));
                }
                None => cannot_read(ctx),
            },
        }
        self.retitle(ctx);
    }

    fn view(&self, at: &At<Msg>) -> Html {
        let t = at.t;
        let (w, h) = (self.picture.width, self.picture.height);
        let sheet = format!("width:{}px;height:{}px", w * self.zoom, h * self.zoom);
        let file = t.s("paint-file", "File");
        let menu_open = self.menu.is_some();
        let ignore = menu_open.then(|| at.act(Msg::Ignore));
        let tool_button = |tool: Tool, label: &str, inside: &'static str| {
            html! {
                button type="button" class=(if self.tool == tool { "ds-paint-tool is-on" } else { "ds-paint-tool" })
                    aria-pressed=(if self.tool == tool { "true" } else { "false" }) aria-label=(label) title=(label)
                    data-do=(at.act(Msg::Tool(tool))) { (glyph(inside, 16)) }
            }
        };
        let edit_button = |msg: Msg, label: &str, inside: &'static str, off: bool| {
            html! {
                button type="button" class="ds-paint-tool" aria-label=(label) title=(label) disabled[off]
                    data-do=(at.act(msg)) { (glyph(inside, 16)) }
            }
        };
        let slot = |n: u8, class: &str, colour: &str, label: &str| {
            html! {
                button type="button" class=(if self.slot == n { "ds-paint-slot is-on" } else { "ds-paint-slot" })
                    aria-pressed=(if self.slot == n { "true" } else { "false" }) data-do=(at.act(Msg::Slot(n))) {
                    span class=(class) style={ "background:" (colour) } aria-hidden="true" {}
                    span { (label) }
                }
            }
        };
        let group = |label: &str, inside: Html| {
            html! {
                div class="ds-paint-group" {
                    (inside)
                    span class="ds-paint-grouplabel" { (label) }
                }
            }
        };
        html! {
            div class="ds-paint" tabindex="-1" data-down=[menu_open.then(|| at.act(Msg::CloseMenu))]
                data-listen="ctrl+z ctrl+y ctrl+shift+z ctrl+s ctrl+n ctrl+o"
                data-keydown=(at.act(Msg::Key("$key".into()))) {
                div class="ds-paint-tabs" {
                    button type="button" class="ds-paint-filebtn" aria-haspopup="menu"
                        aria-expanded=(if menu_open { "true" } else { "false" }) data-down=[ignore.as_deref()]
                        data-do=(at.act(Msg::FileMenu)) { (file) }
                    span class="ds-paint-tablabel" { (t.s("paint-home", "Home")) }
                }
                div class="ds-paint-ribbon" role="toolbar" aria-label=(t.s("paint-ribbon", "Home")) {
                    (group(t.s("paint-group-edit", "Edit"), html! {
                        div class="ds-paint-grouprow" {
                            (edit_button(Msg::Undo, t.s("paint-undo", "Undo (Ctrl+Z)"), glyphs::UNDO_2,
                                self.undo.is_empty()))
                            (edit_button(Msg::Redo, t.s("paint-redo", "Redo (Ctrl+Y)"), glyphs::REDO_2,
                                self.redo.is_empty()))
                            (edit_button(Msg::Clear, t.s("paint-clear", "Clear"), glyphs::TRASH_2, false))
                        }
                    }))
                    (group(t.s("paint-group-tools", "Tools"), html! {
                        div class="ds-paint-grouprow ds-paint-grouprow--wrap" {
                            (tool_button(Tool::Pencil, t.s("paint-tool-pencil", "Pencil"), glyphs::PENCIL))
                            (tool_button(Tool::Brush, t.s("paint-tool-brush", "Brush"), glyphs::BRUSH))
                            (tool_button(Tool::Eraser, t.s("paint-tool-eraser", "Eraser"), glyphs::ERASER))
                            (tool_button(Tool::Fill, t.s("paint-tool-fill", "Fill with color"), glyphs::PAINT_BUCKET))
                            (tool_button(Tool::Picker, t.s("paint-tool-picker", "Color picker"), glyphs::PIPETTE))
                        }
                    }))
                    (group(t.s("paint-group-shapes", "Shapes"), html! {
                        div class="ds-paint-grouprow" {
                            (tool_button(Tool::Line, t.s("paint-shape-line", "Line"), glyphs::SLASH))
                            (tool_button(Tool::Rect, t.s("paint-shape-rect", "Rectangle"), glyphs::SQUARE))
                            (tool_button(Tool::Ellipse, t.s("paint-shape-ellipse", "Oval"), glyphs::CIRCLE))
                            label class="ds-paint-check" {
                                input type="checkbox" checked[self.fill] data-do=(at.act(Msg::FillShapes));
                                (t.s("paint-fill-shapes", "Fill"))
                            }
                        }
                    }))
                    (group(t.s("paint-group-size", "Size"), html! {
                        div class="ds-paint-grouprow" {
                            @for s in SIZES {
                                @let label = t.with("paint-size-px", "{{n}} px", &[("n", &s.to_string())]);
                                button type="button"
                                    class=(if self.size == s { "ds-paint-size is-on" } else { "ds-paint-size" })
                                    aria-pressed=(if self.size == s { "true" } else { "false" }) aria-label=(label)
                                    title=(label) data-do=(at.act(Msg::Size(s))) {
                                    span class="ds-paint-sizebar" style={ "height:" (s) "px" } aria-hidden="true" {}
                                }
                            }
                        }
                    }))
                    (group(t.s("paint-group-colors", "Colors"), html! {
                        div class="ds-paint-grouprow" {
                            (slot(1, "ds-paint-chip ds-paint-chip--big", &self.colour1, t.s("paint-color1", "Color 1")))
                            (slot(2, "ds-paint-chip", &self.colour2, t.s("paint-color2", "Color 2")))
                            div class="ds-paint-palette" {
                                @for colour in PALETTE {
                                    button type="button" class="ds-paint-swatch" style={ "background:" (colour) }
                                        aria-label=(colour) title=(colour)
                                        data-do=(at.act(Msg::Colour(colour.to_owned())))
                                        data-context=(at.act(Msg::Colour2(colour.to_owned()))) {}
                                }
                            }
                            label class="ds-paint-edit" {
                                (icon("paint", 22))
                                span { (t.s("paint-edit-colors", "Edit colors")) }
                                input type="color" class="ds-paint-colorinput"
                                    value=(if self.slot == 1 { &self.colour1 } else { &self.colour2 })
                                    data-input=(at.act(Msg::Colour("$value".into())));
                            }
                        }
                    }))
                }
                div class="ds-paint-scroll" {
                    div class="ds-paint-sheet" data-jelly-zone="playfield" style=(sheet) {
                        canvas class="ds-paint-canvas" style=(sheet) aria-hidden="true" data-pixels=(at.win.id) {}
                        canvas class=(self.tool.class()) style=(sheet) role="img"
                            aria-label=(t.s("paint-canvas", "Drawing canvas"))
                            data-drag=(at.act(Msg::Draw(Stroke::default()))) data-drag-other
                            data-hover=(at.act(Msg::Hover(Hover::default())))
                            data-context=(at.act(Msg::Ignore)) {}
                    }
                }
                div class="ds-paint-status" {
                    span class="ds-paint-statuscell" aria-live="off" {
                        @if let Some((x, y)) = self.at { (x) ", " (y) "px" }
                    }
                    span class="ds-paint-statuscell" {
                        (t.with("paint-dims", "{{w}} × {{h}}px", &[("w", &w.to_string()), ("h", &h.to_string())]))
                    }
                    span class="ds-paint-statusgrow" {}
                    @let percent = (self.zoom * 100).to_string();
                    button type="button" class="ds-paint-zoom" data-do=(at.act(Msg::Zoom))
                        aria-label=(t.with("paint-zoom-toggle", "Zoom: {{n}}%", &[("n", &percent)])) { (percent) "%" }
                }
                @if let Some(on) = self.menu { (self.file_menu(at, on)) }
                @if let Some(dialog) = &self.dialog { (self.dialog_view(at, dialog)) }
            }
        }
    }

    fn pixels(&self) -> Option<Pixels<'_>> {
        let shown = self.preview.as_ref().unwrap_or(&self.picture);
        Some(Pixels { width: shown.width, height: shown.height, version: self.version, rgba: &shown.rgba })
    }
}

fn focus_item<M: 'static>(ctx: &mut Ctx<M>) {
    ctx.focus(".ds-os-win--active .ds-paint .ds-menu7-item[tabindex=\"0\"]");
}

fn cannot_read(ctx: &mut Ctx<Msg>) {
    let text = ctx.desk.words().s("paint-cannot-read", CANNOT_READ).to_owned();
    ctx.message("error", None, &text);
}

/// The pictures there are to open: Pictures first, then by folder and name. With each, the folder's path.
fn pictures(desk: &Desk) -> Vec<(&vfs::Node, String)> {
    let files = &desk.os.vfs;
    let mut all: Vec<_> = files
        .values()
        .filter(|n| is_image(n) && n.parent.as_deref() != Some(RECYCLE))
        .filter(|n| n.content.as_deref().is_some_and(|c| c.starts_with("data:image/")))
        .map(|n| (n, n.parent.as_deref().map(|p| vfs::path_of(files, p)).unwrap_or_default()))
        .collect();
    all.sort_by_cached_key(|(n, path)| {
        (n.parent.as_deref() != Some(PICTURES), path.to_lowercase(), n.name.to_lowercase())
    });
    all
}

impl Paint {
    fn shown_name<'a>(&'a self, desk: &Desk) -> Cow<'a, str> {
        match &self.name {
            Some(name) => Cow::Borrowed(name.as_str()),
            None => Cow::Owned(desk.words().s("paint-untitled", "Untitled").to_owned()),
        }
    }

    fn retitle(&self, ctx: &mut Ctx<Msg>) {
        let name = self.shown_name(ctx.desk);
        let star = if self.dirty { "*" } else { "" };
        let title =
            ctx.desk.words().with("paint-title", "{{star}}{{name}} - Paint", &[("star", &star), ("name", &name)]);
        let title = title.into_owned();
        ctx.title(title);
    }

    fn load(&mut self, id: &str, ctx: &mut Ctx<Msg>) {
        let node = ctx.desk.os.vfs.get(id).filter(|n| n.kind == Kind::File);
        let read = node.and_then(|n| {
            let content = n.content.as_deref().filter(|c| c.starts_with("data:image/"))?;
            Some((n.name.clone(), content.to_owned()))
        });
        let Some((name, content)) = read else {
            cannot_read(ctx);
            return;
        };
        let id = id.to_owned();
        ctx.picture(&content, MAX_SIDE, BLANK, move |picture| Msg::Loaded(id, name, picture));
    }

    fn changed(&mut self) {
        self.version = self.version.wrapping_add(1);
        self.dirty = true;
    }

    fn reset(&mut self, picture: Bitmap) {
        self.picture = picture;
        (self.preview, self.drawing, self.dirty) = (None, None, false);
        self.undo.clear();
        self.redo.clear();
        self.version = self.version.wrapping_add(1);
    }

    fn snapshot(&mut self) {
        self.remember(self.picture.rgba.clone());
    }

    fn remember(&mut self, before: Vec<u8>) {
        self.undo.push(before);
        if self.undo.len() > MAX_HISTORY {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    fn step(&mut self, forward: bool) {
        let (from, to) = if forward { (&mut self.redo, &mut self.undo) } else { (&mut self.undo, &mut self.redo) };
        let Some(other) = from.pop() else { return };
        to.push(std::mem::replace(&mut self.picture.rgba, other));
        self.changed();
    }

    /// Unsaved work is asked about first.
    fn ask(&mut self, next: Next) {
        self.menu = None;
        if self.dirty {
            self.dialog = Some(Dialog::Unsaved(next));
        } else {
            self.go_on(next);
        }
    }

    fn go_on(&mut self, next: Next) {
        match next {
            Next::New => {
                self.reset(Bitmap::new(BLANK.0, BLANK.1));
                (self.file, self.name) = (None, None);
            }
            Next::Open => self.dialog = Some(Dialog::Open(None)),
        }
    }

    fn save(&mut self, ctx: &mut Ctx<Msg>) {
        self.menu = None;
        let node = self.file.as_ref().and_then(|id| ctx.desk.os.vfs.get(id));
        let own = node
            .filter(|n| n.kind == Kind::File && n.parent.as_deref() != Some(RECYCLE) && vfs::ext(&n.name) == "png")
            .map(|n| (n.id.clone(), n.name.clone()));
        match own {
            Some((id, name)) => self.write_to(&id, name, ctx),
            None => self.save_as(ctx),
        }
    }

    fn save_as(&mut self, ctx: &mut Ctx<Msg>) {
        self.menu = None;
        let shown = self.shown_name(ctx.desk);
        let base = match &self.name {
            Some(_) => shown.rsplit_once('.').map_or(&*shown, |(base, _)| base),
            None => &shown,
        };
        self.dialog = Some(Dialog::SaveAs { name: [base, ".png"].concat(), error: None });
    }

    fn png(&self) -> Option<String> {
        kit::pictures::png(self.picture.width, self.picture.height, &self.picture.rgba)
    }

    fn report(&mut self, error: &vfs::Error, ctx: &mut Ctx<Msg>) {
        self.after_save = None;
        let text = match error.code {
            Code::Quota => ctx.desk.words().s("paint-quota", QUOTA).to_owned(),
            _ => error.message.clone(),
        };
        ctx.message("error", None, &text);
    }

    fn saved(&mut self, id: String, name: String, ctx: &mut Ctx<Msg>) {
        (self.file, self.name, self.dirty, self.dialog) = (Some(id), Some(name), false, None);
        ctx.sfx(Sfx::Pop);
        if let Some(next) = self.after_save.take() {
            self.go_on(next);
        }
    }

    fn write_to(&mut self, id: &str, name: String, ctx: &mut Ctx<Msg>) {
        let Some(url) = self.png() else { return };
        let now = ctx.desk.now;
        match vfs::write(&mut ctx.desk.os.vfs, id, url, now) {
            Ok(()) => self.saved(id.to_owned(), name, ctx),
            Err(error) => self.report(&error, ctx),
        }
    }

    fn confirm_name(&mut self, raw: &str, ctx: &mut Ctx<Msg>) {
        let mut name = match vfs::validate(raw) {
            Ok(name) => name,
            Err(error) => {
                self.dialog = Some(Dialog::SaveAs { name: raw.to_owned(), error: Some(error.message) });
                return;
            }
        };
        match vfs::ext(&name).as_str() {
            "" => name.push_str(".png"),
            "png" => {}
            _ => {
                let base = name.rsplit_once('.').map_or(&*name, |(base, _)| base);
                name = [base, ".png"].concat();
            }
        }
        let lower = name.to_lowercase();
        let clash =
            ctx.desk.os.vfs.values().find(|n| n.parent.as_deref() == Some(PICTURES) && n.name.to_lowercase() == lower);
        if let Some(clash) = clash {
            self.dialog = Some(if clash.kind == Kind::File {
                Dialog::Overwrite { name: clash.name.clone(), id: clash.id.clone() }
            } else {
                let taken = "A folder with that name already exists. Choose another name.";
                let error = ctx.desk.words().s("paint-name-taken", taken).to_owned();
                Dialog::SaveAs { name, error: Some(error) }
            });
            return;
        }
        let Some(url) = self.png() else { return };
        let new = New { name, kind: Kind::File, content: Some(url), target: None };
        let (files, ids) = ctx.desk.files();
        let made = vfs::create(files, PICTURES, new, ids)
            .map(|id| (files.get(&id).map(|n| n.name.clone()).unwrap_or_default(), id));
        match made {
            Ok((name, id)) => self.saved(id, name, ctx),
            Err(error) => {
                self.dialog = None;
                self.report(&error, ctx);
            }
        }
    }

    /// Where on the picture the pointer is: `xy` in the window, `on` the canvas's left, top, right and bottom.
    fn point(&self, xy: &[f64], on: &[f64]) -> Option<Point> {
        let (&[x, y], &[left, top, right, bottom]) = (xy, on) else { return None };
        let wide = if right > left { right - left } else { 1.0 };
        let tall = if bottom > top { bottom - top } else { 1.0 };
        let (w, h) = (f64::from(self.picture.width), f64::from(self.picture.height));
        Some(((x - left) * w / wide, (y - top) * h / tall))
    }

    fn draw(&mut self, stroke: &Stroke) {
        // `data-drag`'s own order: the pointer, the time, the box, the window's size.
        let at = stroke.at.get(..2).zip(stroke.at.get(3..7));
        let Some(p) = at.and_then(|(p, canvas)| self.point(p, canvas)) else { return };
        self.at = Some((p.0.floor() as i64, p.1.floor() as i64));
        match stroke.phase.as_str() {
            "down" => self.press(p, stroke.button == 2),
            phase => {
                let Some(mut drawing) = self.drawing.take() else { return };
                let up = phase == "up";
                if drawing.tool.freehand() {
                    if !up {
                        self.segment(drawing.tool, drawing.last, p, drawing.colour);
                        self.changed();
                        drawing.last = p;
                        self.drawing = Some(drawing);
                    }
                    return;
                }
                self.version = self.version.wrapping_add(1);
                if !up {
                    let mut preview = self.picture.clone();
                    self.shape(&mut preview, &drawing, p, stroke.shift);
                    (self.preview, drawing.last) = (Some(preview), p);
                    self.drawing = Some(drawing);
                } else if p == drawing.start {
                    // Nothing drawn: the snapshot taken on the press goes.
                    self.preview = None;
                    self.undo.pop();
                } else {
                    self.preview = None;
                    let mut picture = std::mem::replace(&mut self.picture, Bitmap::new(0, 0));
                    self.shape(&mut picture, &drawing, p, stroke.shift);
                    self.picture = picture;
                    self.changed();
                }
            }
        }
    }

    fn press(&mut self, p: Point, other: bool) {
        self.menu = None;
        let colour = rgb(if other { &self.colour2 } else { &self.colour1 });
        match self.tool {
            Tool::Fill => {
                let before = self.picture.rgba.clone();
                if self.picture.flood(p.0.floor() as i64, p.1.floor() as i64, colour) {
                    self.remember(before);
                    self.changed();
                }
            }
            Tool::Picker => {
                let found = hex(self.picture.at(p));
                if other {
                    self.colour2 = found;
                } else {
                    self.colour1 = found;
                }
                self.tool = self.draw_tool;
            }
            tool => {
                self.snapshot();
                let colour = if tool == Tool::Eraser { rgb(&self.colour2) } else { colour };
                self.drawing = Some(Drawing { tool, colour, start: p, last: p });
                if tool.freehand() {
                    self.segment(tool, p, p, colour);
                    self.changed();
                }
            }
        }
    }

    fn segment(&mut self, tool: Tool, a: Point, b: Point, colour: Rgb) {
        let size = f64::from(self.size);
        let (width, cap) = match tool {
            Tool::Brush => (size * 3.0, Cap::Round),
            Tool::Eraser => ((size * 4.0).max(4.0), Cap::Square),
            _ => (size, Cap::Round),
        };
        self.picture.line(a, b, width, cap, colour);
    }

    fn shape(&self, on: &mut Bitmap, drawing: &Drawing, mut b: Point, shift: bool) {
        let a = drawing.start;
        if shift && drawing.tool != Tool::Line {
            let side = (b.0 - a.0).abs().max((b.1 - a.1).abs());
            let way = |d: f64| if d < 0.0 { -side } else { side };
            b = (a.0 + way(b.0 - a.0), a.1 + way(b.1 - a.1));
        }
        let width = f64::from(self.size);
        // The other of the two colours.
        let inside = self.fill.then(|| {
            let first = rgb(&self.colour1);
            if drawing.colour == first { rgb(&self.colour2) } else { first }
        });
        match drawing.tool {
            Tool::Line => on.line(a, b, width, Cap::Round, drawing.colour),
            Tool::Rect => on.rect(a, b, width, drawing.colour, inside),
            _ => on.ellipse(a, b, width, drawing.colour, inside),
        }
    }

    fn file_menu(&self, at: &At<Msg>, on: usize) -> Html {
        let t = at.t;
        let items = [
            (t.s("paint-new", "New"), Msg::New, Some(glyphs::FILE_PLUS), Some("Ctrl+N")),
            (t.s("paint-open", "Open"), Msg::Open, Some(glyphs::FOLDER_OPEN), Some("Ctrl+O")),
            (t.s("paint-save", "Save"), Msg::Save, Some(glyphs::SAVE), Some("Ctrl+S")),
            (t.s("paint-save-as", "Save as"), Msg::SaveAs, None, None),
        ];
        html! {
            div class="ds ds-menu7" role="menu" aria-label=(t.s("paint-file", "File"))
                style="position:absolute;left:4px;top:26px" data-down=(at.act(Msg::Ignore))
                data-listen="escape arrowup arrowdown home end tab"
                data-keydown=(at.act(Msg::MenuKey("$key".into()))) {
                @for (i, (label, msg, inside, hint)) in items.into_iter().enumerate() {
                    button type="button" role="menuitem" class="ds-menu7-item"
                        tabindex=(if i == on { "0" } else { "-1" }) data-do=(at.act(msg)) {
                        span class="ds-menu7-icon" aria-hidden="true" {
                            @if let Some(inside) = inside { (glyph(inside, 14)) }
                        }
                        span class="ds-menu7-label" { (label) }
                        @if let Some(hint) = hint { span class="ds-menu7-hint" { (hint) } }
                    }
                }
            }
        }
    }

    fn dialog_view(&self, at: &At<Msg>, dialog: &Dialog) -> Html {
        let t = at.t;
        let cancel = t.s("paint-cancel", "Cancel");
        let button = |msg: Msg, label: &str, off: bool| {
            html! { button type="button" class="ds-btn7" disabled[off] data-do=(at.act(msg)) { (label) } }
        };
        let asking = |label: &str, mark: &str, text: &str, buttons: Html| {
            html! {
                div class="ds-paint-modal" role="alertdialog" aria-modal="true" aria-label=(label) {
                    div class="ds-paint-dialog ds-paint-dialog--msg" {
                        div class="ds-paint-msg" { (icon(mark, 36)) p { (text) } }
                        div class="ds-paint-dialogbtns" { (buttons) }
                    }
                }
            }
        };
        match dialog {
            Dialog::Open(selected) => {
                let open = t.s("paint-open", "Open");
                let all = pictures(at.desk);
                html! {
                    div class="ds-paint-modal" role="dialog" aria-modal="true" aria-label=(open) {
                        div class="ds-paint-dialog" {
                            div class="ds-paint-dialogtitle" { (open) }
                            @if all.is_empty() {
                                p class="ds-paint-empty" {
                                    (t.s("paint-no-pictures", "There are no pictures to open yet."))
                                }
                            } @else {
                                div class="ds-paint-filelist" {
                                    @for (node, place) in &all {
                                        @let on = selected.as_deref() == Some(node.id.as_str());
                                        button type="button" data-key=(node.id)
                                            class=(if on { "ds-paint-fileitem is-on" } else { "ds-paint-fileitem" })
                                            aria-pressed=(if on { "true" } else { "false" })
                                            data-do=(at.act(Msg::Select(node.id.clone())))
                                            data-twice=(at.act(Msg::Chosen(node.id.clone()))) {
                                            (icon("image", 20))
                                            span class="ds-paint-filename" { (node.name) }
                                            span class="ds-paint-filewhere" { (place) }
                                        }
                                    }
                                }
                            }
                            div class="ds-paint-dialogbtns" {
                                (button(Msg::OpenSelected, open, selected.is_none()))
                                (button(Msg::CancelDialog, cancel, false))
                            }
                        }
                    }
                }
            }
            Dialog::SaveAs { name, error } => {
                let title = t.s("paint-save-as", "Save as");
                let path = vfs::path_of(&at.desk.os.vfs, PICTURES);
                html! {
                    div class="ds-paint-modal" role="dialog" aria-modal="true" aria-label=(title) {
                        form class="ds-paint-dialog" data-submit=(at.act(Msg::SubmitName)) {
                            div class="ds-paint-dialogtitle" { (title) }
                            p class="ds-paint-where" {
                                (t.with("paint-save-in", "Save in: {{path}}", &[("path", &path)]))
                            }
                            label class="ds-paint-field" {
                                span { (t.s("paint-file-name", "File name:")) }
                                input type="text" value=(name) aria-invalid=[error.as_ref().map(|_| "true")]
                                    data-input=(at.act(Msg::Name("$value".into())));
                            }
                            p class="ds-paint-where" { (t.s("paint-save-type", "Save as type: PNG (*.png)")) }
                            @if let Some(error) = error { p class="ds-paint-error" role="alert" { (error) } }
                            div class="ds-paint-dialogbtns" {
                                button type="submit" class="ds-btn7" { (t.s("paint-save", "Save")) }
                                (button(Msg::CancelDialog, cancel, false))
                            }
                        }
                    }
                }
            }
            Dialog::Overwrite { name, .. } => asking(
                t.s("paint-confirm-save-as", "Confirm Save As"),
                "warning",
                &t.with("paint-overwrite", "{{name}} already exists. Do you want to replace it?", &[("name", name)]),
                html! {
                    (button(Msg::Replace, t.s("paint-yes", "Yes"), false))
                    (button(Msg::KeepName, t.s("paint-no", "No"), false))
                },
            ),
            Dialog::Unsaved(_) => asking(
                app_title(t, AppId::Paint),
                "question",
                &t.with(
                    "paint-save-changes",
                    "Do you want to save changes to {{name}}?",
                    &[("name", &self.shown_name(at.desk))],
                ),
                html! {
                    (button(Msg::SaveFirst, t.s("paint-save", "Save"), false))
                    (button(Msg::DontSave, t.s("paint-dont-save", "Don’t Save"), false))
                    (button(Msg::CancelDialog, cancel, false))
                },
            ),
        }
    }
}
