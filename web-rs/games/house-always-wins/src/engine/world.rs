//! `scenes/WorldScene.ts` without its drawing: the room that is on, what is in it, and the player.

use serde::{Deserialize, Serialize};

use super::collision::tile;
use super::data::*;
use super::dialogue::{self, Choice, Dialogue, Line};
use super::ng::{self, Meta, Placed, Rule, Slot};
use super::player::{Around, Player};
use super::save::Run;
use super::tables::{Door, Entity, Room};
use super::{Events, Input, Rect, clamp, hypot, lerp};

const CHIP_VALUE: f64 = 8.0;
/// The bell.
const SLOT_TARGET: f64 = 2.0;
pub const SLOT_SYMBOLS: usize = 4;

/// An entity as the room has it now.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Ent {
    pub id: String,
    pub col: f64,
    pub row: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub phase: Option<f64>,
    pub taken: bool,
    pub on: bool,
    pub pressed: bool,
    pub lit: bool,
    pub sym: f64,
    pub x: f64,
    pub y: f64,
    pub px: f64,
    pub py: f64,
    pub t: f64,
    pub dir: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Npc {
    pub id: String,
    pub facing: f64,
    /// Seconds since the room was entered: only for its drawing.
    #[serde(skip)]
    pub t: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Spawn {
    pub x: f64,
    pub y: f64,
    pub facing: f64,
}

kit::names!(Crumbling { Shake = "shake", Gone = "gone" });

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Crumble {
    pub phase: Crumbling,
    pub t: f64,
}

/// The camera only draws. It creeps towards where it is going for ever, and is said to three places.
fn thousandths<S: serde::Serializer>(value: &f64, to: S) -> Result<S::Ok, S::Error> {
    to.serialize_f64((value * 1000.0 + 0.5).floor() / 1000.0)
}

/// What happens when the room's own fade is dark.
#[derive(Clone, Debug, PartialEq)]
pub enum Dark {
    Respawn,
    Room(&'static str, &'static str),
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct World {
    pub room_id: String,
    pub grid: Vec<String>,
    pub player: Player,
    #[serde(serialize_with = "thousandths")]
    pub cam_x: f64,
    #[serde(serialize_with = "thousandths")]
    pub cam_y: f64,
    #[serde(rename = "worldW")]
    pub width: f64,
    #[serde(rename = "worldH")]
    pub height: f64,
    pub ents: Vec<Ent>,
    pub npcs: Vec<Npc>,
    pub entry_spawn: Spawn,
    /// Crumbling tiles by `col,row`, in the order they were stepped on.
    pub crumble: Vec<(String, Crumble)>,
    /// How far the plates' order has got.
    pub seq: Vec<f64>,
    pub active_dialogue: Option<Dialogue>,
    pub dialogue_line: f64,
    pub dialogue_npc: Option<String>,
    pub prompt: Option<String>,
    /// The press that closed a dialogue does not open one again.
    pub interact_lock: f64,
    pub fade: f64,
    pub fade_dir: f64,
    #[serde(skip)]
    pub dark: Option<Dark>,
    pub ended: bool,
    pub time: f64,
}

/// What the world's step reaches beyond itself.
pub struct Out<'a> {
    pub save: &'a mut Run,
    pub meta: &'a Meta,
    pub events: &'a mut Events,
    pub input: &'a mut Input,
}

pub fn npc_name(id: &str) -> &'static str {
    match id {
        "dealer" => "the Dealer",
        "janitor" => "Marlow",
        "witch" => "Vesper",
        "guard" => "Chief Doss",
        _ => "The House",
    }
}

fn set_cell(grid: &mut [String], col: i32, row: i32, to: u8) {
    let line = usize::try_from(row).ok().and_then(|row| grid.get_mut(row));
    if let (Some(line), Ok(col)) = (line, usize::try_from(col))
        && col < line.len()
    {
        line.replace_range(col..=col, std::str::from_utf8(&[to]).unwrap_or("."));
    }
}

/// Off the map is wall.
fn cell(grid: &[String], col: i32, row: i32) -> u8 {
    let line = usize::try_from(row).ok().and_then(|row| grid.get(row));
    let cell = line.and_then(|line| usize::try_from(col).ok().and_then(|col| line.as_bytes().get(col)));
    cell.copied().unwrap_or(b'#')
}

pub fn break_chip_wall(grid: &mut [String], room: &str, save: &mut Run, col: i32, row: i32) -> bool {
    if cell(grid, col, row) != b'%' {
        return false;
    }
    set_cell(grid, col, row, b'.');
    save.set_flag(&format!("chipwall:{room}:{col}:{row}"), true);
    true
}

fn point_in_triangle(px: f64, py: f64, t: [f64; 6]) -> bool {
    let [ax, ay, bx, by, cx, cy] = t;
    let sign = |ax: f64, ay: f64, bx: f64, by: f64| (px - bx) * (ay - by) - (ax - bx) * (py - by);
    let (d1, d2, d3) = (sign(ax, ay, bx, by), sign(bx, by, cx, cy), sign(cx, cy, ax, ay));
    let neg = d1 < 0.0 || d2 < 0.0 || d3 < 0.0;
    let pos = d1 > 0.0 || d2 > 0.0 || d3 > 0.0;
    !(neg && pos)
}

/// The apex and the two feet of a camera's cone.
pub fn camera_cone(col: f64, row: f64) -> [f64; 6] {
    let (x, y) = (col * TILE + TILE / 2.0, row * TILE + TILE);
    [x, y, x - 46.0, y + 80.0, x + 46.0, y + 80.0]
}

impl World {
    pub fn room(&self) -> &'static Room {
        room(&self.room_id).unwrap_or(&ROOMS.0[0])
    }

    pub fn spec(&self, ent: &Ent) -> Option<&'static Entity> {
        self.room().entities.0.iter().find(|e| *e.id == *ent.id)
    }

    fn kind(&self, ent: &Ent) -> &'static str {
        self.spec(ent).map_or("", |spec| spec.kind.0)
    }

    /// The box an entity is in.
    pub fn rect_of(&self, ent: &Ent) -> Rect {
        let spec = self.spec(ent);
        let wide = if self.kind(ent) == "mover" { spec.and_then(|s| s.length).unwrap_or(3.0) } else { 1.0 };
        Rect { x: ent.x, y: ent.y, w: wide * TILE, h: TILE }
    }

    pub fn enter(&mut self, out: &mut Out) {
        let (room, door) = (out.save.checkpoint_room.clone(), out.save.checkpoint_id.clone());
        self.goto(&room, &door, true, out);
    }

    pub fn goto(&mut self, id: &str, door: &str, instant: bool, out: &mut Out) {
        // A room nobody has is the lobby.
        let room = room(id).unwrap_or(&ROOMS.0[0]);
        room.id.0.clone_into(&mut self.room_id);
        self.width = room.grid.first().map_or(0, |line| line.len()) as f64 * TILE;
        self.height = room.grid.len() as f64 * TILE;
        self.build_grid(out.save);
        self.build_entities(out);
        self.npcs = room
            .npcs
            .0
            .iter()
            .map(|n| Npc {
                id: n.id.0.to_owned(),
                facing: if n.facing.is_some_and(|f| &*f == "right") { 1.0 } else { -1.0 },
                t: 0.0,
            })
            .collect();
        self.crumble.clear();
        self.seq.clear();
        self.active_dialogue = None;
        self.dialogue_npc = None;
        let spawn = self.find_spawn(door);
        self.entry_spawn = spawn;
        self.player.reset(spawn.x, spawn.y, spawn.facing);
        self.snap_camera();
        out.save.mark_visited(&room.id, out.events);
        out.events.say("area", &room.name);
        out.events.say("music", &room.music);
        if instant {
            self.fade = 0.0;
            self.fade_dir = 0.0;
        }
    }

    fn build_grid(&mut self, save: &Run) {
        let id = &self.room_id;
        let room = self.room();
        self.grid = room
            .grid
            .0
            .iter()
            .enumerate()
            .map(|(row, line)| {
                line.char_indices()
                    .map(|(col, c)| {
                        if c == '%' && save.flag(&format!("chipwall:{id}:{col}:{row}")) { '.' } else { c }
                    })
                    .collect()
            })
            .collect();
    }

    fn build_entities(&mut self, out: &Out) {
        let room = self.room();
        let placed: Vec<Placed> = if out.meta.slot == Slot::NgPlus {
            ng::remix(room.id, room.entities.0, out.meta.seed)
        } else {
            room.entities.0.iter().map(Placed::from).collect()
        };
        let save = &*out.save;
        self.ents = placed
            .into_iter()
            .map(|p| {
                let spec = p.of;
                let (x, y) = (p.col * TILE, p.row * TILE);
                let taken = match &*spec.kind {
                    "chip" => save.flag(&format!("chip:{}:{}", self.room_id, &*spec.id)),
                    "key" => save.flag(&format!("key:{}", &*spec.id)),
                    "ability" => spec.ability.is_some_and(|a| save.abilities.has(&a)),
                    _ => false,
                };
                let on = &*spec.kind == "lever" && save.flag(&format!("lever:{}:{}", self.room_id, &*spec.id));
                Ent {
                    id: spec.id.0.to_owned(),
                    col: p.col,
                    row: p.row,
                    phase: p.phase,
                    taken,
                    on,
                    pressed: false,
                    lit: false,
                    sym: 0.0,
                    x,
                    y,
                    px: x,
                    py: y,
                    t: 0.0,
                    dir: 1.0,
                }
            })
            .collect();
    }

    fn find_spawn(&self, id: &str) -> Spawn {
        let room = self.room();
        let door = room.doors.0.iter().find(|d| &*d.id == id);
        let save = room.entities.0.iter().find(|e| &*e.kind == "save" && &*e.id == id);
        let mut col = 2.0;
        let mut row = room.grid.len() as f64 - 3.0;
        let mut facing = 1.0;
        if let Some(door) = door {
            (col, row) = (door.col, door.row);
            let way = door.facing.map(|f| f.0);
            facing = if way == Some("left") { -1.0 } else { 1.0 };
            // In from the wall.
            if way == Some("left") {
                col += 1.0;
            } else if way == Some("right") {
                col -= 1.0;
            }
        } else if let Some(save) = save {
            (col, row) = (save.col, save.row);
        }
        Spawn { x: col * TILE + (TILE - 10.0) / 2.0, y: row * TILE + (TILE * 2.0 - 14.0), facing }
    }

    pub fn update(&mut self, dt: f64, out: &mut Out) {
        self.time += dt;
        if self.interact_lock > 0.0 {
            self.interact_lock -= dt;
        }
        for npc in &mut self.npcs {
            npc.t += dt;
        }
        if self.fade_dir != 0.0 {
            self.fade += self.fade_dir * dt * 3.2;
            if self.fade_dir == 1.0 && self.fade >= 1.0 {
                self.fade = 1.0;
                if let Some(dark) = self.dark.take() {
                    self.in_the_dark(dark, out);
                }
                self.fade_dir = -1.0;
            } else if self.fade_dir == -1.0 && self.fade <= 0.0 {
                self.fade = 0.0;
                self.fade_dir = 0.0;
            }
            self.update_camera();
            return;
        }
        if self.active_dialogue.is_some() {
            self.update_dialogue(out);
            self.update_camera();
            return;
        }
        if self.ended {
            self.update_camera();
            return;
        }
        self.update_movers(dt);
        self.update_lasers(out.meta);
        let mut around = Around { grid: &mut self.grid, room: &self.room_id, save: out.save, events: out.events };
        self.player.update(dt, out.input, &mut around);
        self.ride_movers();
        self.update_crumble(dt, out.events);
        self.pick_up(out);
        if self.hazards(out) {
            self.update_camera();
            return;
        }
        self.plates(out);
        self.interact(out);
        self.update_camera();
    }

    fn in_the_dark(&mut self, dark: Dark, out: &mut Out) {
        match dark {
            Dark::Respawn => {
                let spawn = self.entry_spawn;
                self.player.reset(spawn.x, spawn.y, spawn.facing);
                self.player.frozen = false;
                self.player.invuln = 1.0;
                self.snap_camera();
            }
            Dark::Room(to, door) => {
                self.goto(to, door, false, out);
                self.player.frozen = false;
            }
        }
    }

    fn update_dialogue(&mut self, out: &mut Out) {
        let Some(dialogue) = &self.active_dialogue else { return };
        let count = dialogue.lines.len();
        let Some(line) = dialogue.lines.get(self.dialogue_line as usize) else {
            self.active_dialogue = None;
            return;
        };
        if line.choices.as_ref().is_some_and(|choices| !choices.is_empty()) {
            return;
        }
        if out.input.interact() || out.input.jump() {
            self.dialogue_line += 1.0;
            if self.dialogue_line as usize >= count {
                self.end_dialogue(out);
            }
        }
    }

    fn end_dialogue(&mut self, out: &mut Out) {
        if self.dialogue_npc.as_deref() == Some("dealer") {
            out.save.set_flag("talkedDealer", true);
        }
        self.active_dialogue = None;
        self.dialogue_npc = None;
        self.interact_lock = 0.3;
    }

    fn update_movers(&mut self, dt: f64) {
        let room = self.room();
        for ent in &mut self.ents {
            let Some(spec) = room.entities.0.iter().find(|e| *e.id == *ent.id) else { continue };
            if &*spec.kind != "mover" {
                continue;
            }
            (ent.px, ent.py) = (ent.x, ent.y);
            let speed = spec.speed.unwrap_or(24.0);
            let (ax, ay) = (ent.col * TILE, ent.row * TILE);
            let bx = (ent.col + spec.dx.unwrap_or(0.0)) * TILE;
            let by = (ent.row + spec.dy.unwrap_or(0.0)) * TILE;
            ent.t += ent.dir * speed * dt;
            let mut far = hypot(bx - ax, by - ay);
            if far == 0.0 {
                far = 1.0;
            }
            if ent.t > far {
                ent.t = far;
                ent.dir = -1.0;
            } else if ent.t < 0.0 {
                ent.t = 0.0;
                ent.dir = 1.0;
            }
            let at = ent.t / far;
            ent.x = lerp(ax, bx, at);
            ent.y = lerp(ay, by, at);
        }
    }

    fn ride_movers(&mut self) {
        for i in 0..self.ents.len() {
            let ent = &self.ents[i];
            if self.kind(ent) != "mover" {
                continue;
            }
            let rect = self.rect_of(ent);
            let carry = (ent.x - ent.px, ent.y - ent.py);
            let p = &mut self.player;
            let over = p.x + PLAYER_W > rect.x && p.x < rect.x + rect.w;
            let feet = p.y + PLAYER_H;
            if over && p.vy >= 0.0 && feet >= rect.y - 2.0 && feet <= rect.y + 8.0 {
                p.y = rect.y - PLAYER_H;
                p.vy = 0.0;
                p.grounded = true;
                p.x += carry.0;
                p.y += carry.1;
            }
        }
    }

    fn update_lasers(&mut self, meta: &Meta) {
        let room = self.room();
        let clock = self.time * if meta.active_rule() == Some(Rule::FastLasers) { 1.4 } else { 1.0 };
        for ent in &mut self.ents {
            let Some(spec) = room.entities.0.iter().find(|e| *e.id == *ent.id) else { continue };
            if &*spec.kind != "laser" {
                continue;
            }
            let on = spec.on_time.unwrap_or(1.0);
            let period = on + spec.off_time.unwrap_or(1.0);
            ent.on = (clock + ent.phase.unwrap_or(0.0) * period) % period < on;
        }
    }

    fn laser_beam(&self, ent: &Ent) -> Rect {
        let spec = self.spec(ent);
        let length = spec.and_then(|s| s.length).unwrap_or(3.0) * TILE;
        let (x, y) = (ent.col * TILE + TILE / 2.0, ent.row * TILE + TILE / 2.0);
        if spec.and_then(|s| s.vertical) == Some(true) {
            Rect { x: x - 2.0, y, w: 4.0, h: length }
        } else {
            Rect { x, y: y - 2.0, w: length, h: 4.0 }
        }
    }

    fn update_crumble(&mut self, dt: f64, events: &mut Events) {
        let p = &self.player;
        if p.grounded {
            let (col, row) = (tile(p.x + PLAYER_W / 2.0), tile(p.y + PLAYER_H + 1.0));
            if cell(&self.grid, col, row) == b'x' {
                let key = format!("{col},{row}");
                if !self.crumble.iter().any(|(k, _)| *k == key) {
                    self.crumble.push((key, Crumble { phase: Crumbling::Shake, t: 0.45 }));
                }
            }
        }
        let grid = &mut self.grid;
        self.crumble.retain_mut(|(key, state)| {
            state.t -= dt;
            let mut at = key.split(',').map(|n| n.parse::<i32>().unwrap_or(-1));
            let (col, row) = (at.next().unwrap_or(-1), at.next().unwrap_or(-1));
            if state.phase == Crumbling::Shake && state.t <= 0.0 {
                set_cell(grid, col, row, b'.');
                *state = Crumble { phase: Crumbling::Gone, t: 2.0 };
                let (x, y) = (f64::from(col) * TILE + 8.0, f64::from(row) * TILE + 8.0);
                events.burst("#6b4e2e", [x, y, 8.0, 80.0, 280.0, 0.5, 2.0]);
            } else if state.phase == Crumbling::Gone && state.t <= 0.0 {
                set_cell(grid, col, row, b'x');
                return false;
            }
            true
        });
    }

    fn pick_up(&mut self, out: &mut Out) {
        let player = self.player.rect();
        for i in 0..self.ents.len() {
            if self.ents[i].taken {
                continue;
            }
            let Some(spec) = self.spec(&self.ents[i]) else { continue };
            let rect = self.rect_of(&self.ents[i]);
            let (x, y) = (rect.x + 8.0, rect.y + 8.0);
            match &*spec.kind {
                "chip" if player.hits(rect.pad(3.0)) => {
                    self.ents[i].taken = true;
                    out.save.set_flag(&format!("chip:{}:{}", self.room_id, &*spec.id), true);
                    let high = out.meta.active_rule() == Some(Rule::HighStakes);
                    let value = if high { CHIP_VALUE * 1.5 } else { CHIP_VALUE };
                    out.save.chips += value;
                    out.events.burst(color::CHIP, [x, y, 8.0, 80.0, 120.0, 0.5, 2.0]);
                    out.events.toast(&format!("+{} chips", kit::js::short(value)), color::CHIP);
                    out.events.sfx("chip");
                }
                "key" if !caged(spec, out.save) && player.hits(rect.pad(4.0)) => {
                    self.ents[i].taken = true;
                    out.save.set_flag(&format!("key:{}", &*spec.id), true);
                    out.save.keys += 1.0;
                    out.events.burst(color::GOLD_BRIGHT, [x, y, 20.0, 130.0, 80.0, 0.7, 2.0]);
                    out.events.toast("Vault Key recovered!", color::GOLD_BRIGHT);
                    out.events.sfx("key");
                }
                "ability" if spec.ability.is_some() && player.hits(rect.pad(5.0)) => {
                    let ability = spec.ability.map_or("", |a| a.0);
                    self.ents[i].taken = true;
                    out.save.grant(ability);
                    out.save.set_flag(&format!("ability:{ability}"), true);
                    for n in 0..3 {
                        let speed = 90.0 + f64::from(n) * 40.0;
                        out.events.burst(color::GOLD_BRIGHT, [x, y, 16.0, speed, 0.0, 0.8, 2.0]);
                    }
                    let label = match ability {
                        "doubleJump" => "Lucky Coin — Double Jump!",
                        "dash" => "All-In Dash unlocked!",
                        _ => "Card Grip — Wall Climb!",
                    };
                    out.events.toast(label, color::NEON_GOLD);
                    out.events.sfx("ability");
                    self.player.invuln = 0.4;
                }
                _ => {}
            }
        }
    }

    /// True if the player died in this step.
    fn hazards(&mut self, out: &mut Out) -> bool {
        let player = self.player.rect();
        for row in tile(player.y)..=tile(player.y + player.h - 1.0) {
            for col in tile(player.x)..=tile(player.x + player.w - 1.0) {
                let top = match cell(&self.grid, col, row) {
                    b'^' => 8.0,
                    b'v' => 0.0,
                    _ => continue,
                };
                let spikes = Rect {
                    x: f64::from(col) * TILE + 2.0,
                    y: f64::from(row) * TILE + top,
                    w: TILE - 4.0,
                    h: 8.0,
                };
                if player.hits(spikes) {
                    return self.die(8.0, "The spikes find you.", out);
                }
            }
        }
        if self.player.invuln <= 0.0 {
            for ent in &self.ents {
                if self.kind(ent) == "laser" && ent.on && player.hits(self.laser_beam(ent)) {
                    return self.die(12.0, "Tripped a laser. The House noticed.", out);
                }
            }
            for ent in &self.ents {
                if self.kind(ent) == "camera" {
                    let (x, y) = (player.x + player.w / 2.0, player.y + player.h / 2.0);
                    if point_in_triangle(x, y, camera_cone(ent.col, ent.row)) {
                        return self.die(15.0, "The camera caught you. Debt collected.", out);
                    }
                }
            }
        }
        if self.player.y > self.height + KILL_PLANE_OFFSET {
            return self.die(0.0, "", out);
        }
        false
    }

    fn die(&mut self, debt: f64, message: &str, out: &mut Out) -> bool {
        if self.fade_dir != 0.0 {
            return true;
        }
        out.save.deaths += 1.0;
        if debt > 0.0 {
            out.save.add_debt(debt);
            out.events.toast(message, color::NEON_RED);
        }
        out.events.burst(color::NEON_RED, [self.player.x + 5.0, self.player.y + 7.0, 24.0, 140.0, 120.0, 0.7, 2.0]);
        out.events.sfx("bust");
        self.player.frozen = true;
        self.start_fade(Dark::Respawn);
        true
    }

    fn start_fade(&mut self, dark: Dark) {
        self.fade = 0.0;
        self.fade_dir = 1.0;
        self.dark = Some(dark);
    }

    fn plates(&mut self, out: &mut Out) {
        let player = self.player.rect();
        for i in 0..self.ents.len() {
            let Some(spec) = self.spec(&self.ents[i]) else { continue };
            if &*spec.kind != "plate" {
                continue;
            }
            let rect = self.rect_of(&self.ents[i]);
            let top = Rect { x: rect.x + 2.0, y: rect.y + 10.0, w: TILE - 4.0, h: 8.0 };
            let was = self.ents[i].pressed;
            self.ents[i].pressed = player.hits(top) && self.player.vy >= 0.0;
            if self.ents[i].pressed && !was {
                self.press_plate(spec, rect, out);
            }
            self.ents[i].lit = self.seq.contains(&spec.target.unwrap_or(-1.0));
        }
    }

    fn press_plate(&mut self, spec: &'static Entity, rect: Rect, out: &mut Out) {
        let Some(group) = spec.group else { return };
        if out.save.flag(&format!("puzzle:{}", &*group)) {
            return;
        }
        let target = spec.target.unwrap_or(0.0);
        if target == self.seq.len() as f64 {
            self.seq.push(target);
            out.events.burst(color::NEON_GOLD, [rect.x + 8.0, rect.y + 12.0, 6.0, 80.0, 60.0, 0.5, 2.0]);
            if self.seq.len() == 3 {
                self.solve(&group, out);
            }
        } else {
            if !self.seq.is_empty() {
                out.events.toast("Wrong order. The plates reset.", color::NEON_RED);
            }
            self.seq = if target == 0.0 { vec![0.0] } else { Vec::new() };
        }
    }

    fn solve(&mut self, group: &str, out: &mut Out) {
        out.save.set_flag(&format!("puzzle:{group}"), true);
        out.events.toast("A cage unlocks. The key is free.", color::GOLD_BRIGHT);
        let key = self.ents.iter().find(|e| {
            self.spec(e).is_some_and(|s| &*s.kind == "key" && s.group.is_some_and(|g| &*g == group))
        });
        if let Some(key) = key {
            let rect = self.rect_of(key);
            out.events.burst(color::GOLD_BRIGHT, [rect.x + 8.0, rect.y + 8.0, 18.0, 120.0, 200.0, 0.5, 2.0]);
        }
        out.events.sfx("win");
    }

    fn pull_lever(&mut self, at: usize, out: &mut Out) {
        let on = !self.ents[at].on;
        self.ents[at].on = on;
        out.save.set_flag(&format!("lever:{}:{}", self.room_id, self.ents[at].id), on);
        let rect = self.rect_of(&self.ents[at]);
        let tint = if on { color::NEON_GREEN } else { color::NEON_RED };
        out.events.burst(tint, [rect.x + 8.0, rect.y + 4.0, 6.0, 80.0, 40.0, 0.5, 2.0]);
        out.events.sfx("lever");
        let group = self.spec(&self.ents[at]).and_then(|s| s.group).map_or("", |g| g.0);
        if group.starts_with("reel") {
            let reel = (0..self.ents.len())
                .find(|&i| self.kind(&self.ents[i]) == "slotReel" && self.ents[i].id == group);
            if let Some(reel) = reel {
                self.ents[reel].sym = (self.ents[reel].sym + 1.0) % SLOT_SYMBOLS as f64;
                self.check_slots(out);
            }
        }
    }

    fn check_slots(&mut self, out: &mut Out) {
        let reels: Vec<&Ent> = self.ents.iter().filter(|e| self.kind(e) == "slotReel").collect();
        if reels.len() == 3 && reels.iter().all(|r| r.sym == SLOT_TARGET) && !out.save.flag("puzzle:slotPuzzle") {
            out.save.set_flag("puzzle:slotPuzzle", true);
            out.events.toast("Three bells! The cage drops.", color::GOLD_BRIGHT);
            if let Some(key) = self.ents.iter().find(|e| e.id == "key2") {
                let rect = self.rect_of(key);
                out.events.burst(color::GOLD_BRIGHT, [rect.x + 8.0, rect.y + 8.0, 20.0, 120.0, 200.0, 0.5, 2.0]);
            }
            out.events.sfx("win");
        }
    }

    fn interact(&mut self, out: &mut Out) {
        let player = self.player.rect();
        let reach = player.pad(10.0);
        // Furniture is a tile or two up: it is reached from the floor.
        let up = Rect { x: reach.x, y: player.y - 28.0, w: reach.w, h: reach.h + (reach.y - (player.y - 28.0)) };
        self.prompt = None;
        let mut acted = self.interact_lock > 0.0;
        let room = self.room();

        for (i, spec) in room.npcs.0.iter().enumerate() {
            let near = Rect {
                x: spec.col * TILE - 6.0,
                y: spec.row * TILE - 8.0,
                w: TILE + 12.0,
                h: TILE * 2.0 + 8.0,
            };
            if !reach.hits(near) {
                continue;
            }
            let middle = spec.col * TILE + TILE / 2.0;
            if let Some(npc) = self.npcs.get_mut(i) {
                npc.facing = if self.player.x + PLAYER_W / 2.0 < middle { -1.0 } else { 1.0 };
            }
            self.prompt = Some(["Press E — talk to ", npc_name(&spec.id)].concat());
            if out.input.interact() && !acted {
                acted = true;
                let said = dialogue::npc(&spec.id, out.save);
                self.open(said, Some(&spec.id), out);
            }
        }

        if !acted {
            for door in room.doors.0 {
                if *door.to == *self.room_id {
                    continue;
                }
                let near = Rect { x: door.col * TILE - 4.0, y: door.row * TILE, w: TILE + 8.0, h: TILE * 2.0 };
                if !reach.hits(near) {
                    continue;
                }
                let lock = self.door_lock(door, out.save, out.meta);
                self.prompt = Some(lock.label);
                if !lock.locked && out.input.interact() && !acted {
                    acted = true;
                    let flag = format!("door:{}", &*door.id);
                    if lock.toll && !out.save.flag(&flag) {
                        out.save.spend_chips(toll_of(door.cost_chips.unwrap_or(0.0), out.meta));
                        out.save.set_flag(&flag, true);
                    }
                    out.events.sfx("door");
                    self.player.frozen = true;
                    self.start_fade(Dark::Room(door.to.0, door.to_door.0));
                }
            }
        }

        if acted {
            return;
        }
        for i in 0..self.ents.len() {
            if self.ents[i].taken {
                continue;
            }
            let Some(spec) = self.spec(&self.ents[i]) else { continue };
            let rect = self.rect_of(&self.ents[i]);
            let press = out.input.interact() && !acted;
            match &*spec.kind {
                "lever" if up.hits(rect.pad(4.0)) => {
                    self.prompt = Some("Press E — pull lever".to_owned());
                    if press {
                        acted = true;
                        self.pull_lever(i, out);
                    }
                }
                "save" if up.hits(rect.pad(6.0)) => {
                    self.prompt = Some("Press E — save your progress".to_owned());
                    if press {
                        acted = true;
                        out.save.set_checkpoint(&self.room_id, &spec.id, out.events);
                        self.entry_spawn = self.find_spawn(&spec.id);
                        out.events.burst(color::SAVE, [rect.x + 8.0, rect.y + 8.0, 14.0, 80.0, 200.0, 0.5, 2.0]);
                        out.events.sfx("save");
                        out.events.toast("Progress saved.", color::SAVE);
                    }
                }
                "sign" if up.hits(rect.pad(4.0)) => {
                    self.prompt = Some("Press E — read".to_owned());
                    if press {
                        acted = true;
                        self.open_sign(spec.text.map_or("", |t| t.0), out);
                    }
                }
                "pokerTable" if up.hits(rect.pad(14.0)) => {
                    self.prompt = Some("Press E — sit down for five-card draw".to_owned());
                    if press {
                        acted = true;
                        out.events.mark("poker");
                    }
                }
                _ => {}
            }
        }
    }

    pub fn door_lock(&self, door: &Door, save: &Run, meta: &Meta) -> Lock {
        let locked = |label: String| Lock { locked: true, label, toll: false };
        let to = room(&door.to).map_or("?", |room| room.name.0);
        if let Some(ability) = door.locked_by_ability
            && !save.abilities.has(&ability)
        {
            let need = match &*ability {
                "doubleJump" => "the Lucky Coin",
                "dash" => "the Dash",
                _ => "the Card Grip",
            };
            return locked(["Sealed — needs ", need].concat());
        }
        if let Some(keys) = door.locked_by_key
            && keys != 0.0
            && save.keys < keys
        {
            let n = kit::js::short;
            return locked(format!("Vault Door — needs {} keys ({}/{})", n(keys), n(save.keys), n(keys)));
        }
        if let Some(cost) = door.cost_chips
            && cost != 0.0
            && !save.flag(&format!("door:{}", &*door.id))
        {
            let cost = toll_of(cost, meta);
            let can = save.chips >= cost;
            let cost = kit::js::short(cost);
            let label = if can {
                format!("Press E — pay {cost} chips → {to}")
            } else {
                format!("Toll: {cost} chips")
            };
            return Lock { locked: !can, label, toll: true };
        }
        Lock { locked: false, label: ["Press E — enter ", to].concat(), toll: false }
    }

    fn open(&mut self, dialogue: Dialogue, npc: Option<&str>, out: &mut Out) {
        self.active_dialogue = Some(dialogue);
        self.dialogue_line = 0.0;
        self.dialogue_npc = npc.map(str::to_owned);
        self.interact_lock = 0.3;
        out.events.sfx("ui");
        out.input.held.clear();
        out.events.mark("clear");
    }

    fn open_sign(&mut self, key: &str, out: &mut Out) {
        let text = WORDS.signs.get(key).map_or("The plaque is too faded to read.", |text| text.0);
        let choices = vec![Choice { text: "(Step away.)".to_owned(), action: "close".to_owned() }];
        let line = Line { speaker: "Plaque".to_owned(), text: text.to_owned(), choices: Some(choices) };
        self.open(Dialogue { id: "sign".to_owned(), lines: vec![line] }, None, out);
    }

    /// `handleDialogueChoice`. False, and nothing happens, for what is not offered now: a second press finds the
    /// dialogue gone.
    pub fn choose(&mut self, action: &str, out: &mut Out) -> bool {
        let offered = self.line().and_then(|line| line.choices.as_ref());
        if !offered.is_some_and(|choices| choices.iter().any(|c| c.action == action)) {
            return false;
        }
        let (verb, arg) = action.split_once(':').unwrap_or((action, ""));
        self.interact_lock = 0.3;
        if action == "close" {
            self.end_dialogue(out);
        } else if verb == "dealer" {
            out.save.set_flag("talkedDealer", true);
            match arg {
                "pay" => {
                    let paid = out.save.pay_debt(out.save.chips);
                    let message = if paid > 0.0 {
                        format!("Paid {} off your tab.", kit::js::short(paid))
                    } else {
                        "Nothing to pay with.".to_owned()
                    };
                    out.events.toast(&message, color::CHIP);
                    self.active_dialogue = None;
                    self.dialogue_npc = None;
                }
                "hint" => {
                    self.active_dialogue = Some(dialogue::hint(out.save));
                    self.dialogue_line = 0.0;
                }
                "debt" => {
                    self.active_dialogue = Some(dialogue::beat("debtAnswer", &[]));
                    self.dialogue_line = 0.0;
                }
                _ => self.end_dialogue(out),
            }
        } else if verb == "house" {
            self.ending(arg, out);
        } else {
            self.end_dialogue(out);
        }
        true
    }

    fn ending(&mut self, kind: &str, out: &mut Out) {
        self.active_dialogue = None;
        self.dialogue_npc = None;
        out.save.set_flag("ending", true);
        let mut id = "refuse";
        if kind == "pay" {
            out.save.pay_debt(out.save.chips);
            id = "settled";
        } else if kind == "short" {
            out.events.toast("You don't have the chips. The House smiles.", color::NEON_RED);
            self.active_dialogue = Some(dialogue::beat("houseShort", &[]));
            self.dialogue_line = 0.0;
            out.save.set_flag("ending", false);
            return;
        } else if kind == "gamble" {
            let win = (out.save.chips + out.save.keys * 7.0) % 2.0 == 0.0;
            id = if win { "gamble_win" } else { "gamble_lose" };
        }
        self.ended = true;
        self.player.frozen = true;
        out.events.burst(color::NEON_PURPLE, [self.player.x + 5.0, self.player.y, 30.0, 120.0, -20.0, 1.2, 2.0]);
        out.events.say("ending", id);
    }

    fn camera_at(&self) -> (f64, f64) {
        let tx = self.player.x + PLAYER_W / 2.0 - CANVAS_W / 2.0;
        let ty = self.player.y + PLAYER_H / 2.0 - CANVAS_H / 2.0;
        (clamp(tx, 0.0, (self.width - CANVAS_W).max(0.0)), clamp(ty, 0.0, (self.height - CANVAS_H).max(0.0)))
    }

    fn snap_camera(&mut self) {
        (self.cam_x, self.cam_y) = self.camera_at();
    }

    fn update_camera(&mut self) {
        let (x, y) = self.camera_at();
        self.cam_x += (x - self.cam_x) * 0.12;
        self.cam_y += (y - self.cam_y) * 0.12;
    }

    /// The line that is said now.
    pub fn line(&self) -> Option<&Line> {
        self.active_dialogue.as_ref()?.lines.get(self.dialogue_line as usize)
    }

    /// `getPromptText`.
    pub fn prompt_text(&self) -> Option<&str> {
        if self.active_dialogue.is_some() || self.fade_dir != 0.0 {
            return None;
        }
        self.prompt.as_deref()
    }

}

pub struct Lock {
    pub locked: bool,
    pub label: String,
    pub toll: bool,
}

fn toll_of(cost: f64, meta: &Meta) -> f64 {
    if meta.active_rule() == Some(Rule::HighStakes) { (cost * 1.5).ceil() } else { cost }
}

fn caged(spec: &Entity, save: &Run) -> bool {
    spec.group.is_some_and(|group| !save.flag(&format!("puzzle:{}", &*group)))
}
