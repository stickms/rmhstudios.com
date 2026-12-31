//! The HUD's fonts, sounds and textures (`AssetsPanel.tsx`), and the dialog that puts picked files in their places
//! (`UploadDialog` of `dialogs.tsx`).

use std::collections::BTreeMap;

use kit::{Cx, Html, act, html};
use serde::{Deserialize, Serialize};
use tf2_hud::assets::{ttf, vtf};
use tf2_hud::project::paths::{Kind as Is, clean, ext, file_name, is_text, kind, most_bytes};
use tf2_hud::project::text::decode;
use tf2_hud::project::{File, Sha1};
use tf2_hud::scheme::register_font;
use tf2_ui::{
    Btn, FIELD, Hue, IconBtn, Kind, Modal, Number, Size, Tab, Tabs, Tone, empty_note, icons, panel_head, pill, t, typed,
};

use crate::Msg as All;
use crate::core::{Core, SCHEME};
use crate::files::{self, Kept, Same};

#[cfg(target_arch = "wasm32")]
pub(crate) mod web;

/// Files that are listed at first, and as many more each time their end comes near.
const PART: usize = 60;
const TABS: &str = "asset-type";

/// Where the bytes of a picked file lie until they are placed.
pub fn picked(at: usize) -> String {
    ["picked:", &at.to_string()].concat()
}

// Files from outside.

struct New {
    name: String,
    size: f64,
    /// Where it goes.
    to: String,
}

/// Picked files, and where each is to go.
#[derive(Default)]
pub struct Upload(Vec<New>);

#[derive(Serialize, Deserialize)]
pub enum Up {
    To(usize, String),
    Add,
    Away,
}

/// Where a file of this name belongs in a HUD.
fn place(name: &str) -> String {
    let name = name.split_whitespace().collect::<Vec<_>>().join("_").to_lowercase();
    let folder = match (kind(&name), ext(&name).as_str()) {
        (Is::Font, _) => "resource/",
        (Is::Sound, _) => "sound/ui/",
        (Is::Image, _) => "materials/vgui/custom/",
        (_, "res") => "resource/ui/",
        (_, "txt") => "scripts/",
        _ => "resource/",
    };
    [folder, &name].concat()
}

impl Upload {
    /// Their names and sizes, as the browser's part says them.
    pub fn picked(&mut self, data: &str) {
        let all: Vec<(String, f64)> = kit::json::read(data).unwrap_or_default();
        self.0 = all.into_iter().map(|(name, size)| New { to: place(&name), name, size }).collect();
    }

    pub fn update(&mut self, msg: Up, core: &mut Core, cx: &mut Cx<All>) {
        match msg {
            Up::To(at, to) => {
                if let Some(new) = self.0.get_mut(at) {
                    new.to = to;
                }
            }
            Up::Add => self.add(core, cx),
            Up::Away => {
                for at in 0..std::mem::take(&mut self.0).len() {
                    crate::io::take(&picked(at));
                }
            }
        }
    }

    fn add(&mut self, core: &mut Core, cx: &mut Cx<All>) {
        let t = t();
        let mut added = 0;
        for (at, New { name, size, to }) in std::mem::take(&mut self.0).into_iter().enumerate() {
            let bytes = crate::io::take(&picked(at));
            let Some(path) = clean(&to) else {
                core.say(cx, Tone::Error, t.with("bad-path", "Invalid path: {{path}}", &[("path", &to)]));
                continue;
            };
            let most = most_bytes(&path);
            // One that is larger than any may be was not read.
            let Some(bytes) = bytes.filter(|_| size <= most as f64) else {
                let mb = kit::js::round(most as f64 / 1_048_576.0);
                let why = "{{name}} is larger than {{mb}} MB, the limit for that file type";
                core.say(cx, Tone::Error, t.with("too-big-for-type", why, &[("name", &name), ("mb", &mb)]));
                continue;
            };
            if is_text(&path) {
                core.create(cx, &path, &decode(&bytes));
            } else {
                write(core, cx, &path, &bytes);
            }
            added += 1;
        }
        if added > 0 {
            core.say(
                cx,
                Tone::Success,
                t.count("uploaded", "{{count}} file(s) added", "{{count}} file(s) added", added),
            );
        }
    }

    /// `wrap` makes the message of the panel that has it.
    pub fn view(&self, wrap: impl Fn(Up) -> String) -> Html {
        if self.0.is_empty() {
            return html! {};
        }
        let t = t();
        let close = wrap(Up::Away);
        let foot = html! {
            (Btn { kind: Kind::Ghost, text: t.s("cancel", "Cancel"), press: close.clone(), ..Btn::default() }.html())
            (Btn { kind: Kind::Primary, text: t.s("add", "Add"), press: wrap(Up::Add), ..Btn::default() }.html())
        };
        Modal {
            title: t.s("add-files", "Add files"),
            about: t.s("add-files-hint", "Choose where each file goes inside the HUD folder."),
            close: &close,
            wide: true,
            ..Modal::default()
        }
        .html(
            html! {
                ul class="space-y-2" {
                    @for (at, new) in self.0.iter().enumerate() {
                        li class="flex flex-col gap-1" {
                            span class="truncate text-xs text-app-text-muted" { (new.name) " · " (kit::js::short((new.size / 102.4).round() / 10.0)) " KB" }
                            input value=(new.to) aria-label=(t.with("destination", "Destination for {{name}}", &[("name", &new.name)]))
                                autocomplete="off" autocapitalize="off" spellcheck="false" data-input=(wrap(Up::To(at, "$value".into())))
                                class={ (FIELD) "h-8 w-full font-mono" };
                        }
                    }
                }
            },
            Some(foot),
        )
    }
}

fn write(core: &mut Core, cx: &mut Cx<All>, path: &str, bytes: &[u8]) {
    let mut next = core.project.overlay.clone();
    next.write(core.index(), path, File::read(path, bytes));
    core.put(cx, &["Add ", path].concat(), next);
}

// Pictures.

/// How a file stood when its picture was made.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Stamp {
    Own(Sha1),
    Here,
    /// It is in the list, and not here.
    Listed,
    None,
}

/// A small picture of a texture.
#[derive(Default)]
struct Thumb {
    /// None while its file is on its way.
    of: Option<Stamp>,
    /// Its address in this browser. None for a file that is no picture.
    url: Option<String>,
}

fn held<'a>(core: &'a Core, path: &str) -> Option<&'a [u8]> {
    match core.project.overlay.get(path) {
        Some(file) => file.map(File::bytes),
        None => core.base.bytes(path).or_else(|| core.assets.get(path)).map(|bytes| &**bytes),
    }
}

fn stamp(core: &Core, path: &str) -> Stamp {
    match core.project.overlay.file(path) {
        Some(file) => Stamp::Own(file.sha1),
        None if held(core, path).is_some() => Stamp::Here,
        None if core.has(path) => Stamp::Listed,
        None => Stamp::None,
    }
}

// The panel.

#[derive(Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub enum Sort {
    #[default]
    Fonts,
    Sounds,
    Textures,
}

impl Sort {
    fn of(path: &str) -> Option<Self> {
        match kind(path) {
            Is::Font => Some(Self::Fonts),
            Is::Sound => Some(Self::Sounds),
            Is::Image if ext(path) != "vmt" => Some(Self::Textures),
            _ => None,
        }
    }
    fn endings(self) -> &'static str {
        match self {
            Self::Fonts => ".ttf,.otf",
            Self::Sounds => ".wav,.mp3,.ogg",
            Self::Textures => ".png,.jpg,.jpeg,.vtf,.vmt",
        }
    }
}

/// A font that the scheme is to be told of.
struct Font {
    file: String,
    name: String,
    face: String,
    tall: f64,
    weight: f64,
}

struct Line {
    path: String,
    /// The author's own, and not one of the game's.
    own: bool,
    /// The names a font has.
    names: Vec<String>,
}

#[derive(Default)]
pub struct Assets {
    sort: Sort,
    /// Parts that are drawn after the first.
    more: usize,
    upload: Upload,
    /// The file that the next picked one takes the place of.
    replace: Option<String>,
    font: Option<Font>,
    playing: Option<String>,
    thumbs: BTreeMap<String, Thumb>,
    /// Another number for each picture that is made.
    turn: u32,
    list: Kept<(Same, (u32, u32), Sort), Vec<Line>>,
}

#[derive(Serialize, Deserialize)]
pub enum Msg {
    Sort(Sort),
    More,
    /// A texture comes into sight: its picture is made.
    Look(String),
    /// Its file is here, or cannot be had.
    Draw(String),
    Picked,
    Upload(Up),
    Replace(String),
    Replaced,
    Delete(String),
    Play(String),
    Heard(String),
    Font(String),
    FontIs(String),
    FontName(String),
    Face(String),
    Tall(String),
    Weight(String),
    Register,
    Away,
}

fn on(msg: Msg) -> String {
    act(&All::Assets(msg))
}

fn list(core: &Core, sort: Sort) -> Vec<Line> {
    let mut paths: Vec<String> = core.paths().iter().map(|path| path.to_string()).collect();
    paths.extend(core.assets.keys().cloned());
    paths.retain(|path| Sort::of(path) == Some(sort));
    paths.sort_unstable();
    paths.dedup();
    let line = |path: String| Line {
        own: core.project.overlay.file(&path).is_some(),
        names: held(core, &path).filter(|_| sort == Sort::Fonts).map(ttf::names).unwrap_or_default(),
        path,
    };
    paths.into_iter().map(line).collect()
}

/// A font's name between the quotes of a style. The name is of anybody's file.
fn quoted(name: &str) -> String {
    name.chars().filter(|c| !c.is_control() && !matches!(c, '"' | '\\' | ';' | '{' | '}')).collect()
}

impl Assets {
    pub fn update(&mut self, msg: Msg, core: &mut Core, cx: &mut Cx<All>) {
        match msg {
            Msg::Sort(sort) => (self.sort, self.more, core.menu) = (sort, 0, None),
            Msg::More => self.more += 1,
            Msg::Look(path) => {
                self.thumbs.entry(path.clone()).or_default().of = None;
                core.once(cx, [path.as_str()], All::Assets(Msg::Draw(path.clone())));
            }
            Msg::Draw(path) => self.draw(path, core, cx),
            Msg::Picked => cx.command("assets:picked", &"assets"),
            Msg::Upload(up) => self.upload.update(up, core, cx),
            Msg::Replace(path) => self.replace = Some(path),
            Msg::Replaced => cx.command("assets:picked", &"assets:replace"),
            Msg::Delete(path) => core.delete(cx, &path),
            Msg::Play(path) => {
                if self.playing.take().is_some_and(|had| had == path) {
                    cx.command("assets:stop", &());
                } else {
                    core.once(cx, [path.as_str()], All::Assets(Msg::Heard(path.clone())));
                }
            }
            Msg::Heard(path) => {
                if let Some(bytes) = core.bytes(&path) {
                    crate::io::put("play", bytes.to_vec());
                    cx.command("assets:play", &path);
                    self.playing = Some(path);
                }
            }
            Msg::Font(path) => core.once(cx, [path.as_str()], All::Assets(Msg::FontIs(path.clone()))),
            Msg::FontIs(file) => {
                let name = file_name(&file);
                let bare = name.rsplit_once('.').map_or(name, |(name, _)| name);
                let face = held(core, &file).and_then(|bytes| ttf::names(bytes).into_iter().next());
                let face = face.unwrap_or_else(|| bare.to_owned());
                self.font =
                    Some(Font { name: face.split_whitespace().collect(), face, file, tall: 16.0, weight: 400.0 });
            }
            Msg::Register => self.register(core, cx),
            Msg::Away => self.font = None,
            of_font => {
                let Some(font) = &mut self.font else { return };
                match of_font {
                    Msg::FontName(name) => font.name = name.split_whitespace().collect(),
                    Msg::Face(face) => font.face = face,
                    Msg::Tall(text) => font.tall = typed(&text, 4.0, 200.0).unwrap_or(font.tall),
                    Msg::Weight(text) => font.weight = typed(&text, 0.0, 1000.0).unwrap_or(font.weight),
                    _ => {}
                }
            }
        }
    }

    fn draw(&mut self, path: String, core: &mut Core, cx: &mut Cx<All>) {
        let bytes = held(core, &path);
        let pixels =
            bytes.filter(|_| ext(&path) == "vtf").and_then(|bytes| vtf::decode(bytes, 0)).map(|vtf| vtf.pixels);
        let made = match (pixels, bytes) {
            (Some(pixels), _) => Some((pixels.data, Some((pixels.width, pixels.height)))),
            (None, Some(bytes)) if ext(&path) != "vtf" => Some((bytes.to_vec(), None)),
            _ => None,
        };
        self.turn += 1;
        let thumb = self.thumbs.entry(path.clone()).or_default();
        thumb.of = Some(stamp(core, &path));
        match made {
            Some((bytes, size)) => {
                crate::io::put(&["picture:", &path].concat(), bytes);
                cx.command("assets:picture", &(path, size));
            }
            None => thumb.url = None,
        }
    }

    /// A texture in a square. Its picture is made as it comes into sight, and anew when its file is another.
    fn square(&self, core: &Core, path: &str) -> Html {
        let thumb = self.thumbs.get(path);
        let fresh = thumb.is_some_and(|thumb| thumb.of.is_none_or(|of| of == stamp(core, path)));
        html! {
            span class="tf2hud-checker relative flex size-10 shrink-0 items-center justify-center overflow-hidden rounded-app-sm border border-app-border" {
                @if let Some(url) = thumb.and_then(|thumb| thumb.url.as_ref()) {
                    img src=(url) alt="" class="max-h-full max-w-full object-contain";
                }
                // Another element each time, or it would not be seen again.
                @if !fresh { i data-key=(self.turn) data-seen=(on(Msg::Look(path.to_owned()))) class="absolute inset-0" {} }
            }
        }
    }

    fn register(&mut self, core: &mut Core, cx: &mut Cx<All>) {
        let Some(text) = core.text(SCHEME) else { return };
        let Some(Font { file, name, face, tall, weight }) = self.font.take().filter(|font| !font.name.is_empty())
        else {
            return;
        };
        let [tall, weight] = [tall, weight].map(kit::js::short);
        core.write(cx, SCHEME, &register_font(&text, &file, &name, &face, &tall, &weight), None);
        let done = t().with("font-registered", "\"{{name}}\" added to clientscheme.res", &[("name", &name)]);
        core.say(cx, Tone::Success, done);
    }

    pub fn heard(&mut self, name: &str, data: &str, core: &mut Core, cx: &mut Cx<All>) {
        match name {
            "picked" => self.upload.picked(data),
            "replace:picked" => {
                let size =
                    kit::json::read::<Vec<(String, f64)>>(data).and_then(|all| Some(all.first()?.1)).unwrap_or(0.0);
                let bytes = crate::io::take(&picked(0));
                let Some(path) = self.replace.take() else { return };
                match bytes.filter(|_| size <= most_bytes(&path) as f64) {
                    Some(bytes) => write(core, cx, &path, &bytes),
                    None => {
                        let mb = kit::js::round(most_bytes(&path) as f64 / 1_048_576.0);
                        let why = "{{name}} is larger than {{mb}} MB, the limit for that file type";
                        core.say(
                            cx,
                            Tone::Error,
                            t().with("too-big-for-type", why, &[("name", &file_name(&path)), ("mb", &mb)]),
                        );
                    }
                }
            }
            "picture" => {
                let Some((path, url)) = kit::json::read::<(String, Option<String>)>(data) else { return };
                if let Some(thumb) = self.thumbs.get_mut(&path) {
                    thumb.url = url;
                }
            }
            // A sound ended.
            "quiet" => {
                let path: Option<String> = kit::json::read(data);
                self.playing = self.playing.take().filter(|playing| Some(playing) != path.as_ref());
            }
            _ => {}
        }
    }

    fn line(&self, core: &Core, line: &Line) -> Html {
        let t = t();
        let own = || line.path.clone();
        let name = file_name(&line.path);
        html! {
            li data-key=(line.path) class="flex items-center gap-2 border-b border-app-border px-3 py-2" {
                @if self.sort == Sort::Textures { (self.square(core, &line.path)) }
                div class="min-w-0 flex-1" {
                    p class="truncate font-mono text-xs text-app-text" title=(line.path) { (line.path) }
                    p class="flex flex-wrap items-center gap-1 text-[11px] text-app-text-dim" {
                        (if line.own { pill(Hue::Accent, t.s("in-hud", "in HUD")) } else { pill(Hue::Neutral, t.s("from-game", "from game files")) })
                        @for name in &line.names { span class="text-app-text-muted" style={ "font-family:\"" (quoted(name)) "\"" } { (name) } }
                    }
                }
                @if self.sort == Sort::Sounds {
                    (IconBtn {
                        icon: Some(icons::PLAY), on: Some(self.playing.as_ref() == Some(&line.path)), press: on(Msg::Play(own())),
                        label: &t.with("play", "Play {{name}}", &[("name", &name)]), ..IconBtn::default()
                    }.html())
                }
                @if self.sort == Sort::Fonts {
                    (Btn { kind: Kind::Ghost, size: Size::Xs, text: t.s("register", "Register"), press: on(Msg::Font(own())), ..Btn::default() }.html())
                }
                (IconBtn { icon: Some(icons::DOWNLOAD), small: true, label: t.s("download-file", "Download file"), press: act(&All::Files(files::Msg::Download(own()))), ..IconBtn::default() }.html())
                (IconBtn { icon: Some(icons::UPLOAD), small: true, label: &t.with("replace", "Replace {{name}}", &[("name", &name)]), press: on(Msg::Replace(own())), picks: Some("assets-replace"), ..IconBtn::default() }.html())
                @if line.own { (IconBtn { icon: Some(icons::TRASH_2), small: true, label: t.s("delete", "Delete"), press: on(Msg::Delete(own())), ..IconBtn::default() }.html()) }
            }
        }
    }

    pub fn view(&self, core: &Core) -> Html {
        let t = t();
        let key = (Same(core.project.overlay.clone()), core.assets_turn(), self.sort);
        let all = self.list.get(key, |_| list(core, self.sort));
        let shown = (self.more + 1) * PART;
        let tab =
            |label, sort| Tab { label, icon: None, count: None, press: on(Msg::Sort(sort)), on: self.sort == sort };
        let ends = self.sort.endings();
        html! {
            div class="flex h-full min-h-0 flex-col" {
                (panel_head(t.s("assets", "Assets"), html! {
                    (Btn { size: Size::Xs, icon: Some(icons::UPLOAD), text: t.s("upload", "Upload"), picks: Some("assets-upload"), ..Btn::default() }.html())
                }))
                div class="border-b border-app-border p-2" {
                    (Tabs {
                        id: TABS, label: t.s("asset-type", "Asset type"), small: true, open: core.menu.as_deref() == Some(TABS),
                        toggle: act(&All::Menu(TABS.into())), close: act(&All::Close),
                        tabs: vec![tab(t.s("fonts", "Fonts"), Sort::Fonts), tab(t.s("sounds", "Sounds"), Sort::Sounds), tab(t.s("textures", "Textures"), Sort::Textures)],
                    }.html())
                }
                div class="min-h-0 flex-1 overflow-y-auto" {
                    @if self.sort == Sort::Sounds {
                        p class="px-3 pt-2 text-[11px] text-app-text-dim" {
                            (t.s("sound-hint", "Replace a default sound by uploading a file to the same path, e.g.")) " "
                            span class="font-mono" { "sound/ui/hitsound.wav, sound/ui/killsound.wav, sound/ui/buttonclick.wav, sound/ui/buttonrollover.wav" }
                        }
                    }
                    @if all.is_empty() {
                        (empty_note(t.s("no-assets", "Nothing here yet. Upload a file or drop one onto the file tree.")))
                    } @else {
                        ul { @for line in all.iter().take(shown) { (self.line(core, line)) } }
                        @if shown < all.len() { div data-key=(shown) data-seen=(on(Msg::More)) class="h-px" {} }
                    }
                }
                input id="assets-upload" type="file" multiple accept=(ends) class="sr-only" tabindex="-1" aria-hidden="true" data-files=(on(Msg::Picked));
                input id="assets-replace" type="file" accept=(ends) class="sr-only" tabindex="-1" aria-hidden="true" data-files=(on(Msg::Replaced));
                (self.upload.view(|up| on(Msg::Upload(up))))
                @if let Some(font) = &self.font { (register(font)) }
            }
        }
    }
}

fn register(font: &Font) -> Html {
    let t = t();
    let close = on(Msg::Away);
    let field = |label: &str, value: &str, input: Msg| {
        html! {
            label class="flex flex-col gap-1 text-xs text-app-text-muted" {
                (label)
                input value=(value) data-input=(on(input)) class={ (FIELD) "h-8 w-full" };
            }
        }
    };
    let number = |label: &str, value, (least, most, step), input: Msg| {
        html! {
            label class="flex flex-col gap-1 text-xs text-app-text-muted" {
                (label)
                (Number { label, value, least, most, step, input: &on(input), class: "w-24" }.html())
            }
        }
    };
    let foot = html! {
        (Btn { kind: Kind::Ghost, text: t.s("cancel", "Cancel"), press: close.clone(), ..Btn::default() }.html())
        (Btn { kind: Kind::Primary, text: t.s("register", "Register"), press: on(Msg::Register), off: font.name.is_empty(), ..Btn::default() }.html())
    };
    Modal {
        title: t.s("register-font", "Register font"),
        about: t.s("register-font-hint", "Adds the file to CustomFontFiles and a named font to clientscheme.res."),
        close: &close,
        ..Modal::default()
    }
    .html(
        html! {
            div class="space-y-3" {
                (field(t.s("scheme-name", "Scheme font name (used by panels)"), &font.name, Msg::FontName("$value".into())))
                (field(t.s("face-name", "Family name inside the file"), &font.face, Msg::Face("$value".into())))
                div class="flex gap-3" {
                    (number(t.s("size", "Size"), font.tall, (4.0, 200.0, 1.0), Msg::Tall("$value".into())))
                    (number(t.s("weight", "Weight"), font.weight, (0.0, 1000.0, 100.0), Msg::Weight("$value".into())))
                }
            }
        },
        Some(foot),
    )
}
