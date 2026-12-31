//! What a [`Stage`] asks for, made from the site's files and moved on. It needs no browser: outside one the files are
//! handed to it ([`World::arrive`]).

use std::f32::consts::PI;
use std::rc::Rc;

use gl::load::Loader;
use gl::{Camera, Clear, Clip, Frame, Id, Mixer, Node, Scene, Texture, Vec3, View, vec3};
use kit::json;
use serde::Deserialize;
use tf2_loadout::bodygroups::class_variant;
use tf2_loadout::catalog::{Bodygroups, TfClass};
use tf2_loadout::jiggle::{Found, JiggleBone, setup};
use tf2_loadout::particles::bundle::{MANIFEST, PARTICLES_URL};
use tf2_loadout::particles::{Bundle, Manifest};
use tf2_loadout::skeleton::merge;
use tf2_loadout::warpaint::{self, KitScript, kit_texture_url, kit_url};
use tf2_loadout::worn::EffectSpec;

use crate::dress::{Figure, Look, SEEN, SOLID, Shaders, WANTS_DEPTH};
use crate::effect::Effect;
use crate::light::{STRENGTH, Studio};
use crate::model::{self, Model};
use crate::orbit::Orbit;
use crate::paint::Painted;
use crate::space::{Extent, m, mat, q, quat, v};
use crate::stage::{Part, Show, Stage};

/// What the page is told.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// Another player, or another item, is on its way.
    Loading,
    /// It is there.
    Ready,
    /// The model could not be had.
    Failed,
    /// Something worn could not be had. The player goes without it.
    PartFailed(String),
    /// There is no WebGL 2 here: the page shows a picture.
    NoWebGl,
    /// The graphics card is away for a moment.
    Lost,
    Back,
}

/// Seconds from one clip to the next.
const FADE: f32 = 0.25;
/// Files nothing is made of any more that are kept, for whoever goes back and forth between two hats.
const SPARE_MODELS: usize = 8;
const SPARE_FILES: usize = 48;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Model,
    Clip,
    Manifest,
    Bundle,
    Kit,
    Picture,
}

#[derive(Clone)]
enum File {
    Waiting,
    Missing,
    Model(Rc<Model>),
    Clip(Rc<Clip>),
    Manifest(Rc<Manifest>),
    Bundle(Rc<Bundle>),
    Kit(Rc<KitScript>),
    Picture(Rc<warpaint::Texture>),
}

impl File {
    /// Whether nothing but this list has it.
    fn is_spare(&self) -> bool {
        match self {
            Self::Waiting | Self::Manifest(_) => false,
            Self::Missing => true,
            Self::Model(of) => Rc::strong_count(of) == 1,
            Self::Clip(of) => Rc::strong_count(of) == 1,
            Self::Bundle(of) => Rc::strong_count(of) == 1,
            Self::Kit(of) => Rc::strong_count(of) == 1,
            Self::Picture(of) => Rc::strong_count(of) == 1,
        }
    }
}

/// The files that were asked for, the oldest first.
#[derive(Default)]
struct Files {
    loader: Loader,
    all: Vec<(String, Kind, File)>,
}

impl Files {
    /// What there is of a file, which is asked for if it was not.
    fn get(&mut self, url: &str, kind: Kind) -> File {
        if let Some((.., file)) = self.all.iter().find(|(had, ..)| had == url) {
            return file.clone();
        }
        self.loader.fetch(url);
        self.all.push((url.to_owned(), kind, File::Waiting));
        File::Waiting
    }

    fn put(&mut self, url: &str, file: File) {
        if let Some(had) = self.all.iter_mut().find(|(had, ..)| had == url) {
            had.2 = file;
        }
    }

    fn sweep(&mut self, scene: &mut Scene) {
        let (mut models, mut others) = (0, 0);
        // The youngest stay.
        for at in (0..self.all.len()).rev() {
            let (_, kind, file) = &self.all[at];
            if !file.is_spare() {
                continue;
            }
            let (count, most) =
                if *kind == Kind::Model { (&mut models, SPARE_MODELS) } else { (&mut others, SPARE_FILES) };
            *count += 1;
            if *count > most
                && let (.., File::Model(model)) = self.all.remove(at)
            {
                model.forget(scene);
            }
        }
    }
}

/// Something that is worn, or the one item.
struct Mounted {
    part: Part,
    figure: Option<Figure>,
    /// It could not be had, or there is no bone for it.
    failed: bool,
    jiggle: Vec<JiggleBone<Id<Node>>>,
    painted: Painted,
    effect: Option<Effect>,
}

impl Mounted {
    fn new(part: Part) -> Self {
        Self { part, figure: None, failed: false, jiggle: Vec::new(), painted: Painted::default(), effect: None }
    }
    fn remove(&mut self, scene: &mut Scene) {
        if let Some(figure) = self.figure.take() {
            figure.remove(scene);
        }
        self.painted.forget(scene);
    }
}

struct Body {
    figure: Figure,
    mixer: Mixer,
    /// The file of each clip it has, by its number in the mixer. None is its own idle.
    clips: Vec<(Option<String>, usize)>,
    playing: Option<usize>,
    effect: Option<Effect>,
}

pub struct World {
    pub scene: Scene,
    pub orbit: Option<Orbit>,
    stage: Option<Stage>,
    files: Files,
    /// Everything that is seen, which may turn, in the light.
    root: Id<Node>,
    table: Id<Node>,
    studio: Studio,
    shaders: Shaders,
    body: Option<Body>,
    parts: Vec<Mounted>,
    events: Vec<Event>,
    ready: bool,
    failed: bool,
    still: bool,
    /// Something changed since the last picture.
    stale: bool,
    /// Width by height, and the one the view was framed for.
    aspect: f32,
    /// Of the canvas, in pixels of the page.
    height: f32,
    framed: Option<f32>,
    /// Pictures that were sent for, and those of them that are here. A model is not shown before its own are.
    pantry: Id<Node>,
    wanted: Vec<Id<Texture>>,
    here: Vec<Id<Texture>>,
    /// Pictures of war paints, whose pixels are needed: the browser reads them ([`World::decoded`]).
    undecoded: Vec<(String, Vec<u8>)>,
    clock: Box<dyn Fn() -> f64>,
}

impl World {
    /// `clock` gives milliseconds.
    pub fn new(clock: impl Fn() -> f64 + 'static) -> Self {
        let mut scene = Scene::new();
        let root = scene.add(None, Node::group());
        let table = scene.add(root, Node::group());
        let pantry = scene.add(None, Node::group());
        let studio = Studio::new(&mut scene, root);
        let shaders = Shaders::new(&mut scene);
        Self {
            scene,
            orbit: None,
            stage: None,
            files: Files::default(),
            root,
            table,
            studio,
            shaders,
            body: None,
            parts: Vec::new(),
            events: Vec::new(),
            ready: false,
            failed: false,
            still: false,
            stale: true,
            aspect: 1.0,
            height: 1.0,
            framed: None,
            pantry,
            wanted: Vec::new(),
            here: Vec::new(),
            undecoded: Vec::new(),
            clock: Box::new(clock),
        }
    }

    // ── What is asked ───────────────────────────────────────────────────────────────────────────────────────────────

    /// Shows another stage. What both have stays as it is.
    pub fn set(&mut self, stage: &Stage) {
        if self.stage.as_ref() == Some(stage) {
            return;
        }
        let same = match (self.stage.as_ref().map(|stage| &stage.show), &stage.show) {
            (Some(Show::Player(had)), Show::Player(new)) => had.body == new.body && had.class == new.class,
            (Some(Show::Item(had)), Show::Item(new)) => had.part.url == new.part.url,
            _ => false,
        };
        if !same {
            self.clear();
            self.events.push(Event::Loading);
        }
        let parts = match &stage.show {
            Show::Player(player) => player.parts.clone(),
            Show::Item(item) => vec![item.part.clone()],
        };
        let mut had = std::mem::take(&mut self.parts);
        for part in parts {
            let at = had.iter().position(|one| one.part.key == part.key && one.part.url == part.url);
            self.parts.push(match at.map(|at| had.swap_remove(at)) {
                Some(one) => Mounted { part, ..one },
                None => Mounted::new(part),
            });
        }
        had.iter_mut().for_each(|one| one.remove(&mut self.scene));
        self.stage = Some(stage.clone());
        self.files.sweep(&mut self.scene);
        self.stock();
        self.go_on();
    }

    /// Takes everything off the stage.
    fn clear(&mut self) {
        self.parts.iter_mut().for_each(|one| one.remove(&mut self.scene));
        self.parts.clear();
        if let Some(body) = self.body.take() {
            body.figure.remove(&mut self.scene);
        }
        self.scene[self.table].rot = gl::Quat::IDENTITY;
        (self.orbit, self.framed, self.ready, self.failed) = (None, None, false, false);
    }

    pub fn events(&mut self) -> Vec<Event> {
        std::mem::take(&mut self.events)
    }
    pub fn tell(&mut self, event: Event) {
        self.events.push(event);
    }

    /// Nothing moves by itself.
    pub fn set_still(&mut self, still: bool) {
        if std::mem::replace(&mut self.still, still) != still {
            self.stale = true;
            if let Some(body) = &mut self.body
                && let Some(at) = body.playing.take()
            {
                start(body, at, still);
            }
        }
    }

    pub fn reset_view(&mut self) {
        if let Some(orbit) = &mut self.orbit {
            orbit.reset();
        }
        // The canvas may have another shape by now.
        self.framed = None;
        self.stale = true;
    }

    /// The canvas has another size.
    pub fn resize(&mut self, width: f32, height: f32) {
        (self.aspect, self.height) = (width / height.max(1.0), height);
        if let Some(orbit) = &mut self.orbit {
            orbit.height = height;
        }
        self.stale = true;
    }

    // ── Files ───────────────────────────────────────────────────────────────────────────────────────────────────────

    /// The files that are still to come.
    pub fn waiting(&self) -> Vec<&str> {
        self.files.all.iter().filter(|(.., file)| matches!(file, File::Waiting)).map(|(url, ..)| url.as_str()).collect()
    }

    /// A file came, or could not be had.
    pub fn arrive(&mut self, url: &str, bytes: Option<Vec<u8>>) {
        self.files.loader.arrive(url, bytes);
    }

    fn receive(&mut self) {
        let all = self.files.loader.arrived();
        let any = !all.is_empty();
        for (url, bytes) in all {
            let Some(kind) = self.files.all.iter().find(|(had, ..)| *had == url).map(|(_, kind, _)| *kind) else {
                continue;
            };
            let file = match (kind, bytes) {
                (Kind::Picture, Some(bytes)) => {
                    self.undecoded.push((url, bytes));
                    continue;
                }
                (_, None) => None,
                (Kind::Model, Some(bytes)) => {
                    model::read(&mut self.scene, &bytes, &url).ok().map(|model| File::Model(Rc::new(model)))
                }
                (Kind::Clip, Some(bytes)) => model::clip(&bytes).map(|clip| File::Clip(Rc::new(clip))),
                (Kind::Manifest, Some(bytes)) => read(&bytes).map(|of| File::Manifest(Rc::new(of))),
                (Kind::Bundle, Some(bytes)) => {
                    /// How the file is written: another way is not for us.
                    #[derive(Deserialize)]
                    struct Version {
                        v: f64,
                    }
                    read(&bytes)
                        .filter(|version: &Version| version.v == 1.0)
                        .and_then(|_| read(&bytes))
                        .map(|of| File::Bundle(Rc::new(of)))
                }
                (Kind::Kit, Some(bytes)) => read(&bytes).map(|of| File::Kit(Rc::new(of))),
            };
            self.files.put(&url, file.unwrap_or(File::Missing));
        }
        if any {
            self.stock();
            self.go_on();
        }
    }

    /// An effect is asked for whose file is still to come.
    pub fn awaits_effects(&self) -> bool {
        let of = |kind| matches!(kind, Kind::Manifest | Kind::Bundle);
        self.files.all.iter().any(|(_, kind, file)| of(*kind) && matches!(file, File::Waiting))
    }

    /// The pictures whose pixels are wanted, as the files have them.
    pub fn undecoded(&mut self) -> Vec<(String, Vec<u8>)> {
        std::mem::take(&mut self.undecoded)
    }

    /// Their pixels, four bytes each, or nothing for one that is no picture.
    pub fn decoded(&mut self, url: &str, picture: Option<(usize, usize, Vec<u8>)>) {
        let picture = picture.and_then(|(width, height, rgba)| warpaint::Texture::new(width, height, &rgba));
        self.files.put(url, picture.map_or(File::Missing, |picture| File::Picture(Rc::new(picture))));
        self.stale = true;
    }

    /// Puts the pictures that models need where the renderer can be told to fetch them ([`World::pantry`]).
    fn stock(&mut self) {
        let blue = self.stage.as_ref().is_some_and(|stage| stage.team == tf2_loadout::models::Team::Blu);
        let mut all = Vec::new();
        for (.., file) in &self.files.all {
            if let File::Model(model) = file {
                all.extend(model.pictures[0].iter().chain(model.pictures[1].iter().filter(|_| blue)).copied());
            }
        }
        all.retain(|id| !self.wanted.contains(id));
        if all.is_empty() {
            return;
        }
        let corner = self.scene.geometry(gl::shape::plane(1.0, 1.0, 1, 1));
        for id in all {
            self.wanted.push(id);
            let shelf = self.scene.material(gl::Material::basic(Vec3::ONE).map(id));
            self.scene.add(self.pantry, Node::mesh(corner, shelf));
        }
    }

    /// What the renderer has to prepare, when there are pictures it was not yet asked for. Once none is on its way any
    /// more, say so with [`World::pictures_came`].
    pub fn pantry(&self) -> Option<Id<Node>> {
        (!self.scene[self.pantry].children().is_empty()).then_some(self.pantry)
    }

    pub fn pictures_came(&mut self) {
        for shelf in self.scene[self.pantry].children().to_vec() {
            if let gl::What::Mesh(corner, material) = self.scene[shelf].what {
                self.scene.drop_geometry(corner);
                self.here.extend(self.scene.drop_material(material).and_then(|material| material.map));
            }
            self.scene.remove(shelf);
        }
        self.go_on();
    }

    /// The graphics card forgot everything: its pictures have to come again.
    pub fn lost(&mut self) {
        self.here.clear();
        self.wanted.clear();
        self.stock();
        self.go_on();
    }

    // ── Making it ───────────────────────────────────────────────────────────────────────────────────────────────────

    /// Makes what can be made of the files that are here.
    fn go_on(&mut self) {
        self.stale = true;
        self.wanted.retain(|id| self.scene.get_texture(*id).is_some());
        self.here.retain(|id| self.scene.get_texture(*id).is_some());
        let Some(stage) = self.stage.clone() else { return };
        if let Show::Player(player) = &stage.show {
            if let Some(clip) = &player.clip {
                self.files.get(clip, Kind::Clip);
            }
            if self.body.is_none() {
                match self.files.get(&player.body, Kind::Model) {
                    File::Model(model) => self.embody(model),
                    File::Missing => self.fail(),
                    _ => {}
                }
            }
            self.play(player.clip.as_deref());
        }
        for at in 0..self.parts.len() {
            if self.parts[at].figure.is_none() && !self.parts[at].failed {
                match self.files.get(&self.parts[at].part.url.clone(), Kind::Model) {
                    File::Model(model) => self.mount(at, model),
                    File::Missing => self.miss(at),
                    _ => {}
                }
            }
        }
        self.effects(&stage);
        self.dress(&stage);
        let first = match &stage.show {
            Show::Player(_) => self.body.as_ref().map(|body| &body.figure),
            Show::Item(_) => self.parts.first().and_then(|one| one.figure.as_ref()),
        };
        if !self.ready && first.is_some_and(|figure| self.has_pictures(figure)) {
            self.ready = true;
            self.events.push(Event::Ready);
        }
    }

    fn fail(&mut self) {
        if !std::mem::replace(&mut self.failed, true) {
            self.events.push(Event::Failed);
        }
    }

    fn miss(&mut self, at: usize) {
        self.parts[at].failed = true;
        if self.stage.as_ref().is_some_and(|stage| matches!(stage.show, Show::Item(_))) {
            self.fail();
        } else {
            self.events.push(Event::PartFailed(self.parts[at].part.key.clone()));
        }
    }

    fn has_pictures(&self, figure: &Figure) -> bool {
        figure.model.pictures[0].iter().all(|id| self.here.contains(id))
    }

    fn embody(&mut self, model: Rc<Model>) {
        let mut figure = Figure::new(&mut self.scene, model.clone(), self.table, self.shaders);
        let mut mixer = Mixer::new(figure.actor.root);
        let mut clips = Vec::new();
        if let Some(idle) = model.prefab.clips.iter().find(|clip| clip.name == "idle") {
            clips.push((None, mixer.add(&self.scene, idle.clone())));
            mixer.play(clips[0].1);
        }
        // It is measured in its first pose, and what it wears hangs on it as that is.
        mixer.update(&mut self.scene, 0.0);
        self.scene.settle(self.root);
        figure.measure(&self.scene);
        let playing = clips.first().map(|_| 0);
        self.body = Some(Body { figure, mixer, clips, playing, effect: None });
    }

    fn play(&mut self, wanted: Option<&str>) {
        let Some(body) = &mut self.body else { return };
        let had = |body: &Body, wanted: Option<&str>| body.clips.iter().position(|(url, _)| url.as_deref() == wanted);
        let mut next = had(body, wanted);
        if let (None, Some(url)) = (next, wanted) {
            if let File::Clip(clip) = self.files.get(url, Kind::Clip) {
                body.clips.push((Some(url.to_owned()), body.mixer.add(&self.scene, (*clip).clone())));
                next = Some(body.clips.len() - 1);
            } else {
                // The idle goes on while the clip is on its way, and when there is none.
                next = had(body, None);
            }
        }
        if let Some(next) = next.filter(|next| body.playing != Some(*next)) {
            start(body, next, self.still);
        }
    }

    /// Hangs something on the player, or puts the one item on the stage.
    fn mount(&mut self, at: usize, model: Rc<Model>) {
        let scene = &mut self.scene;
        let Some(Show::Player(_)) = self.stage.as_ref().map(|stage| &stage.show) else {
            let mut figure = Figure::new(scene, model, self.table, self.shaders);
            scene.settle(self.root);
            figure.measure(scene);
            self.parts[at].figure = Some(figure);
            return;
        };
        let Some(body) = &self.body else { return };
        let player = &body.figure;
        let mut ways = model.notes.attach.iter().flat_map(|first| std::iter::once(first).chain(&first.fallbacks));
        let place = ways.find_map(|way| Some((scene.find(player.actor.root, &way.bone)?, mat(&way.pose))));
        // Without a bone it would lie at the player's feet.
        let Some((bone, pose)) = place else { return self.miss(at) };
        let joints = if model.notes.bone_merge { model.joints() } else { Vec::new() };
        let merged = merge(&joints, &player.model.joints());

        let mut figure =
            Figure::new(scene, model.clone(), if merged.is_some() { player.actor.root } else { bone }, self.shaders);
        figure.unname(scene);
        if let Some(merged) = merged {
            let own = |at: usize| figure.actor.nodes[model.bones[at].0];
            let theirs = |at: usize| player.actor.nodes[player.model.bones[at].0];
            for mesh in &figure.actor.meshes {
                let Some(skin) = scene[*mesh].skin else { continue };
                for joint in &mut scene[skin].joints {
                    let known = (0..joints.len()).find(|at| own(*at) == *joint);
                    if let Some(to) = known.and_then(|at| merged.joints[at]) {
                        *joint = theirs(to);
                    }
                }
            }
            for (loose, under) in &merged.moved {
                scene.put(own(*loose), theirs(*under));
            }
            // Its copies of the player's bones hold nothing up any more.
            for (at, swapped) in merged.joints.iter().enumerate() {
                if swapped.is_some() {
                    scene.remove(own(at));
                }
            }
            figure.moved = merged.moved.iter().map(|(loose, _)| own(*loose)).collect();
        } else {
            let (scale, rot, at) = pose.to_scale_rotation_translation();
            let root = &mut scene[figure.actor.root];
            (root.at, root.rot, root.scale) = (at, rot, scale);
        }
        scene.settle(self.root);
        figure.measure(scene);
        let bones: Vec<usize> = model.bones.iter().map(|(node, _)| *node).collect();
        let find = |name: &str| {
            let node = *bones.iter().find(|node| model.name(**node) == name)?;
            let bone = figure.actor.nodes[node];
            let rest = q(scene.get(bone)?.rot);
            let above = std::iter::successors(Some(bone), |at| scene.get(*at)?.parent());
            Some(Found { bone, depth: above.count(), rest })
        };
        let jiggle = setup(&model.notes.jiggle, find);
        let one = &mut self.parts[at];
        (one.jiggle, one.figure) = (jiggle, Some(figure));
    }

    /// Makes the effects that are asked for, and takes away those that are not.
    fn effects(&mut self, stage: &Stage) {
        let wanted = if let Show::Player(player) = &stage.show { player.effect.clone() } else { None };
        if let Some(mut body) = self.body.take() {
            let had = body.effect.take();
            let notes = body.figure.model.effects.clone();
            body.effect =
                self.effect(had, wanted.as_ref(), |bundle, spec| Effect::new(bundle, spec, Some(&notes), Some(&notes)));
            self.body = Some(body);
        }
        let player = self.body.as_ref().map(|body| body.figure.model.effects.clone());
        for at in 0..self.parts.len() {
            let Some(notes) = self.parts[at].figure.as_ref().map(|figure| figure.model.effects.clone()) else {
                continue;
            };
            let (had, wanted) = (self.parts[at].effect.take(), self.parts[at].part.effect.clone());
            self.parts[at].effect = self.effect(had, wanted.as_ref(), |bundle, spec| {
                Effect::new(bundle, spec, Some(&notes), player.as_deref())
            });
        }
    }

    fn effect(
        &mut self,
        had: Option<Effect>,
        wanted: Option<&EffectSpec>,
        make: impl FnOnce(Rc<Bundle>, EffectSpec) -> Option<Effect>,
    ) -> Option<Effect> {
        let wanted = wanted?;
        if had.as_ref().is_some_and(|had| had.spec == *wanted) {
            return had;
        }
        let File::Manifest(manifest) = self.files.get(&[PARTICLES_URL, MANIFEST].concat(), Kind::Manifest) else {
            return None;
        };
        let path = manifest.path(wanted.id, wanted.suffix.as_deref())?;
        let File::Bundle(bundle) = self.files.get(&[PARTICLES_URL, path].concat(), Kind::Bundle) else { return None };
        make(bundle, wanted.clone())
    }

    /// The team, the paint, the shapes and the lights of everything.
    fn dress(&mut self, stage: &Stage) {
        let ready = |id: Id<Texture>| self.here.contains(&id);
        let class: Option<TfClass> = match &stage.show {
            Show::Player(player) => Some(player.class),
            Show::Item(item) => item.class,
        };
        let shapes: Bodygroups = class.map(class_variant).unwrap_or_default();
        for one in &self.parts {
            let Some(figure) = &one.figure else { continue };
            let look = Look {
                team: stage.team,
                tint: one.part.tint.as_deref(),
                paint: one.painted.picture(one.part.paint.as_ref()),
                festive: one.part.festive,
                shapes: &shapes,
            };
            figure.dress(&mut self.scene, &look, ready);
            self.scene[figure.actor.root].visible = self.has_pictures(figure);
        }
        if let (Some(body), Show::Player(player)) = (&self.body, &stage.show) {
            let look = Look { team: stage.team, tint: None, paint: None, festive: false, shapes: &player.bodygroups };
            body.figure.dress(&mut self.scene, &look, ready);
            self.scene[body.figure.actor.root].visible = self.has_pictures(&body.figure);
        }
    }

    /// Makes one war paint's picture, if one is wanted and its files are here. It takes the time of a few frames, so it
    /// is one at a time, and of a slider that is dragged always the last.
    fn paint(&mut self) {
        for at in 0..self.parts.len() {
            let Some(wanted) = self.parts[at].part.paint.clone() else { continue };
            if self.parts[at].figure.is_none() || self.parts[at].painted.is(&wanted) {
                continue;
            }
            let File::Kit(kit) = self.files.get(&kit_url(&wanted.script), Kind::Kit) else { continue };
            let Some(tree) = kit.tree(wanted.wear) else { continue };
            let mut pictures = Vec::new();
            let mut whole = true;
            for path in tree.textures() {
                match self.files.get(&kit_texture_url(path), Kind::Picture) {
                    File::Picture(picture) => pictures.push((path.to_owned(), picture)),
                    File::Missing => {
                        let plain = warpaint::Texture::missing(path).map(|plain| (path.to_owned(), Rc::new(plain)));
                        pictures.extend(plain);
                    }
                    _ => whole = false,
                }
            }
            if whole {
                self.parts[at].painted.make(&mut self.scene, &wanted, &kit, &pictures);
                if let Some(stage) = self.stage.clone() {
                    self.dress(&stage);
                }
                self.stale = true;
                return;
            }
        }
    }

    // ── Moving it ───────────────────────────────────────────────────────────────────────────────────────────────────

    /// Goes on by `dt` seconds.
    pub fn step(&mut self, dt: f32) {
        self.receive();
        self.paint();
        self.view_all();
        let dt = dt.clamp(0.0, 0.1);
        let gone = if self.still { 0.0 } else { dt };
        if let Some(orbit) = &mut self.orbit {
            orbit.step(dt, self.still);
        }
        let turning = self.stage.as_ref().map_or(0.0, |stage| stage.turning) * gone;
        if turning != 0.0 {
            self.scene[self.table].rot *= gl::Quat::from_rotation_y(turning);
        }
        if let Some(body) = &mut self.body {
            body.mixer.update(&mut self.scene, gone);
        }
        // After the body has moved, so that what hangs on it feels this frame's motion.
        for one in self.parts.iter_mut().filter(|_| gone > 0.0) {
            for bone in &mut one.jiggle {
                let Some(node) = self.scene.get(bone.bone) else { continue };
                let (at, scale) = (v(node.at), v(node.scale));
                let parent = node.parent().map_or(gl::Mat4::IDENTITY, |parent| self.scene.world(parent));
                self.scene[bone.bone].rot = quat(bone.step(gone.into(), &m(parent), at, scale));
            }
        }
        self.scene.settle(self.root);
        let camera = self.camera();
        self.studio.follow(&mut self.scene, &camera);
        if !self.ready {
            return;
        }
        let (scene, clock) = (&self.scene, &*self.clock);
        for one in &mut self.parts {
            let (Some(figure), Some(effect)) = (&one.figure, &mut one.effect) else { continue };
            let body = self.body.as_ref().map(|body| &body.figure);
            effect.step(gone.into(), scene, figure, body, &camera, clock);
        }
        if let Some(Body { figure, effect: Some(effect), .. }) = &mut self.body {
            effect.step(gone.into(), scene, figure, Some(figure), &camera, clock);
        }
    }

    /// Frames what is there, once it is there, and again when the canvas gets another shape before anyone touched it.
    fn view_all(&mut self) {
        let Some(stage) = &self.stage else { return };
        let touched = self.orbit.as_ref().is_some_and(|orbit| orbit.touched);
        if self.framed == Some(self.aspect) || touched {
            return;
        }
        let player = matches!(stage.show, Show::Player(_));
        let figure = if player {
            self.body.as_ref().map(|body| &body.figure)
        } else {
            self.parts.first().and_then(|one| one.figure.as_ref())
        };
        let Some(figure) = figure else { return };
        let mut orbit = frame(&figure.extent(&self.scene), player, self.aspect);
        orbit.height = self.height;
        (self.orbit, self.framed) = (Some(orbit), Some(self.aspect));
    }

    pub fn camera(&self) -> Camera {
        let Some(orbit) = &self.orbit else { return Camera::new(30.0, 0.1, 100.0).look(vec3(0.0, 1.0, 4.0), Vec3::Y) };
        orbit.camera(orbit.away() / 100.0, orbit.away() * 100.0)
    }

    /// Whether another picture will look different from this one.
    pub fn is_moving(&self) -> bool {
        let busy = !self.waiting().is_empty() || !self.undecoded.is_empty() || self.pantry().is_some();
        let orbit = self.orbit.as_ref().is_some_and(Orbit::moving);
        let turning = self.stage.as_ref().is_some_and(|stage| stage.turning != 0.0);
        let alive = self.body.is_some() || turning || self.parts.iter().any(|one| one.effect.is_some());
        self.stale || busy || orbit || alive && !self.still
    }
    pub fn drawn(&mut self) {
        self.stale = false;
    }

    /// The picture, and with `depth` the same picture as distances alone, of what is solid.
    pub fn frame(&mut self, into: Option<Id<Texture>>, depth: bool) -> Frame {
        self.scene.uniforms.set(WANTS_DEPTH, f32::from(u8::from(depth)));
        let camera = self.camera();
        let clear = if depth { Clear::Color(Vec3::splat(camera.far)) } else { Clear::Transparent };
        let mut view = View::new(self.root, camera).clear(clear).environment(self.studio.around, STRENGTH);
        (view.into, view.layers) = (into, if depth { SOLID } else { SEEN });
        // Lamps are nodes too, and shine where they are seen.
        Frame::of(view)
    }

    /// The effects there are, in the order they are drawn.
    pub fn effects_shown(&self) -> impl Iterator<Item = &Effect> {
        let body = self.body.as_ref().and_then(|body| body.effect.as_ref());
        self.parts.iter().filter_map(|one| one.effect.as_ref()).chain(body).filter(|_| self.ready)
    }
}

/// Begins a clip where the one before it fades. Under the Still setting it is shown at once, in the middle of what it
/// does: that says more of a taunt than how it begins.
fn start(body: &mut Body, next: usize, still: bool) {
    let had = body.playing.replace(next).map(|at| body.clips[at].1);
    let (own, at) = (body.clips[next].0.is_none(), body.clips[next].1);
    if still {
        body.mixer.stop_all();
        let action = body.mixer.restart(at);
        action.time = if own { 0.0 } else { action.clip().duration / 2.0 };
    } else if let Some(had) = had.filter(|had| *had != at) {
        body.mixer.cross(had, at, FADE);
    } else {
        body.mixer.restart(at);
    }
}

fn read<T: serde::de::DeserializeOwned>(bytes: &[u8]) -> Option<T> {
    json::read(std::str::from_utf8(bytes).ok()?)
}

/// The view that shows all of it: a player from the front, an item from above its right.
fn frame(extent: &Extent, player: bool, aspect: f32) -> Orbit {
    const ROOM: f32 = 1.15;
    let (size, middle) = (extent.size(), extent.middle());
    if player {
        const FOV: f32 = 30.0;
        let half = size.y.max(size.x / aspect).max(0.01) / 2.0;
        let away = half / (FOV.to_radians() / 2.0).tan() * ROOM;
        let far = [(size.y * 0.8).min(away), (size.y * 3.5).max(away)];
        return Orbit::new(FOV, middle, middle + Vec3::Z * away, far, [PI / 3.0, PI * 2.0 / 3.0]);
    }
    const FOV: f32 = 35.0;
    let radius = (size.length() / 2.0).max(0.01);
    let away = radius / (FOV.to_radians() / 2.0).sin() * ROOM;
    let eye = middle + vec3(0.7, 0.4, 1.0).normalize() * away;
    Orbit::new(FOV, middle, eye, [radius * 1.2, radius * 8.0], [0.0, PI])
}

#[cfg(test)]
mod tests;
