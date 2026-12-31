//! The HUD on its canvas (`Preview.tsx`, `PlayBar.tsx`).
//!
//! The scene is laid out for the screen that was chosen and painted as large as there is room for. A panel is picked by
//! where it is in the scene, and one that is dragged is written back into its file with every move, so the picture and
//! the code never differ. What the pointer and the keys do is worked out here; `web` hears them, reads pictures and
//! faces, and paints.

mod faces;
mod items;
mod models;
mod textures;
#[cfg(target_arch = "wasm32")]
pub(crate) mod web;

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::rc::Rc;

use kit::js::short;
use kit::{Cx, Html, Key, act, html};
use serde::{Deserialize, Serialize};
use tf2_hud::assets::fonts::Fonts;
use tf2_hud::blocks::actions::{Change, Desk, block_of, panels_of, shift};
use tf2_hud::blocks::apply::key_to_write;
use tf2_hud::blocks::arrange::by;
use tf2_hud::blocks::{Block, Member};
use tf2_hud::js::Named;
use tf2_hud::kv;
use tf2_hud::layout::{self, Dim, Rect, Screen};
use tf2_hud::pages::{Backdrop, FIRST};
use tf2_hud::play::{self, KEYS};
use tf2_hud::props::{Props, Reading};
use tf2_hud::scene::paint::{Axis, Guide, Handle, handle_at};
use tf2_hud::scene::{Control, Face, Panel, Scene, control_of, read_cached};
use tf2_hud::view::{Behind, View};
use tf2_loadout::models::AnimIndex;
use tf2_ui::{Btn, Size, Tone, icons, t};

use crate::Msg as All;
use crate::chips::Chips;
use crate::core::{Core, Side};
use crate::inspector::props_of;
use crate::picker::Picker;
use crate::toolbar;

/// What a canvas can be in one direction on every device.
const MOST_PIXELS: f64 = 4096.0;
/// The room around the picture, on both sides together.
const ROOM: f64 = 24.0;
const SECOND: f64 = 1000.0;

/// A picture as the canvas takes it. A test has none.
#[cfg(target_arch = "wasm32")]
pub(crate) type Image = web_sys::ImageBitmap;
#[cfg(not(target_arch = "wasm32"))]
pub(crate) type Image = ();

/// Where the pointer is, from 0 to 1 of the canvas, and the keys that are held with it.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Finger {
    pub x: f64,
    pub y: f64,
    /// Shift, Ctrl or Command: what is pressed is added.
    pub more: bool,
    pub alt: bool,
}

/// A key that the canvas said it takes (`data-takes`).
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Stroke {
    pub key: String,
    pub shift: bool,
    pub alt: bool,
}

/// A panel, or several, on their way.
struct Drag {
    /// None moves them. A handle makes the one panel larger or smaller.
    by: Option<Handle>,
    panel: Panel,
    /// Those that move together.
    group: Option<Vec<Panel>>,
    /// Where it began, in the scene.
    from: (f64, f64),
    /// It has gone far enough to be meant.
    moved: bool,
    /// The scene and the files as they were. How far it is counts from there, so that rounding does not add up.
    scene: Rc<Scene>,
    texts: BTreeMap<String, Rc<str>>,
}

#[derive(Serialize, Deserialize)]
pub enum Msg {
    /// Play mode: the screen before, and out of it.
    Back,
    Stop,
    /// A second of the match. The number says which clock it is of.
    #[serde(skip)]
    Second(u32),
    /// Something that was on for a moment goes off.
    #[serde(skip)]
    Settle,
    #[serde(skip)]
    Textures(textures::Msg),
    #[serde(skip)]
    Items(items::Msg),
    #[serde(skip)]
    Clips(Option<Box<AnimIndex>>),
}

/// What the canvas shows. It is painted again when this is another.
#[derive(Clone)]
pub struct Shown {
    scene: Option<Rc<Scene>>,
    view: View,
    picked: Vec<String>,
    hover: Option<String>,
    block: Rc<Vec<String>>,
    marquee: Option<Rect>,
    measured: Option<(String, Side)>,
    /// Counts pictures and faces that came, and items.
    turn: u32,
}

fn is_same<T>(a: &Option<Rc<T>>, b: &Option<Rc<T>>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => Rc::ptr_eq(a, b),
        (None, None) => true,
        _ => false,
    }
}

impl PartialEq for Shown {
    fn eq(&self, other: &Self) -> bool {
        is_same(&self.scene, &other.scene)
            && self.view == other.view
            && self.picked == other.picked
            && self.hover == other.hover
            && self.block == other.block
            && self.marquee == other.marquee
            && self.measured == other.measured
            && self.turn == other.turn
    }
}

#[derive(Default)]
pub struct Preview {
    /// A HUD that is only looked at: panels are picked, and nothing is moved.
    still: bool,
    faces: faces::Faces,
    /// Between the edges of where the canvas stands, in CSS pixels. None until the browser has said.
    room: Option<(f64, f64)>,
    drag: Option<Drag>,
    /// The box that is drawn about panels: where it began, and where it is.
    marquee: Option<[f64; 4]>,
    /// The handle under the pointer.
    over: Option<Handle>,
    /// The panels of the block that is worked on, for a scene.
    members: Rc<Vec<String>>,
    members_of: Option<(Rc<Scene>, Option<String>)>,
    guide: Option<Guide>,
    guide_of: Option<(Rc<Scene>, (String, Side))>,
    started: bool,
    played: bool,
    clock: Option<u32>,
    clocks: u32,
    due: Option<f64>,
    turn: u32,
    textures: textures::Textures,
    items: items::Items,
    models: models::Models,
    #[cfg(target_arch = "wasm32")]
    easel: web::Easel,
}

fn on(msg: Msg) -> String {
    act(&All::Preview(msg))
}

fn px(value: f64) -> String {
    [&short(value), "px"].concat()
}

/// Leaves Play mode. What was on for a moment goes off with it.
pub fn stop(core: &mut Core) {
    core.tour.settle(&mut core.state, f64::INFINITY);
    core.play(false);
}

/// How wide a line is in a face of the scheme.
pub fn width(text: &str, face: &Face, fonts: &Fonts) -> f64 {
    #[cfg(target_arch = "wasm32")]
    return web::width(text, face, fonts);
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = fonts;
        tf2_hud::scene::guess_width(text, face)
    }
}

/// The topmost button at a point.
fn button_at(scene: &Scene, x: f64, y: f64) -> Option<&Panel> {
    let is_button = |panel: &&Panel| panel.shown && control_of(&panel.control) == Control::Button;
    scene.nodes.iter().filter(is_button).rfind(|panel| panel.rect.holds(x, y))
}

/// The panels a box takes in: all it touches, but no frame as large as the screen.
fn inside(scene: &Scene, area: Rect) -> impl Iterator<Item = &Panel> {
    let Screen { w, h } = scene.screen;
    scene.nodes.iter().filter(move |panel| {
        let r = panel.rect;
        panel.shown
            && !(panel.is_frame && r.w >= w - 1.0 && r.h >= h - 1.0)
            && r.x < area.x + area.w
            && r.x + r.w > area.x
            && r.y < area.y + area.h
            && r.y + r.h > area.y
    })
}

fn area([x0, y0, x1, y1]: [f64; 4]) -> Rect {
    Rect { x: x0.min(x1), y: y0.min(y1), w: (x1 - x0).abs(), h: (y1 - y0).abs() }
}

/// The file's text after `panel` was moved, or drawn by a handle, `dx` and `dy` pixels of the scene from where `text`
/// has it.
fn dragged(
    text: &str,
    panel: &Panel,
    handle: Option<Handle>,
    by: (f64, f64),
    scale: f64,
    reading: Reading,
) -> Option<String> {
    let (dx, dy) = (by.0 / scale, by.1 / scale);
    let props = Props::of(read_cached(Cow::Borrowed(text)).at(&panel.key_path)?, reading);
    let (mut x, mut y, mut w, mut h) = (0.0, 0.0, 0.0, 0.0);
    match handle {
        None => (x, y) = (dx, dy),
        Some(handle) => {
            use Handle::{E, N, Ne, Nw, S, Se, Sw, W};
            match handle {
                Ne | E | Se => w = dx,
                Nw | W | Sw => (x, w) = (dx, -dx),
                N | S => {}
            }
            match handle {
                Sw | S | Se => h = dy,
                Nw | N | Ne => (y, h) = (dy, -dy),
                E | W => {}
            }
        }
    }
    let mut out = text.to_owned();
    type Change = fn(Option<&str>, f64) -> String;
    for (key, by, change) in [
        ("xpos", x, layout::shift as Change),
        ("ypos", y, layout::shift),
        ("wide", w, layout::grow),
        ("tall", h, layout::grow),
    ] {
        if by != 0.0 {
            let key = key_to_write(&props, key, reading.minmode);
            let value = change(props.get(&key), by);
            let path: Vec<_> = panel.key_path.iter().chain([&key]).collect();
            out = kv::set(&out, &path, &value, Some(reading.env));
        }
    }
    Some(out)
}

/// Moves panels from where `texts` have them. Every one of those files is in the change: one that had moved and is
/// back where it was must be written too.
fn moved_together(
    core: &Core,
    scene: &Scene,
    panels: &[&Panel],
    texts: &BTreeMap<String, Rc<str>>,
    by_: (f64, f64),
) -> Change {
    let read = |path: &str| texts.get(path).cloned().or_else(|| core.text(path));
    let desk = Desk { read: &read, reading: core.reading() };
    let change = shift(desk, panels, scene, &by(panels, by_.0, by_.1), "Move panels", None);
    let mut files = Named::default();
    for (path, text) in texts {
        files.set(&**path, text.to_string());
    }
    for (path, text) in change.iter().flat_map(|change| change.files.iter()) {
        files.set(path, text.clone());
    }
    Change { label: "Move panels".into(), files, key: None, focus: None }
}

impl Preview {
    /// `still` is a HUD that is only looked at.
    pub fn new(still: bool) -> Self {
        Self { still, ..Self::default() }
    }

    /// The panels that go along with `panel`: with Alt its block, and else all that are picked when it is one of them.
    fn group(core: &Core, scene: &Scene, panel: &Panel, alt: bool) -> Option<Vec<Panel>> {
        if alt {
            let blocks = core.blocks();
            let block = block_of(&blocks, &Member::new(&panel.file, &panel.key_path));
            let panels = block.map(|(block, _)| panels_of(block, scene)).unwrap_or_default();
            if panels.len() > 1 {
                return Some(panels.into_iter().cloned().collect());
            }
        }
        let together = core.picked.len() > 1 && core.picked.contains(&panel.id);
        together.then(|| core.all_picked().into_iter().cloned().collect())
    }

    /// The one panel whose handles are shown to be drawn by.
    fn handled(core: &Core) -> Option<&Panel> {
        core.picked().filter(|_| core.picked.len() == 1)
    }

    fn down(&mut self, at: Finger, core: &mut Core, cx: &mut Cx<All>) {
        let Some(scene) = core.scene().cloned() else { return };
        let (x, y) = (at.x * scene.screen.w, at.y * scene.screen.h);
        if core.view.play {
            return self.play_down(&scene, x, y, core, cx);
        }
        let hit = scene.hit(x, y);
        if self.still {
            return core.pick(hit.map(|panel| panel.id.as_str()));
        }
        if at.more {
            match hit {
                Some(panel) => core.pick_too(&panel.id),
                None => self.marquee = Some([x, y, x, y]),
            }
            return;
        }
        let px = 1.0 / self.zoom(core);
        if let Some(panel) = Self::handled(core)
            && let Some(handle) = handle_at(panel.rect, x, y, px)
            && let Some(text) = core.text(&panel.file)
        {
            let texts = [(panel.file.clone(), text)].into();
            let panel = panel.clone();
            self.drag = Some(Drag { by: Some(handle), panel, group: None, from: (x, y), moved: false, scene, texts });
            return;
        }
        let group = hit.and_then(|panel| Self::group(core, &scene, panel, at.alt));
        // One of several that are picked keeps them, so that they are dragged as one.
        let is_one = hit.is_some_and(|panel| core.picked.len() > 1 && core.picked.contains(&panel.id));
        if !is_one || at.alt {
            match &group {
                Some(group) if at.alt => core.pick_all(group.iter().map(|panel| panel.id.clone())),
                _ => core.pick(hit.map(|panel| panel.id.as_str())),
            }
        }
        let Some(panel) = hit.filter(|panel| core.text(&panel.file).is_some()).cloned() else { return };
        let files = group.iter().flatten().chain([&panel]).map(|panel| &panel.file);
        let texts = files.filter_map(|file| Some((file.clone(), core.text(file)?))).collect();
        self.drag = Some(Drag { by: None, panel, group, from: (x, y), moved: false, scene, texts });
    }

    fn play_down(&mut self, scene: &Scene, x: f64, y: f64, core: &mut Core, cx: &mut Cx<All>) {
        let Some(button) = button_at(scene, x, y) else {
            // Anywhere else in a match is a shot.
            if core.page().is_some_and(|page| page.backdrop == Backdrop::Game) {
                core.tour.key(&mut core.state, "fire", cx.now);
            }
            return;
        };
        let before = core.tour.page.clone();
        let unknown = core.tour.run(play::interpret(button.command.as_deref()), &mut core.state);
        if core.tour.page != before {
            core.another_page();
        }
        if let Some(command) = unknown {
            let command = if command.is_empty() { &button.name } else { &command };
            let said = t().with(
                "play-command",
                "This button runs “{{command}}”, which Play mode does not simulate.",
                &[("command", command)],
            );
            core.say(cx, Tone::Info, said);
        }
    }

    fn moved(&mut self, at: Finger, core: &mut Core, cx: &mut Cx<All>) {
        let Some(scene) = core.scene().cloned() else { return };
        let (x, y) = (at.x * scene.screen.w, at.y * scene.screen.h);
        if core.view.play {
            core.armed = button_at(&scene, x, y).map(|panel| panel.id.clone());
            return;
        }
        if let Some(marquee) = &mut self.marquee {
            (marquee[2], marquee[3]) = (x, y);
            return;
        }
        let zoom = self.zoom(core);
        if let Some(drag) = &mut self.drag {
            let (dx, dy) = (x - drag.from.0, y - drag.from.1);
            drag.moved |= dx.abs() + dy.abs() > 2.0 / zoom;
            if !drag.moved {
                return;
            }
            let Drag { panel, group, scene, texts, .. } = drag;
            if let Some(group) = group {
                let key = "drag:group";
                core.project.gesture = Some(key.to_owned());
                let panels: Vec<_> = group.iter().collect();
                let change = moved_together(core, scene, &panels, texts, (dx, dy));
                core.apply(cx, Some(Change { key: Some(key.to_owned()), ..change }));
            } else {
                let key = ["drag:", &panel.id].concat();
                core.project.gesture = Some(key.clone());
                let text = texts
                    .get(&panel.file)
                    .and_then(|text| dragged(text, panel, drag.by, (dx, dy), scene.screen.scale(), core.reading()));
                if let Some(text) = text {
                    core.write(cx, &panel.file, &text, Some(&key));
                }
            }
            return;
        }
        self.over =
            Self::handled(core).filter(|_| !self.still).and_then(|panel| handle_at(panel.rect, x, y, 1.0 / zoom));
        core.hover = scene.hit(x, y).map(|panel| panel.id.clone());
    }

    fn up(&mut self, core: &mut Core) {
        if let Some(marquee) = self.marquee.take()
            && let Some(scene) = core.scene().cloned()
        {
            let area = area(marquee);
            if area.w + area.h > 4.0 / self.zoom(core) {
                let had = core.picked.clone();
                core.pick_all(had.into_iter().chain(inside(&scene, area).map(|panel| panel.id.clone())));
            }
        }
        if self.drag.take().is_some() {
            core.project.gesture = None;
        }
    }

    fn stroke(&mut self, stroke: &Stroke, core: &mut Core, cx: &mut Cx<All>) {
        if core.view.play {
            if stroke.key == "Escape" {
                stop(core);
            } else if !stroke.alt {
                core.tour.key(&mut core.state, &stroke.key, cx.now);
            }
            return;
        }
        if self.still {
            return;
        }
        let (x, y) = match stroke.key.as_str() {
            "Escape" => return core.pick(None),
            "ArrowLeft" => (-1.0, 0.0),
            "ArrowRight" => (1.0, 0.0),
            "ArrowUp" => (0.0, -1.0),
            "ArrowDown" => (0.0, 1.0),
            _ => return,
        };
        let (Some(scene), Some(panel)) = (core.scene().cloned(), core.picked().cloned()) else { return };
        let Some(text) = core.text(&panel.file) else { return };
        // A unit of the files, or ten.
        let step = if stroke.shift { 10.0 } else { 1.0 } * scene.screen.scale();
        let by = (x * step, y * step);
        if let Some(group) = Self::group(core, &scene, &panel, stroke.alt) {
            let panels: Vec<_> = group.iter().collect();
            let change = moved_together(core, &scene, &panels, &BTreeMap::new(), by);
            if !change.files.is_empty() {
                core.apply(cx, Some(Change { key: Some("nudge:group".into()), ..change }));
            }
        } else if let Some(text) = dragged(&text, &panel, None, by, scene.screen.scale(), core.reading()) {
            core.write(cx, &panel.file, &text, Some(&["drag:", &panel.id].concat()));
        }
    }

    pub fn update(&mut self, msg: Msg, core: &mut Core, cx: &mut Cx<All>) {
        match msg {
            Msg::Back => {
                core.tour.go_back(&mut core.state);
                core.another_page();
            }
            Msg::Stop => stop(core),
            Msg::Second(of) => {
                if self.clock == Some(of) {
                    if let Some(patch) = play::tick(&core.state, 1.0) {
                        core.state = std::mem::take(&mut core.state).with(&patch);
                    }
                    cx.later(SECOND, All::Preview(Msg::Second(of)));
                }
            }
            Msg::Settle => {
                core.tour.settle(&mut core.state, cx.now);
            }
            Msg::Textures(msg) => self.textures.update(msg, core, cx),
            Msg::Items(msg) => {
                self.items.update(msg);
                self.turn += 1;
            }
            Msg::Clips(clips) => self.models.clips_came(clips),
        }
    }

    /// What the browser's part says (`preview:<name>`).
    pub fn heard(&mut self, name: &str, data: &str, core: &mut Core, cx: &mut Cx<All>) {
        match name {
            "room" => self.room = kit::json::read(data).or(self.room),
            "down" | "move" | "up" | "out" => {
                let at: Finger = kit::json::read(data).unwrap_or_default();
                match name {
                    "down" => self.down(at, core, cx),
                    "move" => self.moved(at, core, cx),
                    "up" => self.up(core),
                    _ => (core.hover, core.armed, self.over) = (None, None, None),
                }
            }
            "key" => {
                if let Some(stroke) = kit::json::read(data) {
                    self.stroke(&stroke, core, cx);
                }
            }
            "pictures" => self.turn += u32::from(self.textures.came()),
            // The game's own, or some of the HUD's. Others stood in their place until now.
            "faces" => {
                self.faces.came(core);
                // The widths of letters were those of another face.
                #[cfg(target_arch = "wasm32")]
                {
                    self.easel = web::Easel::default();
                    web::forget_widths();
                }
                core.measure_again();
                self.turn += 1;
            }
            "screen" => {
                if let Some((w, h)) = kit::json::read(data) {
                    core.view.custom = tf2_hud::view::clamp(w, h);
                }
            }
            "language" => toolbar::language_came(core, cx),
            // A panel whose class came has no box with a name any more.
            "model" => self.turn += u32::from(self.models.heard(data)),
            _ => {}
        }
    }

    /// After every message, when the scene is as it is now.
    pub fn follow(&mut self, core: &mut Core, cx: &mut Cx<All>) {
        if !self.started {
            self.started = true;
            cx.command("preview:start", &());
        }
        self.keep_time(core, cx);
        self.turn += u32::from(self.textures.follow(core, cx));
        if self.faces.follow(core) {
            self.turn += 1;
            core.measure_again();
        }
        let items = self.items.follow(core, cx);
        self.turn += u32::from(items);
        self.models.follow(items, &self.items, core, cx);
        self.find_members(core);
        self.find_guide(core);
    }

    fn keep_time(&mut self, core: &Core, cx: &mut Cx<All>) {
        let play = core.view.play;
        if play && !self.played {
            // The keys are the game's now.
            cx.focus("canvas[data-canvas]");
            (self.drag, self.marquee, self.over) = (None, None, None);
        }
        self.played = play;
        let runs = play && core.page().is_some_and(|page| page.backdrop == Backdrop::Game);
        if runs != self.clock.is_some() {
            self.clock = None;
            if runs {
                self.clocks += 1;
                self.clock = Some(self.clocks);
                cx.later(SECOND, All::Preview(Msg::Second(self.clocks)));
            }
        }
        let due = core.tour.due();
        if due != self.due {
            self.due = due;
            if let Some(due) = due {
                // A clock may be a little early, and what is not over then would be asked for no more.
                cx.later((due - cx.now).max(0.0) + 5.0, All::Preview(Msg::Settle));
            }
        }
    }

    fn find_members(&mut self, core: &Core) {
        let Some(scene) = core.scene() else { return };
        let same = self.members_of.as_ref().is_some_and(|(had, block)| Rc::ptr_eq(had, scene) && *block == core.block);
        if same {
            return;
        }
        let of = |block: &Block| panels_of(block, scene).into_iter().map(|panel| panel.id.clone()).collect();
        let found = core.block.as_ref().and_then(|id| core.blocks().iter().find(|block| block.id == *id).map(of));
        self.members = Rc::new(found.unwrap_or_default());
        self.members_of = Some((scene.clone(), core.block.clone()));
    }

    /// What the number that is edited measures.
    fn find_guide(&mut self, core: &Core) {
        let (Some(scene), Some(measured)) = (core.scene(), &core.measured) else {
            (self.guide, self.guide_of) = (None, None);
            return;
        };
        if self.guide_of.as_ref().is_some_and(|(had, of)| Rc::ptr_eq(had, scene) && of == measured) {
            return;
        }
        self.guide_of = Some((scene.clone(), measured.clone()));
        self.guide = core.panel(&measured.0).map(|panel| {
            let Screen { w, h } = scene.screen;
            let parent = panel.parent_id.as_ref().and_then(|id| core.panel(id)).map(|parent| parent.rect);
            let (axis, key) = match measured.1 {
                Side::X => (Axis::Xpos, "xpos"),
                Side::Y => (Axis::Ypos, "ypos"),
                Side::Wide => (Axis::Wide, "wide"),
                Side::Tall => (Axis::Tall, "tall"),
            };
            let props = props_of(core, panel);
            Guide {
                panel: panel.rect,
                parent: parent.unwrap_or(Rect { x: 0.0, y: 0.0, w, h }),
                axis,
                from: Dim::read(props.as_ref().and_then(|props| props.get(key))).align,
            }
        });
    }

    /// The canvas has its own keys ([`Stroke`]). Out of Play mode is by Escape from anywhere.
    pub fn key(&self, key: &Key, core: &Core) -> Option<Msg> {
        (core.view.play && key.key == "Escape" && !key.dialog).then_some(Msg::Stop)
    }

    pub fn moving(&self, _core: &Core) -> bool {
        false
    }

    pub fn frame(&mut self, core: &mut Core, cx: &mut Cx<All>) {
        self.follow(core, cx);
    }

    /// CSS pixels for one of the scene.
    pub fn zoom(&self, core: &Core) -> f64 {
        core.view.zoom.unwrap_or_else(|| {
            let (w, h) = self.room.unwrap_or((800.0, 450.0));
            let screen = core.view.screen();
            ((w.max(80.0) - ROOM) / screen.w).min((h.max(80.0) - ROOM) / screen.h).max(0.05)
        })
    }

    /// In whole CSS pixels.
    fn size(&self, core: &Core) -> (f64, f64) {
        let (zoom, screen) = (self.zoom(core), core.view.screen());
        ((screen.w * zoom).round(), (screen.h * zoom).round())
    }

    /// Pixels of the canvas for one of CSS, at most.
    pub fn sharpness(&self, core: &Core) -> f64 {
        let (w, h) = self.size(core);
        (MOST_PIXELS / w.max(h)).min(2.0)
    }

    /// What the canvas shows now.
    pub fn shown(&self, core: &Core) -> Shown {
        Shown {
            scene: core.scene().cloned(),
            view: core.view.clone(),
            picked: core.picked.clone(),
            hover: core.hover.clone(),
            block: self.members.clone(),
            marquee: self.marquee.map(area),
            measured: core.measured.clone(),
            turn: self.turn,
        }
    }

    #[cfg(target_arch = "wasm32")]
    pub fn draw(&mut self, core: &Core, on: &kit::browser::Canvas) {
        web::draw(self, core, on);
    }

    fn cursor(&self, core: &Core) -> &'static str {
        if core.view.play {
            return if core.armed.is_some() { "pointer" } else { "default" };
        }
        match self.drag.as_ref().and_then(|drag| drag.by).or(self.over) {
            None => "default",
            Some(Handle::N | Handle::S) => "ns-resize",
            Some(Handle::E | Handle::W) => "ew-resize",
            Some(Handle::Nw | Handle::Se) => "nwse-resize",
            Some(Handle::Ne | Handle::Sw) => "nesw-resize",
        }
    }

    /// `still` is a HUD that is only looked at.
    pub fn view(&self, core: &Core, chips: &Chips, picker: &Picker, still: bool) -> Html {
        let t = t();
        let (view, page) = (&core.view, core.page());
        let screen = view.screen();
        let (w, h) = self.size(core);
        let game = page.as_ref().is_some_and(|page| page.backdrop == Backdrop::Game);
        let behind = match view.backdrop {
            Behind::Checker | Behind::Image => "tf2hud-checker",
            Behind::Game => "tf2hud-backdrop-game",
            Behind::Auto if game => "tf2hud-backdrop-game",
            Behind::Menu | Behind::Auto => "tf2hud-backdrop-menu",
        };
        let takes = if view.play {
            "Escape 1 2 3 f r h j k n t a"
        } else if !still && core.picked().is_some() {
            "Escape ArrowLeft ArrowRight ArrowUp ArrowDown"
        } else {
            ""
        };
        let label = page.as_ref().map(|page| &*page.label).unwrap_or_default();
        let name = t.with(
            "preview-label",
            "HUD preview: {{page}} at {{w}} by {{h}}",
            &[("page", &label), ("w", &short(screen.w)), ("h", &short(screen.h))],
        );
        let image = view.backdrop_image.as_deref();
        html! {
            div data-stage class="relative min-h-0 flex-1 overflow-auto bg-app-bg p-3" {
                @if view.play { (play_bar(core, game)) }
                div class="mx-auto flex min-h-full w-fit min-w-full items-center justify-center" {
                    div class={ "relative shrink-0 overflow-hidden border border-app-border-bright " (behind) } style={ "width:" (px(w)) ";height:" (px(h)) } {
                        // The author's own picture, behind the HUD.
                        @if view.backdrop == Behind::Image && let Some(image) = image {
                            img data-key="behind" src=(image) alt="" class="absolute inset-0 size-full object-fill" draggable="false";
                        }
                        (self.models.behind())
                        // The letters are placed from the left in every language, so the canvas is of one direction.
                        canvas data-canvas data-key="canvas" dir="ltr" tabindex="0" role="application" aria-label=(name) data-takes=(takes)
                            class="tf2hud-canvas absolute inset-0 size-full" style={ "cursor:" (self.cursor(core)) } {}
                        (self.items.view(&self.models, w / screen.w))
                        (self.models.view(w / screen.w))
                        @if !still { (chips.view(core, picker, w / screen.w)) }
                        @if view.compare_opacity > 0.0 && let Some(image) = image {
                            img data-key="compare" src=(image) alt="" class="pointer-events-none absolute inset-0 size-full object-fill"
                                style={ "opacity:" (short(view.compare_opacity)) } draggable="false";
                        }
                        @if core.is_loading() {
                            p class="absolute inset-x-0 top-2 text-center text-xs text-app-text-muted" { (t.s("loading-files", "Loading HUD files…")) }
                        }
                    }
                }
            }
        }
    }
}

/// The strip over the picture in Play mode: the keys, the way back through the screens, and the way out.
fn play_bar(core: &Core, game: bool) -> Html {
    let t = t();
    let says = |label: &str| match label {
        "Switch weapon" => t.s("play-key-weapon", "Switch weapon"),
        "Fire" => t.s("play-key-fire", "Fire"),
        "Reload" => t.s("play-key-reload", "Reload"),
        "Take damage" => t.s("play-key-damage", "Take damage"),
        "Heal" => t.s("play-key-heal", "Heal"),
        "Die / respawn" => t.s("play-key-die", "Die / respawn"),
        "Kill (streak)" => t.s("play-key-kill", "Kill (streak)"),
        "Target ID" => t.s("play-key-target", "Target ID"),
        _ => t.s("play-key-alert", "Alert"),
    };
    html! {
        div data-key="play" role="region" aria-label=(t.s("play-bar", "Play mode"))
            class="sticky top-0 z-10 mb-2 flex flex-wrap items-center gap-x-3 gap-y-1 rounded-app-sm border border-app-border-bright bg-app-bg px-2 py-1.5 text-xs" {
            span class="font-semibold text-app-accent-text" { (t.s("play-bar", "Play mode")) }
            @if !core.tour.back.is_empty() || core.tour.page != FIRST {
                (Btn { size: Size::Xs, icon: Some(icons::ARROW_LEFT), text: t.s("play-back", "Back"), press: on(Msg::Back), ..Btn::default() }.html())
            }
            @if game {
                ul class="flex flex-wrap items-center gap-x-3 gap-y-0.5 text-app-text-muted" {
                    @for (key, label) in KEYS {
                        li { kbd class="rounded-app-sm bg-app-surface-hover px-1 font-mono text-[11px] text-app-text" { (key) } " " (says(label)) }
                    }
                }
            } @else {
                span class="text-app-text-muted" { (t.s("play-menu-hint", "Click the buttons.")) }
            }
            (Btn { size: Size::Xs, icon: Some(icons::SQUARE), text: t.s("play-exit", "Exit (Esc)"), press: on(Msg::Stop), class: "ms-auto", ..Btn::default() }.html())
        }
    }
}
