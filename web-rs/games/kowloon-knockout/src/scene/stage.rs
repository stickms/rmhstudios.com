//! The menus' two pictures (`MenuBackdrop.tsx`, `MenuFighters3D.tsx`, `arena/{FighterPreview3D,SceneKit}.tsx`): the
//! street with two fighters sparring on it, and the chosen fighter turning on the choosing screen.

use gl::{
    Camera, Frame, Id, Light, Material, Node, Scene, Shader, Texture, Tone, View, hex, shape, texture::Format, vec3,
    vec4,
};

use super::fighter::{Fighter, Library, Shown, Sources};
use super::impact::{Bus, Effects};
use super::script::{self, Quality, SEAT_COLORS, Shake};
use super::street::{STILL_TIME, Street, buffer_size};
use crate::engine::Class;

const FOV: f32 = 34.0;

/// The neon rig: a warm key, a pink rim, a cyan rim, a violet fill, and a sky of plum.
fn rig(scene: &mut Scene, parent: Id<Node>, lights: u8, strength: f32, muted: bool) {
    let c: [u32; 6] = if muted {
        [0x8d85b4, 0x1c1426, 0xe6d6ca, 0xc86a98, 0x6fb2c2, 0x8a78bc]
    } else {
        [0x9a86d6, 0x1a0b24, 0xffd9c0, 0xff2e88, 0x46e6ff, 0x8f5cff]
    };
    let sky = Light::Sky { sky: hex(c[0]) * 0.85 * strength, ground: hex(c[1]) * 0.85 * strength };
    scene.add(parent, Node::light(sky).at(0.0, 1.0, 0.0));
    scene.add(parent, Node::light(Light::sun(hex(c[2]) * 1.6 * strength)).at(2.5, 4.5, 4.0));
    scene.add(parent, Node::light(Light::lamp(hex(c[3]) * 34.0 * strength, 14.0)).at(-3.2, 2.2, -1.4));
    if lights >= 2 {
        scene.add(parent, Node::light(Light::lamp(hex(c[4]) * 30.0 * strength, 14.0)).at(3.4, 2.0, -1.2));
    }
    if lights >= 3 {
        scene.add(parent, Node::light(Light::lamp(hex(c[5]) * 7.0 * strength, 10.0)).at(0.0, 0.8, 3.2));
    }
}

fn clear(scene: &mut Scene, fighters: &mut Vec<Fighter>) {
    for fighter in fighters.drain(..) {
        fighter.remove(scene);
    }
}

fn take<'a>(scene: &mut Scene, fighters: &'a mut Vec<Fighter>, parent: Id<Node>, shown: &Shown) -> &'a mut Fighter {
    let at = fighters.iter().position(|f| f.seat == shown.now.seat);
    let at = match at {
        Some(at) if fighters[at].model == shown.now.model => at,
        other => {
            if let Some(at) = other {
                fighters.remove(at).remove(scene);
            }
            fighters.push(Fighter::new(scene, parent, shown));
            fighters.len() - 1
        }
    };
    &mut fighters[at]
}

/// The menu: the street as a picture behind, the duel in front.
pub struct Menu {
    backdrop: Id<Node>,
    sheet: Id<Node>,
    picture: Id<Texture>,
    street: Street,
    painted: bool,
    root: Id<Node>,
    lights: Option<(Id<Node>, u8)>,
    muted: Id<Shader>,
    fighters: Vec<Fighter>,
    bus: Bus,
    effects: Option<Effects>,
    shake: Shake,
    pub models: Option<[&'static str; 2]>,
    rounds: usize,
    clock: f64,
    time: f64,
}

/// A menu's choice for this moment.
pub struct MenuNow<'a> {
    pub quality: Quality,
    /// The canvas, in CSS pixels, and whether the window is taller than wide.
    pub size: (f64, f64),
    pub still: bool,
    pub roster: &'a [&'static str],
}

impl Menu {
    pub fn new(scene: &mut Scene) -> Self {
        let backdrop = scene.add(None, Node::group());
        let picture = {
            let mut texture = Texture::data(1, 1, Format::Rgba8, vec![5, 2, 13, 255]).sharp();
            // Colours as a screen has them.
            (texture.mips, texture.srgb) = (false, true);
            scene.texture(texture)
        };
        let mut paint = Material::basic(vec3(1.0, 1.0, 1.0)).map(picture);
        paint.toned = false;
        // The first row of the pixels is the top.
        paint.uv = vec4(1.0, -1.0, 0.0, 1.0);
        let paint = scene.material(paint);
        let plane = scene.geometry(shape::plane(1.0, 1.0, 1, 1));
        let sheet = scene.add(backdrop, Node::mesh(plane, paint).always());
        let root = scene.add(None, Node::group());
        // Set-dressing: half the colour, a tenth darker.
        let muted = scene.shader(Shader {
            output: "light = (mix(vec3(dot(light, vec3(0.2126, 0.7152, 0.0722))), light, 0.5)) * 0.9;".to_owned(),
            ..Shader::default()
        });
        Self {
            backdrop,
            sheet,
            picture,
            street: Street::new(320, 180),
            painted: false,
            root,
            lights: None,
            muted,
            fighters: Vec::new(),
            bus: Bus::default(),
            effects: None,
            shake: Shake::default(),
            models: None,
            rounds: 0,
            clock: 0.0,
            time: 0.0,
        }
    }

    /// `dt` seconds, `now` milliseconds.
    #[allow(clippy::too_many_arguments)]
    pub fn step(
        &mut self,
        scene: &mut Scene,
        library: &mut Library,
        sources: &Sources,
        menu: &MenuNow,
        dt: f32,
        now: f64,
    ) {
        library.take(scene);
        self.time += f64::from(dt);
        let (width, height) = menu.size;
        let size = buffer_size(width, height);
        if (self.street.width, self.street.height) != size {
            self.street = Street::new(size.0, size.1);
            self.painted = false;
        }
        if !menu.still || !self.painted {
            let shaken = if menu.still { (0, 0, 0.0) } else { self.shake.read(now) };
            self.street.draw(if menu.still { STILL_TIME } else { self.time }, shaken);
            self.painted = true;
            let (w, h) = (self.street.width as u32, self.street.height as u32);
            let pixels = self.street.pixels.clone();
            let texture = &mut scene[self.picture];
            texture.source = gl::texture::Source::Pixels { width: w, height: h, format: Format::Rgba8, data: pixels };
        }

        if menu.still || menu.quality.mode == script::Mode::Off {
            clear(scene, &mut self.fighters);
            return;
        }
        if self.lights.is_none_or(|(_, lights)| lights != menu.quality.lights) {
            if let Some((group, _)) = self.lights {
                scene.remove(group);
            }
            let group = scene.add(self.root, Node::group());
            rig(scene, group, menu.quality.lights, 0.8, true);
            self.lights = Some((group, menu.quality.lights));
        }
        let root = self.root;
        let (cap, lite) = match (menu.quality.lights >= 3, menu.quality.mode == script::Mode::Pixel) {
            (true, true) => (56, false),
            (true, false) => (90, false),
            _ => (36, true),
        };
        let effects = self.effects.get_or_insert_with(|| Effects::new(scene, root, cap, 0, lite));
        (effects.spark_cap, effects.lite) = (cap, lite);

        // A fresh pair every other loop.
        let models = *self.models.get_or_insert_with(|| script::pick_matchup(menu.roster, 0, None));
        let before = self.clock;
        self.clock += f64::from(dt.min(0.1));
        self.bus.step(dt, now);
        for impact in script::duel_impacts(before, self.clock) {
            let prof = self.bus.emit(&impact, now);
            self.shake.push(prof.trauma, now);
            effects.show(&impact, &prof);
        }
        let lap = (self.clock / script::period()) as usize;
        if lap != (before / script::period()) as usize && lap.is_multiple_of(2) {
            self.rounds += 1;
            self.models = Some(script::pick_matchup(menu.roster, self.rounds, Some(models)));
        }
        for (seat, pose) in script::duel_at(self.clock).into_iter().enumerate() {
            let class = [Class::JadeDragon, Class::RedPhoenix][seat];
            let mut drawn = script::actor(seat as u8, class, models[seat]);
            pose.onto(&mut drawn);
            let (color, accent) = SEAT_COLORS[seat];
            let shown = Shown { now: drawn, color, accent };
            let fighter = take(scene, &mut self.fighters, root, &shown);
            fighter.step(scene, library, sources, &shown, &self.bus, dt, now, Some(self.muted));
        }
        let slow = self.bus.slow_at(now);
        effects.step(scene, dt.min(0.05) * slow, gl::Quat::IDENTITY);
    }

    pub fn frame(&self, scene: &mut Scene, size: (f64, f64), portrait: bool) -> Frame {
        let aspect = (size.0 / size.1.max(1.0)) as f32;
        // The street fills the canvas.
        let flat = 1.0 / (FOV.to_radians() / 2.0).tan() / 2.0;
        let sheet = &mut scene[self.sheet];
        sheet.scale = vec3(aspect, 1.0, 1.0);
        let camera = Camera::new(FOV, 0.1, 20.0).look(vec3(0.0, 0.0, flat), vec3(0.0, 0.0, 0.0));
        let mut frame = Frame::of(View::new(self.backdrop, camera));
        if !self.fighters.is_empty() {
            // The duel's layer ends a little above the bottom; the feet stand 86% of the way down it.
            let part = if portrait { 0.93 } else { 0.884 };
            let aspect = aspect / part as f32;
            let far = script::camera_distance(aspect, FOV, if aspect < 0.8 { 2.15 } else { 2.3 });
            let tan = (FOV.to_radians() / 2.0).tan();
            let aim = (2.0 * 0.86 - 1.0) * far * tan;
            let (x, y, roll) = self.bus.shaken();
            let mut camera = Camera::new(FOV - self.bus.fov_kick, 0.1, 60.0)
                .look(vec3(0.35 + x, aim + 0.3 + y, far), vec3(x, aim + y, 0.0));
            camera.roll(roll);
            let mut view = View::new(self.root, camera).clear(gl::Clear::Depth);
            view.part = Some(vec4(0.0, 1.0 - part as f32, 1.0, part as f32));
            frame = frame.and(view);
        }
        frame.tone(Tone::Aces, 1.0)
    }
}

/// The chosen fighter, on the choosing screen.
pub struct Preview {
    root: Id<Node>,
    lights: Option<(Id<Node>, u8)>,
    fighters: Vec<Fighter>,
    clock: f64,
}

impl Preview {
    pub fn new(scene: &mut Scene) -> Self {
        Self { root: scene.add(None, Node::group()), lights: None, fighters: Vec::new(), clock: 0.0 }
    }

    /// True once the fighter stands there.
    pub fn ready(&self) -> bool {
        self.fighters.first().is_some_and(Fighter::ready)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn step(
        &mut self,
        scene: &mut Scene,
        library: &mut Library,
        sources: &Sources,
        class: Class,
        model: &'static str,
        lights: u8,
        dt: f32,
        now: f64,
        still: bool,
    ) {
        library.take(scene);
        if self.lights.is_none_or(|(_, had)| had != lights) {
            if let Some((group, _)) = self.lights {
                scene.remove(group);
            }
            let group = scene.add(self.root, Node::group());
            rig(scene, group, lights, 1.0, false);
            self.lights = Some((group, lights));
        }
        if !still {
            self.clock += f64::from(dt.min(0.1));
        }
        let mut drawn = script::actor(0, class, model);
        drawn.local = true;
        script::preview_at(self.clock).onto(&mut drawn);
        let shown = Shown::of(drawn);
        let fighter = take(scene, &mut self.fighters, self.root, &shown);
        fighter.step(scene, library, sources, &shown, &Bus::default(), dt, now, None);
    }

    pub fn frame(&self) -> Frame {
        let camera = Camera::new(FOV, 0.1, 40.0).look(vec3(0.5, 1.05, 4.3), vec3(0.0, 0.88, 0.0));
        Frame::of(View::new(self.root, camera).clear(gl::Clear::Transparent)).tone(Tone::Aces, 1.0)
    }
}
