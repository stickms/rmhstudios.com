//! One frame of a running match (`client/tf2-client.ts`, `frame`): the hands become commands, and what is known of the
//! match goes to the picture, the sound and the HUD.

use crate::client::{HUD_HZ, Tf2Client, random};
use crate::data::Tables;
use crate::net::{Happened, num};
use source_client::audio::engine::AudioEmit;
use source_play::client::Client;
use source_play::clock::FrameInfo;
use source_play::stage::{Brush, Picture, Stage, ViewModel};
use source_play::view::{FirstPerson, TF_WEAPON_ZOOM_FOV, TF_ZOOM_RATE, ViewController, ViewFrame, ViewTarget};
use source_render::entities::common::{EntityState as Shown, Fields, NetValue as Field};
use source_render::entities::player_renderer::DeathNotice;
use source_render::entities::viewmodel::ViewModelInput;
use source_sim::Vec3;
use source_sim::constants::{
    FL_ONGROUND, IN_ATTACK, IN_ATTACK2, IN_JUMP, TEAM_SPECTATOR, TICK_INTERVAL, VEC_DUCK_VIEW_Z,
};
use source_sim::events::{DeathEvent, SimEvent};
use source_sim::game::conditions::tf_cond;
use source_sim::game::movement::class_eye_height;
use source_sim::game::rules::LIFE_ALIVE;
use source_sim::net::snapshot::{EntityState, NetValue};
use std::collections::HashMap;
use tf2_client::input::Weapons;
use tf2_client::settings::{Settings, zoom_scale};
use tf2_net::load::{CAMERA_HALF, camera_trace};
use tf2_net::snapshots::field as source_field;

/// `EF_NODRAW`.
const EF_NODRAW: u32 = 0x20;

fn field(value: &NetValue) -> Field {
    match value {
        NetValue::Num(n) => Field::Number(*n),
        NetValue::Bool(on) => Field::Number(f64::from(u8::from(*on))),
        NetValue::Str(text) => Field::Text(text.to_string()),
    }
}

fn fields(entity: &EntityState, values: &[NetValue]) -> Fields {
    entity.schema.fields.iter().zip(values).map(|(f, value)| (f.name.to_owned(), field(value))).collect()
}

/// A kill, for the body.
fn died(stage: &mut dyn Stage, death: &DeathEvent) {
    let notice = DeathNotice {
        victim: death.victim,
        attacker: death.attacker,
        victim_class: death.victim_class,
        custom_kill: death.custom_kill,
        damage_type: death.damage_type,
        death_flags: death.death_flags,
        gib: death.gib,
        crit: death.crit > 0,
        burning: death.burning,
    };
    if let Some(entities) = stage.entities() {
        entities.death(&notice, &Tables::default());
    }
}

impl Tf2Client {
    pub(crate) fn play(&mut self, now: f64) {
        let Some((frame, asked)) = self.runtime.frame(now, &Self::pads()) else { return };
        // The page heard of them as events; nothing here goes by them.
        drop(asked);
        let settings = self.runtime.seat.borrow().settings.clone();
        self.net.now += frame.dt;
        {
            let mut input = self.runtime.input();
            input.look_scale = zoom_scale(self.fov.current(self.net.now), settings.fov, settings.zoom_ratio);
            input.look(&mut self.net.view_angles, &settings, true);
            input.mouse = Default::default();
            (input.look_yaw, input.look_pitch) = (0.0, 0.0);
        }
        self.net.server_time = if self.net.clock.is_synced() { self.net.clock.server_time(now) } else { 0.0 };
        self.watch();
        // The wheel is used with the pointer: it is given back while it is up.
        if self.runtime.input().cursor && self.runtime.seat.borrow().locked {
            self.lock_pointer(false);
        }
        let due = if self.paused { 0 } else { self.ticks.advance(frame.dt * self.net.timescale) };
        for at in 0..due {
            self.tick((self.net.server_time / TICK_INTERVAL).floor() + f64::from(at), &settings, now);
        }
        self.place(now);
        let input = self.see(&frame, now);
        self.hear();
        self.paint(&frame, input.as_ref(), &settings);
        self.hud_age += frame.dt;
        if self.hud_age >= 1.0 / HUD_HZ {
            self.hud_age = 0.0;
            let (fps, map) = (self.runtime.meter.fps, self.room.map.as_str());
            self.state = self.net.hud(map, self.connected, fps, self.shown.angles.y, &self.kit);
        }
    }

    /// Whom to watch, while dead or a spectator: attack is the next one, the second attack the one before.
    fn watch(&mut self) {
        let (held, busy) = {
            let input = self.runtime.input();
            (input.buttons(), input.menu_open || input.suspended)
        };
        let pressed = held & !self.last_buttons;
        self.last_buttons = held;
        if self.net.alive() || busy {
            return;
        }
        if pressed & (IN_ATTACK | IN_ATTACK2) != 0 {
            self.view.target = self.pick(self.view.target, pressed & IN_ATTACK == 0);
        }
        if self.is_spectator() && pressed & IN_JUMP != 0 {
            self.view.cycle_mode();
        }
    }

    fn is_spectator(&self) -> bool {
        self.net.me().is_none() || self.net.team() <= TEAM_SPECTATOR
    }

    fn tick(&mut self, tick: f64, settings: &Settings, now: f64) {
        let mut slots: Vec<i32> = self.net.snap.local_weapons().iter().map(|(slot, _)| *slot as i32 + 1).collect();
        slots.sort_unstable();
        let me = self.net.me();
        let weapons =
            Weapons { slots: &slots, active: num(me, "activeSlot") as i32 + 1, last: num(me, "lastSlot") as i32 + 1 };
        let weapons = (!slots.is_empty()).then_some(weapons);
        let made = self.runtime.input().command(&mut self.net.view_angles, settings, weapons);
        if let Some(packet) = self.net.command(tick, made) {
            if let Some(member) = self.rooms.member() {
                let mut out = Vec::new();
                member.send_input(&packet, now, &mut out);
                return self.carry_member(out, now);
            }
            let mut out = Vec::new();
            self.listen.input(&packet, &mut out);
            self.carry(out, now);
        }
    }

    /// Where every entity is in this picture: the others a little behind, this player ahead.
    fn place(&mut self, now: f64) {
        let render_time = self.net.server_time - self.net.clock.interp;
        let local = self.net.local();
        let mut places = HashMap::new();
        self.entities.clear();
        let mut values = Vec::new();
        let mut brushes = Vec::new();
        for entity in self.net.snap.entities() {
            let sampled = self.net.buffer.sample(entity.key, render_time, &mut values).is_some();
            let mut all = fields(entity, if sampled { &values } else { &entity.values });
            let kind = entity.schema.kind;
            let id = entity.key as i32;
            let mine = id == local && kind == "player";
            if mine {
                all = fields(entity, &entity.values);
                let mut set = |name: &str, n: f64| _ = all.insert(name.to_owned(), Field::Number(n));
                if let Some(ahead) = &self.net.prediction {
                    let at = ahead.shown_origin(now);
                    for (name, n) in [("ox", at.x), ("oy", at.y), ("oz", at.z)] {
                        set(name, n);
                    }
                    if let Some(p) = ahead.player.player() {
                        let v = p.mv.velocity;
                        for (name, n) in [("vx", v.x), ("vy", v.y), ("vz", v.z)] {
                            set(name, n);
                        }
                        set("ducked", f64::from(u8::from(p.mv.ducked)));
                    }
                }
                set("eyePitch", self.net.view_angles.x);
                set("eyeYaw", self.net.view_angles.y);
                set("yaw", self.net.view_angles.y);
            }
            let state = Shown { id, kind: kind.to_owned(), fields: all, ..Shown::default() };
            let mut at = state.origin();
            if kind == "brush" {
                brushes.push(state);
                continue;
            }
            if mine {
                at.z += 48.0;
            }
            places.insert(id, at);
            self.entities.push(state);
        }
        self.net.buffer.prune(render_time);
        if let Some(world) = &self.world {
            // Doors and lifts sound from their middle.
            for state in &brushes {
                let (mut at, model) = (state.origin(), state.num("bspModel") as usize);
                if let Some(m) = world.package.bsp.models.get(model) {
                    at += (m.mins + m.maxs) * 0.5;
                }
                places.insert(state.id, at);
            }
        }
        if let Some(sound) = &mut self.sound {
            sound.place(local, &places);
        }
        self.entities.append(&mut brushes);
    }

    fn target(&self, id: i32) -> Option<ViewTarget> {
        let state = self.entities.iter().find(|state| state.id == id && state.kind == "player")?;
        let mut eye = state.origin();
        eye.z += if state.flag("ducked") { VEC_DUCK_VIEW_Z } else { class_eye_height(state.num("cls") as i32) };
        let angles = Vec3::new(state.num("eyePitch"), state.num("eyeYaw"), 0.0);
        Some(ViewTarget { id, eye, angles, alive: state.num("lifeState") as i32 == LIFE_ALIVE })
    }

    /// The next one alive: of one's own side, or anybody for a spectator.
    fn pick(&self, after: i32, back: bool) -> i32 {
        let team = self.net.team();
        let mut ids: Vec<i32> = self
            .entities
            .iter()
            .filter(|s| s.kind == "player" && s.id != self.net.local())
            .filter(|s| s.num("lifeState") as i32 == LIFE_ALIVE)
            .filter(|s| team <= TEAM_SPECTATOR || s.num("team") as i32 == team)
            .map(|s| s.id)
            .collect();
        ids.sort_unstable();
        if back {
            ids.iter().rev().find(|id| **id < after).or(ids.last()).copied().unwrap_or(-1)
        } else {
            ids.iter().find(|id| **id > after).or(ids.first()).copied().unwrap_or(-1)
        }
    }

    /// The camera, and the weapon before it.
    fn see(&mut self, frame: &FrameInfo, now: f64) -> Option<ViewModelInput> {
        let alive = self.net.alive();
        let me = self.net.me();
        let ahead = self.net.prediction.as_ref();
        let player = ahead.and_then(|ahead| ahead.player.player());
        let origin = match ahead {
            Some(ahead) => ahead.shown_origin(now),
            None => Vec3::new(num(me, "ox"), num(me, "oy"), num(me, "oz")),
        };
        let has = |cond: usize| player.is_some_and(|p| p.cond.has(cond));
        let zoomed = alive && has(tf_cond::ZOOMED);
        self.fov.set(if zoomed { TF_WEAPON_ZOOM_FOV } else { 0.0 }, TF_ZOOM_RATE, self.net.now);
        let first = FirstPerson {
            origin,
            view_offset_z: player.map_or_else(|| class_eye_height(num(me, "cls") as i32), |p| p.mv.view_offset_z),
            angles: self.net.view_angles,
            velocity: player.map_or(Vec3::ZERO, |p| p.mv.velocity),
            punch: player.map_or(Vec3::ZERO, |p| p.mv.punch_angle),
            on_static_ground: player.is_some_and(|p| p.mv.flags & FL_ONGROUND != 0),
            dt: frame.dt,
        };
        let map = self.world.as_ref().map(|world| world.collision.clone());
        let trace = |from: Vec3, to: Vec3| match &map {
            Some(map) => camera_trace(map.as_ref(), from, to, CAMERA_HALF),
            None => (to, 1.0),
        };
        let fov = self.fov.current(self.net.now);
        let taunting = has(tf_cond::TAUNTING);
        let mut view = std::mem::replace(&mut self.view, ViewController::new(random));
        self.shown = view.update(&ViewFrame {
            now: self.net.now,
            dt: frame.dt,
            alive,
            spectator: self.is_spectator(),
            first,
            view_angles: self.net.view_angles,
            roam_origin: origin,
            player: &|id| self.target(id),
            pick_target: &|after, back| self.pick(after, back),
            fov,
            third_person: taunting || self.from_outside,
            trace: &trace,
        });
        self.view = view;
        self.net.eye = self.shown.origin;
        let player = self.net.prediction.as_ref()?.player.player()?;
        if !(alive && self.shown.draw_view_model) {
            return None;
        }
        // The arms fade in a second, and come back in two.
        let cloak = match () {
            () if player.cond.has(tf_cond::STEALTHED_BLINK) => 0.4,
            () if player.cond.has(tf_cond::STEALTHED) => 1.0,
            () => 0.0,
        };
        self.invis = if self.invis < cloak {
            (self.invis + frame.dt).min(cloak)
        } else {
            (self.invis - frame.dt / 2.0).max(cloak)
        };
        let weapon = player.active_weapon();
        let me = self.net.me();
        Some(ViewModelInput {
            cls: num(me, "cls") as i32,
            team: self.net.team(),
            defindex: weapon.map_or(-1, |w| w.stats.defindex),
            vm_activity: weapon.map_or(0, |w| w.tf.vm_activity),
            vm_activity_seq: weapon.map_or(0, |w| w.tf.vm_activity_seq),
            eye_origin: self.shown.origin,
            eye_angles: self.shown.angles,
            velocity: first.velocity,
            visible: !zoomed,
            invis: self.invis,
            uber: player.cond.has(tf_cond::INVULNERABLE),
            crit: player.cond.crit_boosted(),
            items: player.items.clone(),
        })
    }

    /// The sound that each player's weapon goes on making: ours from the weapon ahead of the server, the others' as
    /// the newest snapshot has it.
    fn loops(&self) -> Vec<(i32, String)> {
        let local = self.net.local();
        let ours = self.net.prediction.as_ref().and_then(|ahead| ahead.player.player());
        let mut wanted = Vec::new();
        for entity in self.net.snap.entities().filter(|entity| entity.schema.kind == "player") {
            let id = entity.key as i32;
            let name = match ours.filter(|_| id == local) {
                Some(player) => player.weapon_loop().to_owned(),
                None => match source_field(entity, "weaponLoop") {
                    Some(NetValue::Str(name)) if num(Some(entity), "lifeState") as i32 == LIFE_ALIVE => {
                        name.to_string()
                    }
                    _ => String::new(),
                },
            };
            wanted.push((id, name));
        }
        wanted
    }

    /// What was said since the last frame, and the ear.
    fn hear(&mut self) {
        let local = self.net.local();
        for happened in std::mem::take(&mut self.net.happened) {
            let (event, tick) = match happened {
                Happened::Event(event, tick) => (event, Some(tick as i64)),
                Happened::Own(event) => (event, None),
            };
            match event {
                SimEvent::Sound(sound) => {
                    // A loop's stop goes ahead of the snapshot that its start is in.
                    if let Some(tick) = tick {
                        if sound.stop {
                            self.late.stopped(sound.entity, &sound.name, tick);
                        } else if !self.late.admits(sound.entity, &sound.name, tick) {
                            continue;
                        }
                    }
                    if let Some(speakers) = &mut self.sound {
                        speakers.emit(AudioEmit::from(&sound));
                    }
                }
                SimEvent::Effect(effect) => self.effects.push(effect),
                SimEvent::Death(death) => {
                    if let Some(world) = &mut self.world {
                        died(world.stage.as_mut(), &death);
                    }
                    if death.victim != local {
                        continue;
                    }
                    let killer = if death.attacker > 0 && death.attacker != local { death.attacker } else { -1 };
                    let corpse = self.entities.iter().find(|s| s.id == local).map_or(self.net.eye, Shown::origin);
                    self.view.died(self.net.now, killer, corpse, self.net.view_angles);
                }
                _ => {}
            }
        }
        let loops = self.loops();
        if let Some(sound) = &mut self.sound {
            sound.loops(&loops, self.net.now);
            sound.update(self.shown.origin, self.shown.angles);
        }
    }

    fn paint(&mut self, frame: &FrameInfo, in_hand: Option<&ViewModelInput>, settings: &Settings) {
        self.camera.set(self.shown.origin, self.shown.angles, self.shown.fov);
        let Some(world) = &mut self.world else { return };
        for file in world.stage.wants() {
            self.files.fetch(&file);
        }
        let mut moved = Vec::new();
        self.entities.retain(|state| {
            if state.kind != "brush" {
                return true;
            }
            let model = state.num("bspModel") as usize;
            if model > 0 {
                let hidden = state.num("effects") as u32 & EF_NODRAW != 0;
                let mut now = Brush { model, origin: state.origin(), angles: state.angles(), visible: Some(!hidden) };
                let had = world.brushes.insert(model, now);
                if had != Some(now) {
                    // One that was never hidden is left as the map has it.
                    now.visible = now.visible.filter(|visible| had.is_some_and(|had| had.visible != Some(*visible)));
                    moved.push(now);
                }
            }
            false
        });
        world.stage.update(&Picture {
            time: self.net.server_time - self.net.clock.interp,
            dt: frame.dt,
            local_player: self.net.snap.local_entity as i32,
            local_team: num(self.net.snap.local_player(), "team") as i32,
            first_person: !self.shown.draw_local_body,
            camera: self.camera,
            viewmodel_fov: settings.viewmodel_fov,
            entities: &self.entities,
            brushes: &moved,
            viewmodel: in_hand.map_or(ViewModel::None, ViewModel::Player),
            effects: &self.effects,
            world: Some(world.collision.as_ref()),
        });
        self.effects.clear();
    }
}
