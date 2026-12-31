//! The HUD on the screen, made anew where it has to be. Each file is built by itself, as the builder does it anyway,
//! and is kept with all that the builder asked for it: which panels show, how full the bars are, what the code sets,
//! what moves. While every answer is still the same the file is, too. A change of health builds the panel of the health
//! and nothing else, and only its place on the screen is painted again.

use std::cell::RefCell;
use std::collections::HashMap;

use tf2_hud::anim::{Look, Looks, dress};
use tf2_hud::js::Named;
use tf2_hud::layout::{Rect, Screen};
use tf2_hud::props::Props;
use tf2_hud::scene::{Context, Embed, Op, Panel, Scene, build, paint_order};
use tf2_hud::state::State as Test;

use super::brush::{Brush, around, both, panels};
use super::elements::Element;
use super::{Bindings, Live};
use crate::scene::{Source, move_panel};

/// The file that a path of the scene is read from. Two panels of the game may have one file; each is then drawn under a
/// path of its own: in a numbered folder, or by the element's name.
pub fn real_file(path: &str) -> String {
    if path == super::targets::SECOND {
        return super::targets::MAIN.to_owned();
    }
    if let Some((before, after)) = path.split_once("/~")
        && let Some((number, after)) = after.split_once('/')
        && !number.is_empty()
        && number.bytes().all(|b| b.is_ascii_digit())
    {
        return [before, "/", after].concat();
    }
    path.to_owned()
}

/// `CHudBuildingStatusContainer`: the Engineer's four, one under the other.
fn is_stacked(file: &str) -> bool {
    let all = ["hud_obj_sentrygun", "hud_obj_dispenser", "hud_obj_tele_entrance", "hud_obj_tele_exit"];
    all.contains(&super::files::base(file).as_str())
}

/// Between a panel that was moved and the buttons under it.
const GAP: f64 = 6.0;

/// How far up a panel goes to be clear of a phone's buttons: just over those it would be on, and over any that it meets
/// then, but never off the screen. One that is half as high as the screen is no panel but has some, and stays.
fn clear(bounds: Option<Rect>, buttons: &[Rect], screen: Screen) -> f64 {
    let Some(bounds) = bounds.filter(|bounds| !buttons.is_empty() && bounds.h <= screen.h / 2.0) else { return 0.0 };
    let meets = |a: Rect, b: &Rect| {
        a.x < b.x + b.w - 2.0 && a.x + a.w > b.x + 2.0 && a.y < b.y + b.h - 2.0 && a.y + a.h > b.y + 2.0
    };
    let mut dy = 0.0;
    for _ in 0..8 {
        let at = bounds.moved(0.0, dy);
        let hits = buttons.iter().filter(|button| meets(at, button));
        let Some(top) = hits.map(|button| button.y).reduce(f64::min) else { break };
        dy = top - GAP - (bounds.y + bounds.h);
    }
    dy.max(-bounds.y).min(0.0)
}

fn bounds(nodes: &[Panel]) -> Option<Rect> {
    nodes.iter().filter(|panel| panel.shown && !panel.ops.is_empty()).map(|panel| panel.rect).reduce(around)
}

/// All that was asked while a file was built, and what was answered.
#[derive(Default)]
struct Asked {
    gates: Vec<(String, String, Option<bool>)>,
    bars: Vec<(String, String, Option<f64>)>,
    sets: Vec<(String, Vec<String>, Option<Props>)>,
    embeds: Vec<(String, String, Vec<Embed>)>,
    looks: Vec<(String, Option<Look>)>,
    drawn: Vec<(String, String, Option<String>)>,
}

fn same_embeds(a: &[Embed], b: &[Embed]) -> bool {
    let same = |(a, b): (&Embed, &Embed)| {
        a.file == b.file && a.at == b.at && a.vars.0 == b.vars.0 && a.panels.0 == b.panels.0
    };
    a.len() == b.len() && a.iter().zip(b).all(same)
}

impl Asked {
    fn holds(&self, bindings: &Bindings, host: &str, looks: &Looks) -> bool {
        self.gates.iter().all(|(file, name, had)| bindings.gate(file, name, host) == *had)
            && self.bars.iter().all(|(file, name, had)| bindings.progress(file, name) == *had)
            && self.looks.iter().all(|(name, had)| looks.get(name) == had.as_ref())
            && self.sets.iter().all(|(file, path, had)| bindings.set(file, path, host) == *had)
            && self.embeds.iter().all(|(file, name, had)| same_embeds(&bindings.embeds(file, name), had))
            && self
                .drawn
                .iter()
                .all(|(file, name, had)| bindings.draw(file, name).map(|drawing| drawing.key) == *had)
    }
}

/// What is the same for all files, or for one, and is not asked.
#[derive(Clone, PartialEq)]
struct Given {
    screen: (f64, f64),
    player: (tf2_hud::tables::Class, tf2_hud::tables::Team),
    progress: f64,
    vars: Vec<(String, String)>,
    conditions: Vec<String>,
}

struct Built {
    given: Given,
    asked: Asked,
    /// Before it is moved.
    raw: Vec<Panel>,
    raw_bounds: Option<Rect>,
    images: Vec<String>,
    dy: f64,
    nodes: Vec<Panel>,
    bounds: Option<Rect>,
}

struct Piece {
    key: String,
    z: f64,
    nodes: Vec<Panel>,
    bounds: Option<Rect>,
}

/// What a frame is made from.
pub struct Frame<'a> {
    pub live: Live<'a>,
    pub test: &'a Test,
    pub files: &'a [String],
    pub elements: Vec<Element<'a>>,
    pub vars: &'a Named<String>,
    pub looks: &'a Looks,
    /// The buttons of a phone, on the HUD's screen.
    pub buttons: &'a [Rect],
}

#[derive(Default)]
pub struct Changed {
    /// The places that are to be painted again.
    pub dirty: Vec<Rect>,
    /// How many files and elements are new.
    pub rebuilt: usize,
}

pub struct Stage {
    files: HashMap<String, Built>,
    elements: HashMap<String, Piece>,
    last: Vec<String>,
    scene: Scene,
}

impl Default for Stage {
    fn default() -> Self {
        let scene = Scene { screen: Screen { w: 0.0, h: 0.0 }, nodes: Vec::new(), images: Vec::new() };
        Self { files: HashMap::new(), elements: HashMap::new(), last: Vec::new(), scene }
    }
}

fn moved(nodes: &[Panel], dy: f64) -> Vec<Panel> {
    let mut out = nodes.to_vec();
    if dy != 0.0 {
        out.iter_mut().for_each(|panel| move_panel(panel, 0.0, dy));
    }
    out
}

impl Stage {
    pub fn scene(&self) -> &Scene {
        &self.scene
    }
    /// For another HUD, or another screen.
    pub fn forget(&mut self) {
        self.files.clear();
        self.elements.clear();
        self.last.clear();
    }

    pub fn draw(&mut self, frame: &Frame) -> Changed {
        let source = frame.live.source;
        let screen = frame.live.screen;
        let read = |path: &str| (source.read)(&real_file(path));
        let shared = Source { read: &read, ..*source };
        let bindings = Bindings::new(frame.live);
        let brush = Brush::new(&shared, screen);
        let mut changed = Changed::default();
        let mut mark = |rect: Option<Rect>| {
            changed.dirty.extend(rect.filter(|rect| rect.w > 0.0 && rect.h > 0.0));
        };
        for file in self.last.iter().filter(|file| !frame.files.contains(file)) {
            mark(self.files.get(file).and_then(|built| built.bounds));
        }
        let mut other = self.last != frame.files;
        let mut rebuilt = 0;
        let mut vars = frame.vars.clone();
        for (name, value) in bindings.vars() {
            vars.set(name, value);
        }
        let conditions = bindings.conditions();
        let mut stack = 0.0;
        for file in frame.files {
            if (shared.read)(file).is_none() {
                self.files.remove(file);
                continue;
            }
            let mut own = vars.clone();
            for (name, value) in bindings.vars_for(file) {
                own.set(name, value);
            }
            let given = Given {
                screen: (screen.w, screen.h),
                player: (frame.test.player_class, frame.test.team),
                progress: frame.test.progress,
                vars: own.0,
                conditions: [conditions.clone(), bindings.conditions_for(file)].concat(),
            };
            let stacked = is_stacked(file);
            let from = if stacked { stack } else { 0.0 };
            let place = |bounds: Option<Rect>| {
                from + clear(bounds.map(|bounds| bounds.moved(0.0, from)), frame.buttons, screen)
            };
            let was_there = self.last.contains(file);
            let old = self.files.remove(file);
            let holds = |old: &Built| old.given == given && old.asked.holds(&bindings, file, frame.looks);
            let built = match old {
                Some(old) if holds(&old) => {
                    let dy = place(old.raw_bounds);
                    if dy == old.dy {
                        if !was_there {
                            mark(old.bounds);
                        }
                        old
                    } else {
                        let nodes = moved(&old.raw, dy);
                        mark(old.bounds);
                        rebuilt += 1;
                        let bounds = bounds(&nodes);
                        mark(bounds);
                        Built { dy, nodes, bounds, ..old }
                    }
                }
                old => {
                    let (raw, images, asked) = make(&shared, &bindings, frame, file, &given, &brush);
                    let raw_bounds = bounds(&raw);
                    let dy = place(raw_bounds);
                    let nodes = moved(&raw, dy);
                    // The answers may be others and the picture the same.
                    let same = was_there && old.as_ref().is_some_and(|old| old.nodes == nodes);
                    let bounds = bounds(&nodes);
                    if !same {
                        mark(old.and_then(|old| old.bounds));
                        mark(bounds);
                        rebuilt += 1;
                    }
                    Built { given, asked, raw, raw_bounds, images, dy, nodes, bounds }
                }
            };
            if stacked && let Some(first) = built.nodes.first().filter(|first| first.is_frame) {
                stack += first.rect.h;
            }
            self.files.insert(file.clone(), built);
        }
        for element in &frame.elements {
            let old = self.elements.get(&element.id);
            if old.is_some_and(|old| old.key == element.key) {
                continue;
            }
            let mut nodes = (element.build)();
            if element.clear {
                let dy = clear(bounds(&nodes), frame.buttons, screen);
                if dy != 0.0 {
                    nodes.iter_mut().for_each(|panel| move_panel(panel, 0.0, dy));
                }
            }
            let bounds = bounds(&nodes);
            mark(old.and_then(|old| old.bounds));
            mark(bounds);
            rebuilt += 1;
            let piece = Piece { key: element.key.clone(), z: element.z, nodes, bounds };
            self.elements.insert(element.id.clone(), piece);
        }
        self.elements.retain(|id, piece| {
            let stays = frame.elements.iter().any(|element| element.id == *id);
            if !stays {
                mark(piece.bounds);
                other = true;
            }
            stays
        });
        changed.rebuilt = rebuilt;
        if other || rebuilt > 0 || !changed.dirty.is_empty() || self.scene.screen != screen {
            self.merge(frame);
        }
        self.last = frame.files.to_vec();
        changed
    }

    /// The files and the elements in the order they are painted.
    fn merge(&mut self, frame: &Frame) {
        let ids: Vec<&str> =
            frame.files.iter().map(String::as_str).chain(frame.elements.iter().map(|one| one.id.as_str())).collect();
        let count = frame.files.len();
        let heights: Vec<Option<f64>> = ids
            .iter()
            .enumerate()
            .map(|(at, id)| {
                if at >= count {
                    return self.elements.get(*id).map(|piece| piece.z);
                }
                let first = self.files.get(*id).map(|built| built.nodes.first());
                first.map(|first| first.filter(|first| first.is_frame).map_or(0.0, |first| first.z))
            })
            .collect();
        let mut nodes = Vec::new();
        let mut images = Named::default();
        for at in paint_order(&ids, &heights) {
            let (own, more): (&[Panel], &[String]) = if at < count {
                self.files.get(ids[at]).map_or((&[], &[]), |built| (&built.nodes, &built.images))
            } else {
                (self.elements.get(ids[at]).map_or(&[], |piece| &piece.nodes), &[])
            };
            nodes.extend_from_slice(own);
            more.iter().for_each(|image| images.set(image.as_str(), ()));
            for op in own.iter().filter(|_| at >= count).flat_map(|panel| &panel.ops) {
                if let Op::Image(op) = op {
                    images.set(op.path.as_str(), ());
                }
            }
        }
        self.scene = Scene {
            screen: frame.live.screen,
            nodes,
            images: images.0.into_iter().map(|(image, ())| image).collect(),
        };
    }
}

fn make(
    source: &Source,
    bindings: &Bindings,
    frame: &Frame,
    file: &str,
    given: &Given,
    brush: &Brush,
) -> (Vec<Panel>, Vec<String>, Asked) {
    let asked = RefCell::new(Asked::default());
    let read = |path: &str| (source.read)(path);
    let gate = |of: &str, name: &str| {
        let answer = bindings.gate(of, name, file);
        asked.borrow_mut().gates.push((of.to_owned(), name.to_owned(), answer));
        answer
    };
    let bar = |of: &str, name: &str| {
        let answer = bindings.progress(of, name);
        asked.borrow_mut().bars.push((of.to_owned(), name.to_owned(), answer));
        answer
    };
    let set = |of: &str, path: &[String]| {
        let answer = bindings.set(of, path, file);
        asked.borrow_mut().sets.push((of.to_owned(), path.to_vec(), answer.clone()));
        answer
    };
    let embeds = |of: &str, name: &str| {
        let answer = bindings.embeds(of, name);
        asked.borrow_mut().embeds.push((of.to_owned(), name.to_owned(), answer.clone()));
        answer
    };
    let style = |of: &str, name: &str, props: Props| {
        // The pulses are of the player's own cross, and never of the one of someone he looks at.
        if of.ends_with("/spectatorguihealth.res") {
            return props;
        }
        let name = name.to_lowercase();
        asked.borrow_mut().looks.push((name.clone(), frame.looks.get(&name).cloned()));
        dress(frame.looks, &name, props)
    };
    let vars = Named(given.vars.clone());
    let context = Context {
        vars: &vars,
        progress: given.progress / 100.0,
        progress_for: Some(&bar),
        gate: Some(&gate),
        player: Some(given.player),
        style: Some(&style),
        set: Some(&set),
        conditions: &given.conditions,
        embeds: Some(&embeds),
        ..source.context(&read, frame.live.screen)
    };
    let Scene { mut nodes, images, .. } = build(&context, &[file]);
    let mut images: Named<()> = images.into_iter().map(|image| (image, ())).collect();
    let mut asked = asked.into_inner();
    // What the code paints over a panel goes after all that is in it. From the last on, so that the places of those
    // still to do stay.
    for at in (0..nodes.len()).rev() {
        let host = &nodes[at];
        if !host.shown {
            continue;
        }
        let of = if host.is_frame { file } else { &host.file };
        let name = host.key_path.last().map(|name| name.to_lowercase()).unwrap_or_default();
        let drawing = bindings.draw(of, &name);
        asked.drawn.push((of.to_owned(), name, drawing.as_ref().map(|drawing| drawing.key.clone())));
        let Some(drawing) = drawing else { continue };
        let mut inside = std::collections::HashSet::from([host.id.as_str()]);
        let mut end = at + 1;
        while let Some(next) = nodes.get(end)
            && let Some(parent) = next.parent_id.as_deref().filter(|parent| inside.contains(parent))
        {
            if drawing.under.is_some_and(|under| parent == host.id && next.name.to_lowercase() == under) {
                break;
            }
            inside.insert(&next.id);
            end += 1;
        }
        let clip = host.clip.map_or(host.rect, |clip| both(clip, host.rect));
        let drawn = panels(host, (drawing.layers)(host.rect, brush), clip);
        for op in drawn.iter().flat_map(|panel| &panel.ops) {
            if let Op::Image(op) = op {
                images.set(op.path.as_str(), ());
            }
        }
        nodes.splice(end..end, drawn);
    }
    (nodes, images.0.into_iter().map(|(image, ())| image).collect(), asked)
}
