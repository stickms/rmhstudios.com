//! `renderer.ts` and `TileGenerator.renderTiles`/`renderProps`: one frame of a run as triangles and texts. No page in
//! it: which pictures have arrived is asked of [`Art`].

use std::f64::consts::PI;

use kit::data::Text;

use super::batch::{Batch, faded};
use crate::engine::animation::{AnimKind, AnimationState, SheetId, get_current_frame_index};
use crate::engine::camera::{is_visible, world_to_screen};
use crate::engine::data::{self, SPRITES, Shape};
use crate::engine::multiplayer::snapshot_view::PlayerMarker;
use crate::engine::tile_generator::{DestructibleProp, PropType, TileGenerator, TileType};
use crate::engine::types::{GameWorld, PickupEntity, PickupType, StatusType};

/// The sprite sheets that have arrived, by their place in `SPRITES.sheets`. Sheet `i` is texture `i + 1`.
pub trait Art {
    /// The picture's size, once it can be drawn.
    fn size(&self, sheet: usize) -> Option<(f64, f64)>;
}

/// A line of text, drawn after the shapes of its layer.
pub struct Label {
    pub text: String,
    /// CSS px of the world; always bold but for `plain`.
    pub size: u32,
    pub plain: bool,
    pub color: String,
    /// A 3 px dark outline of this colour.
    pub outline: Option<&'static str>,
    /// `(x, y)` is the middle of the line, not its baseline.
    pub middle: bool,
    pub x: f64,
    pub y: f64,
    pub alpha: f64,
}

/// In the order drawn: `batch`, `labels`, `over`, `over_labels`.
#[derive(Default)]
pub struct Frame {
    pub batch: Batch,
    pub labels: Vec<Label>,
    pub over: Batch,
    pub over_labels: Vec<Label>,
}

impl Frame {
    pub fn clear(&mut self) {
        self.batch.clear();
        self.labels.clear();
        self.over.clear();
        self.over_labels.clear();
    }
}

#[derive(Default)]
pub struct State {
    /// Where the local body and the local marker were drawn: they follow with a little smoothing.
    player: Option<(f64, f64)>,
    marker: Option<(f64, f64)>,
}

const WHITE: [f32; 4] = [1.0; 4];
const TILE: f64 = 64.0;
const SMOOTHING: f64 = 0.35;
const SNAP: f64 = 96.0;

fn smooth(state: &mut Option<(f64, f64)>, to: (f64, f64)) -> (f64, f64) {
    let next = match *state {
        Some((x, y)) if (to.0 - x).powi(2) + (to.1 - y).powi(2) < SNAP * SNAP => {
            (x + (to.0 - x) * SMOOTHING, y + (to.1 - y) * SMOOTHING)
        }
        _ => to,
    };
    *state = Some(next);
    next
}

/// The place in `SPRITES.sheets` of `…/dir/name.png`, where `id` writes `-` as `_`.
fn sheet_of(dir: &str, id: &str) -> Option<usize> {
    let id = if id == "elder_lich_malachar" { "elder-lich" } else { id };
    let plain = |b: u8| if b == b'_' { b'-' } else { b };
    SPRITES.sheets.iter().position(|sheet| {
        let mut parts = sheet.src.strip_suffix(".png").unwrap_or_default().rsplit('/');
        let name = parts.next().unwrap_or_default();
        parts.next() == Some(dir) && name.bytes().eq(id.bytes().map(plain))
    })
}

fn sheet_of_anim(sheet: SheetId) -> Option<usize> {
    match sheet {
        SheetId::Player(id) => sheet_of("characters", &id),
        SheetId::Enemy(id) => sheet_of("enemies", &id),
        SheetId::Boss(id) => sheet_of("bosses", &id),
        SheetId::Summon => sheet_of("characters", "echo"),
    }
}

fn frame_of(map: &[(Text, u32)], name: &str) -> Option<u32> {
    map.iter().find(|(key, _)| key.0 == name).map(|(_, frame)| *frame)
}

struct Painter<'a> {
    art: &'a dyn Art,
    out: &'a mut Frame,
    world: &'a GameWorld,
}

/// One frame of a picture: its texture and the corners of it.
struct Cut {
    tex: u32,
    w: f64,
    h: f64,
    uv: [f32; 4],
}

impl Painter<'_> {
    fn cut(&self, sheet: Option<usize>, frame: u32) -> Option<Cut> {
        let at = sheet?;
        let (width, height) = self.art.size(at)?;
        let def = &SPRITES.sheets[at];
        let (fw, fh) = (f64::from(def.frame_width), f64::from(def.frame_height));
        let cols = (width / fw).floor().max(1.0) as u32;
        let (x, y) = (f64::from(frame % cols) * fw, f64::from(frame / cols) * fh);
        let uv = [x / width, y / height, (x + fw) / width, (y + fh) / height].map(|v| v as f32);
        Some(Cut { tex: at as u32 + 1, w: fw, h: fh, uv })
    }

    /// `drawSprite` and its kin: `scale` about `(x, y)`, on whole pixels.
    fn sprite(&mut self, cut: &Cut, at: (f64, f64), scale: f64, flip: bool, tint: [f32; 4]) {
        let (w, h) = (cut.w * scale, cut.h * scale);
        let mut uv = cut.uv;
        if flip {
            uv.swap(0, 2);
        }
        self.out.batch.quad(cut.tex, (at.0 - w / 2.0).round(), (at.1 - h / 2.0).round(), w, h, uv, tint);
    }

    fn screen(&self, x: f64, y: f64) -> (f64, f64) {
        world_to_screen(&self.world.camera, x, y)
    }

    fn sees(&self, x: f64, y: f64, margin: f64) -> bool {
        is_visible(&self.world.camera, x, y, margin)
    }

    fn hp_bar(&mut self, x: f64, y: f64, width: f64, height: f64, hp: f64, max: f64) {
        let frac = (hp / max).max(0.0);
        let color = if frac > 0.5 {
            "#44ff44"
        } else if frac > 0.25 {
            "#ffaa00"
        } else {
            "#ff3333"
        };
        self.out.batch.rect(x, y, width, height, "rgba(0,0,0,0.6)", 1.0);
        self.out.batch.rect(x, y, width * frac, height, color, 1.0);
    }

    fn tiles(&mut self, tiles: &TileGenerator) {
        let camera = &self.world.camera;
        let sheet = sheet_of("tiles", "tileset");
        for tile in tiles.get_visible_tiles(camera) {
            let (x, y) = self.screen(tile.x * TILE, tile.y * TILE);
            let frames = SPRITES.tile_frames.0.iter().find(|(k, _)| k.0 == tile.kind.word()).map(|(_, f)| f);
            let frame = frames.and_then(|f| f.get(tile.variant as usize).or_else(|| f.first()));
            if let Some(cut) = frame.and_then(|frame| self.cut(sheet, *frame)) {
                self.out.batch.quad(cut.tex, x.round(), y.round(), TILE, TILE, cut.uv, WHITE);
                continue;
            }
            let colors = match tile.kind {
                TileType::DarkGrass => ["#1a2e1a", "#1e331e", "#162b16", "#1b301b"],
                TileType::CrackedStone => ["#3a3a3a", "#333333", "#404040", "#373737"],
                TileType::GraveyardPath => ["#2a2520", "#2e2822", "#26211c", "#2c2620"],
            };
            let b = &mut self.out.batch;
            b.rect(x, y, TILE, TILE, colors[tile.variant as usize % 4], 1.0);
            let edge = "rgba(0,0,0,0.15)";
            b.rect(x, y, TILE, 1.0, edge, 1.0);
            b.rect(x, y, 1.0, TILE, edge, 1.0);
            b.rect(x + TILE - 1.0, y, 1.0, TILE, edge, 1.0);
            b.rect(x, y + TILE - 1.0, TILE, 1.0, edge, 1.0);
        }
    }

    fn props(&mut self, tiles: &TileGenerator) {
        let camera = self.world.camera;
        let (half_w, half_h) = (camera.width / 2.0 + 64.0, camera.height / 2.0 + 64.0);
        let props = sheet_of("props", "props");
        let structures = sheet_of("props", "structures");
        for prop in &tiles.props {
            if prop.destroyed || (prop.x - camera.x).abs() > half_w || (prop.y - camera.y).abs() > half_h {
                continue;
            }
            let (x, y) = self.screen(prop.x, prop.y);
            let at = (x, y - 8.0);
            let name = prop.kind.word();
            let max = prop_hp(prop.kind);
            let pick = |whole: &[(Text, u32)], broken: &[(Text, u32)], damaged: bool| {
                let healthy = frame_of(whole, name);
                if damaged { frame_of(broken, name).or(healthy) } else { healthy }
            };
            let cut = if matches!(prop.kind, PropType::Barrel | PropType::Urn) {
                let frame = pick(SPRITES.prop_frames.0, SPRITES.prop_damaged_frames.0, prop.hp < max);
                self.cut(props, frame.unwrap_or(0))
            } else {
                let damaged = prop.hp < max * 0.6;
                pick(SPRITES.structure_prop_frames.0, SPRITES.structure_prop_damaged_frames.0, damaged)
                    .and_then(|frame| self.cut(structures, frame))
            };
            match cut {
                Some(cut) => self.sprite(&cut, at, SPRITES.prop_scale, false, WHITE),
                None => prop_shapes(&mut self.out.batch, prop, at.0, at.1),
            }
        }
    }

    fn auras(&mut self) {
        for a in &self.world.auras {
            if !self.sees(a.x, a.y, a.radius) {
                continue;
            }
            let (x, y) = self.screen(a.x, a.y);
            self.out.batch.circle(x, y, a.radius, "#8844ff", 0.15);
            self.out.batch.ring(x, y, a.radius, 2.0, "#aa66ff", 0.3);
        }
    }

    fn pools(&mut self) {
        for p in self.world.projectiles.iter().filter(|p| p.is_pool) {
            let radius = p.pool_radius.filter(|r| *r != 0.0).unwrap_or(p.radius);
            if !self.sees(p.x, p.y, radius) {
                continue;
            }
            let (x, y) = self.screen(p.x, p.y);
            let color: &str = if p.color.is_empty() { "#44ff44" } else { &p.color };
            let r = radius * (0.97 + 0.03 * (p.pool_timer.unwrap_or(0.0) * 3.0).sin());
            let b = &mut self.out.batch;
            // A radial gradient, roughly.
            b.circle(x, y, r, color, 0.13);
            b.circle(x, y, r * 0.5, color, 0.27);
            b.circle(x, y, r * 0.2, color, 0.4);
            b.ring(x, y, r, 2.0, color, 0.5);
            b.ring(x, y, r * 0.5, 1.0, color, 0.3);
        }
    }

    /// XP first, under the rest.
    fn pickups(&mut self) {
        let is_xp =
            |p: &PickupEntity| matches!(p.kind, PickupType::XpSmall | PickupType::XpMedium | PickupType::XpLarge);
        let sheet = sheet_of("pickups", "pickups");
        for xp in [true, false] {
            for p in self.world.pickups.iter().filter(|p| is_xp(p) == xp) {
                if !self.sees(p.x, p.y, 20.0) {
                    continue;
                }
                let (x, y) = self.screen(p.x, p.y);
                if xp {
                    let (color, size) = xp_orb(p.value);
                    self.out.batch.diamond(x, y, size, color, 1.0);
                    if p.value >= 5.0 {
                        self.out.batch.diamond(x, y, size + 2.0, color, 0.2);
                    }
                    continue;
                }
                let frame = frame_of(SPRITES.pickup_frames.0, p.kind.word());
                match frame.and_then(|frame| self.cut(sheet, frame)) {
                    Some(cut) => self.sprite(&cut, (x, y), SPRITES.pickup_scale, false, WHITE),
                    None => pickup_shapes(&mut self.out.batch, p.kind, x, y),
                }
            }
        }
    }

    fn melee(&mut self) {
        for h in &self.world.melee_hitboxes {
            if !self.sees(h.x, h.y, h.radius) {
                continue;
            }
            let (x, y) = self.screen(h.x, h.y);
            let life = if h.max_lifetime == 0.0 { 0.2 } else { h.max_lifetime };
            let progress = 1.0 - h.lifetime / life;
            let fade = (1.0 - progress * 1.5).max(0.0);
            let b = &mut self.out.batch;
            if h.arc >= PI * 1.9 {
                // A full cleave: a ring that grows.
                let r = h.radius * (0.3 + 0.7 * progress);
                b.ring(x, y, r, h.radius * 0.15 * fade, "#ffffff", 0.4 * fade);
                b.circle(x, y, r, "#ffffff", 0.15 * fade);
                continue;
            }
            let swept = (progress * 2.0).min(1.0);
            let start = h.angle - h.arc / 2.0;
            let end = start + h.arc * swept;
            let inner = h.radius * 0.4;
            let outer = h.radius * (0.6 + 0.4 * swept);
            let trail = (outer - inner) * fade;
            let mid = (inner + outer) / 2.0;
            b.arc(x, y, mid - trail / 2.0, mid + trail / 2.0, start, end, "#ffffff", 0.6 * fade);
            b.arc(x, y, mid - trail, mid + trail, start, end, "#aaccff", 0.2 * fade);
            if swept < 0.9 {
                b.circle(x + end.cos() * outer, y + end.sin() * outer, 3.0, "#ffffff", 0.8 * fade);
            }
        }
    }

    fn summons(&mut self) {
        for s in &self.world.summons {
            if !self.sees(s.x, s.y, s.radius + 10.0) {
                continue;
            }
            let at = self.screen(s.x, s.y);
            let cut = s.anim_state.and_then(|a| self.cut(sheet_of_anim(a.sheet), get_current_frame_index(&a)));
            match cut {
                Some(cut) => self.sprite(&cut, at, SPRITES.summon_scale, false, WHITE),
                None => {
                    self.out.batch.polygon(at.0, at.1, s.radius, 3, -PI / 2.0, "#bbccaa", 1.0);
                    self.out.batch.ring(at.0, at.1, s.radius, 1.0, "#889977", 1.0);
                }
            }
        }
        for s in self.world.summons.iter().filter(|s| s.hp < s.max_hp) {
            if !self.sees(s.x, s.y, s.radius + 10.0) {
                continue;
            }
            let (x, y) = self.screen(s.x, s.y);
            let (w, x, y) = (s.radius * 2.0, x - s.radius, y - s.radius - 6.0);
            self.out.batch.rect(x, y, w, 2.0, "rgba(0,0,0,0.5)", 1.0);
            self.out.batch.rect(x, y, w * (s.hp / s.max_hp).max(0.0), 2.0, "#88cc88", 1.0);
        }
    }

    fn enemies(&mut self) {
        let world = self.world;
        for e in &world.enemies {
            if !self.sees(e.x, e.y, e.radius + 20.0) {
                continue;
            }
            let at = self.screen(e.x, e.y);
            let boss = e.is_boss && e.boss_id.is_some();
            let scale = (e.radius * 2.0 / if boss { 32.0 } else { 16.0 }).max(1.0);
            let drawn = e.anim_state.and_then(|a| {
                let cut = self.cut(sheet_of_anim(a.sheet), get_current_frame_index(&a))?;
                Some((cut, a.kind == AnimKind::WalkSide && e.last_move_vx < 0.0))
            });
            if e.is_dead {
                let alpha = (e.corpse_timer * 1.5).min(1.0);
                match drawn {
                    Some((cut, flip)) => self.sprite(&cut, at, scale, flip, [0.4, 0.4, 0.4, alpha as f32]),
                    None => self.out.batch.circle(at.0, at.1, e.radius, "#666666", alpha * 0.5),
                }
                continue;
            }
            let alpha = if e.intangible { e.opacity } else { 1.0 };
            let flashing = e.flash_timer > 0.0;
            if let Some((cut, flip)) = drawn {
                if flashing {
                    self.sprite(&cut, at, scale, flip, WHITE);
                    self.sprite(&cut, at, scale, flip, [3.0, 3.0, 3.0, 0.7]);
                } else {
                    let tint = [1.0, 1.0, 1.0, alpha.min(1.0) as f32];
                    self.sprite(&cut, at, scale, flip, tint);
                }
            } else {
                let def = data::enemy(&e.def_id);
                let color: &str = match def {
                    _ if flashing => "#ffffff",
                    Some(def) => &def.color,
                    None if e.is_boss => "#dd2222",
                    None => "#cc4444",
                };
                let shape = def.map_or(if e.is_boss { Shape::Star } else { Shape::Circle }, |d| d.shape);
                let (x, y, r) = (at.0, at.1, e.radius);
                let b = &mut self.out.batch;
                match shape {
                    Shape::Circle => b.circle(x, y, r, color, alpha),
                    Shape::Square => b.rect(x - r, y - r, r * 2.0, r * 2.0, color, alpha),
                    Shape::Triangle => b.polygon(x, y, r, 3, -PI / 2.0, color, alpha),
                    Shape::Diamond => b.polygon(x, y, r, 4, PI / 4.0, color, alpha),
                    Shape::Pentagon => b.polygon(x, y, r, 5, -PI / 2.0, color, alpha),
                    Shape::Hexagon => b.polygon(x, y, r, 6, -PI / 2.0, color, alpha),
                    Shape::Star => b.star(x, y, r, color, alpha),
                }
                if e.is_boss {
                    b.ring(x, y, r + 4.0, 2.0, "#ff0000", alpha);
                }
            }
            if e.armor > 0.0 {
                self.out.labels.push(Label {
                    text: format!("[{}]", e.armor as i64),
                    size: 10,
                    plain: true,
                    color: "#aaaacc".into(),
                    outline: None,
                    middle: false,
                    x: at.0,
                    y: at.1 + e.radius + 12.0,
                    alpha: 1.0,
                });
            }
        }
        // Status tints and health bars, over every body.
        for e in world.enemies.iter().filter(|e| !e.is_dead) {
            if !self.sees(e.x, e.y, e.radius + 20.0) || e.status_effects.is_empty() && e.hp >= e.max_hp {
                continue;
            }
            let (x, y) = self.screen(e.x, e.y);
            for effect in &e.status_effects {
                let tint = match effect.kind {
                    StatusType::Poison => "rgba(0,200,0,0.3)",
                    StatusType::Slow => "rgba(100,100,255,0.3)",
                    StatusType::Stun => "rgba(255,255,0,0.4)",
                    StatusType::Freeze => "rgba(100,200,255,0.4)",
                    StatusType::Curse => "rgba(100,0,100,0.3)",
                    StatusType::Mark => "rgba(255,100,0,0.3)",
                    StatusType::Empower => "rgba(255,200,0,0.2)",
                    StatusType::Intangible => "rgba(200,200,255,0.2)",
                };
                self.out.batch.circle(x, y, e.radius + 1.0, tint, 1.0);
            }
            if e.hp < e.max_hp {
                let w = e.radius * 2.5;
                self.hp_bar(x - w / 2.0, y - e.radius - 8.0, w, 3.0, e.hp, e.max_hp);
            }
        }
    }

    fn projectiles(&mut self) {
        let world = self.world;
        let sheet = sheet_of("projectiles", "projectiles");
        let textured = sheet.is_some_and(|at| self.art.size(at).is_some());
        let shown =
            || world.projectiles.iter().filter(|p| !p.is_pool && is_visible(&world.camera, p.x, p.y, p.radius + 5.0));
        if textured {
            // Every glow under every sprite.
            for p in shown() {
                let (x, y) = self.screen(p.x, p.y);
                let (color, alpha): (&str, f64) = if p.is_enemy {
                    ("#ff3232", 0.25)
                } else if p.color.is_empty() {
                    ("#ffcc00", 0.25)
                } else {
                    (&p.color, 64.0 / 255.0)
                };
                self.out.batch.circle(x, y, p.radius + 3.0, color, alpha);
            }
            for p in shown() {
                let at = self.screen(p.x, p.y);
                if let Some(cut) = self.cut(sheet, u32::from(p.is_enemy)) {
                    self.sprite(&cut, at, (p.radius * 2.0 / 8.0).max(1.0), false, WHITE);
                }
            }
            return;
        }
        for p in shown() {
            let (x, y) = self.screen(p.x, p.y);
            let own: &str = if p.color.is_empty() { "#ffcc00" } else { &p.color };
            let color = if p.is_enemy { "#cc3333" } else { own };
            self.out.batch.circle(x, y, p.radius.max(2.0), color, 1.0);
            let glow = if p.is_enemy { "#ff3232" } else { own };
            self.out.batch.ring(x, y, p.radius + 2.0, 2.0, glow, 0.3);
        }
    }

    /// A player's body from its animation, if its sheet has arrived.
    fn body(&mut self, anim: Option<AnimationState>, facing_x: f64, at: (f64, f64), alpha: f64) -> bool {
        let Some(anim) = anim else { return false };
        let Some(cut) = self.cut(sheet_of_anim(anim.sheet), get_current_frame_index(&anim)) else { return false };
        let flip = anim.kind == AnimKind::WalkSide && facing_x < 0.0;
        self.sprite(&cut, at, SPRITES.player_scale, flip, [1.0, 1.0, 1.0, alpha.min(1.0) as f32]);
        true
    }

    fn player(&mut self, state: &mut State) {
        let p = &self.world.player;
        let at = smooth(&mut state.player, self.screen(p.x, p.y));
        // Invincibility flickers.
        let alpha = if p.i_frames > 0.0 { 0.5 + 0.3 * (p.i_frames * 20.0).sin() } else { 1.0 };
        if p.shield_hp > 0.0 {
            self.out.batch.ring(at.0, at.1, p.radius + 6.0, 2.0, "rgba(100,180,255,0.5)", 1.0);
        }
        if !self.body(p.anim_state, p.facing_x, at, alpha) {
            let (x, y, r) = (at.0, at.1, p.radius);
            let b = &mut self.out.batch;
            b.circle(x, y, r, "#44aaff", alpha);
            b.circle(x - 2.0, y - 2.0, r * 0.5, "rgba(255,255,255,0.2)", alpha);
            // Which way it faces.
            let facing = p.facing_y.atan2(p.facing_x);
            let tip = (x + facing.cos() * (r + 6.0), y + facing.sin() * (r + 6.0));
            let base = |turn: f64| (x + (facing + turn).cos() * r * 0.5, y + (facing + turn).sin() * r * 0.5);
            let (l, rt) = (base(PI * 0.85), base(-PI * 0.85));
            let mid = ((tip.0 + l.0 + rt.0) / 3.0, (tip.1 + l.1 + rt.1) / 3.0);
            b.polygon(mid.0, mid.1, r * 0.5, 3, facing - PI / 2.0, "#88ccff", alpha);
        }
        if p.hp < p.max_hp {
            self.hp_bar(at.0 - 14.0, at.1 + p.radius + 6.0, 28.0, 3.0, p.hp, p.max_hp);
        }
    }

    fn markers(&mut self, state: &mut State, players: &[PlayerMarker]) {
        // Teammates' bodies (the local one is already drawn) and every ring.
        for m in players {
            if m.state == 2 || !self.sees(m.x, m.y, 60.0) {
                continue;
            }
            let at = self.screen(m.x, m.y);
            let at = if m.is_local { smooth(&mut state.marker, at) } else { at };
            let downed = m.state == 1;
            if !m.is_local {
                let alpha = if downed { 0.45 } else { 1.0 };
                if !self.body(m.anim_state, m.facing_x, at, alpha) {
                    self.out.batch.circle(at.0, at.1, m.radius, &m.color, alpha);
                }
            }
            self.out.batch.ring(at.0, at.1, m.radius + 9.0, 2.0, &m.color, if downed { 0.35 } else { 0.8 });
            if m.state == 0 && m.hp < m.max_hp && !m.is_local {
                self.hp_bar(at.0 - 14.0, at.1 + m.radius + 6.0, 28.0, 3.0, m.hp, m.max_hp);
            }
            if downed && m.revive > 0.0 {
                self.out.batch.ring(at.0, at.1, m.radius + 14.0, 3.0, "#000000", 0.5);
                self.out.batch.ring(at.0, at.1, m.radius + 14.0, 3.0, "#44ff88", 0.35 + 0.65 * m.revive);
            }
        }
        for m in players {
            if m.state == 2 || !self.sees(m.x, m.y, 80.0) {
                continue;
            }
            let (x, y) = self.screen(m.x, m.y);
            let downed = m.state == 1;
            let text =
                if downed { format!("{} ({}s)", m.name, m.down_timer.ceil().max(0.0) as i64) } else { m.name.clone() };
            self.out.labels.push(Label {
                text,
                size: 11,
                plain: false,
                color: if downed { "#ff8888".into() } else { m.color.clone() },
                outline: Some("rgba(0,0,0,0.85)"),
                middle: false,
                x,
                y: y - m.radius - 26.0,
                alpha: 1.0,
            });
        }
    }

    fn particles(&mut self) {
        for p in &self.world.particles {
            if !self.sees(p.x, p.y, 50.0) {
                continue;
            }
            let (x, y) = self.screen(p.x, p.y);
            let alpha = (p.life / p.max_life).clamp(0.0, 1.0);
            match p.text.as_deref().filter(|t| !t.is_empty()) {
                Some(text) => self.out.labels.push(Label {
                    text: text.into(),
                    size: p.font_size.filter(|s| *s > 0.0).unwrap_or(14.0).round() as u32,
                    plain: false,
                    color: p.color.to_string(),
                    outline: Some("rgba(0,0,0,0.8)"),
                    middle: true,
                    x,
                    y,
                    alpha,
                }),
                None => self.out.batch.circle(x, y, p.radius * alpha, &p.color, alpha),
            }
        }
    }

    fn boss_warning(&mut self) {
        let world = self.world;
        let Some(warning) = &world.boss_warning else { return };
        let flash = 0.5 + 0.5 * (warning.timer * 8.0).sin();
        let camera = &world.camera;
        let (w, h) = (camera.width, camera.height);
        let boss = world.enemies.iter().find(|e| e.is_boss && e.boss_id == Some(warning.boss_id));
        let Some(boss) = boss else {
            self.out.over_labels.push(Label {
                text: "! BOSS INCOMING !".into(),
                size: 28,
                plain: false,
                color: "#ff2222".into(),
                outline: None,
                middle: true,
                x: w / 2.0,
                y: 60.0,
                alpha: flash,
            });
            return;
        };
        if self.sees(boss.x, boss.y, 0.0) {
            return;
        }
        // An arrow at the edge, towards the boss.
        let to = self.screen(boss.x, boss.y);
        let angle = (to.1 - h / 2.0).atan2(to.0 - w / 2.0);
        let margin = 40.0;
        let x = (w / 2.0 + angle.cos() * (w / 2.0 - margin)).min(w - margin).max(margin);
        let y = (h / 2.0 + angle.sin() * (h / 2.0 - margin)).min(h - margin).max(margin);
        let (cos, sin) = (angle.cos(), angle.sin());
        let at = |px: f64, py: f64| (x + px * cos - py * sin, y + px * sin + py * cos);
        let b = &mut self.out.over;
        b.tri(at(15.0, 0.0), at(-8.0, -8.0), at(-4.0, 0.0), "#ff2222", flash);
        b.tri(at(15.0, 0.0), at(-4.0, 0.0), at(-8.0, 8.0), "#ff2222", flash);
    }

    fn minimap(&mut self) {
        const SIZE: f64 = 200.0;
        const RANGE: f64 = 2000.0;
        let world = self.world;
        let (half, scale) = (SIZE / 2.0, SIZE / (RANGE * 2.0));
        let (cx, cy) = (world.camera.width - 12.0 - half, world.camera.height - 12.0 - half);
        let b = &mut self.out.over;
        b.polygon(cx, cy, half, 64, 0.0, "#111118", 0.75);
        // Where a thing is on the map, if inside the circle.
        let place = |x: f64, y: f64| {
            let (dx, dy) = ((x - world.player.x) * scale, (y - world.player.y) * scale);
            (dx.hypot(dy) <= half - 2.0).then_some((cx + dx, cy + dy))
        };
        for e in &world.enemies {
            if let Some((x, y)) = place(e.x, e.y) {
                let dot = if e.is_boss { 4.0 } else { 1.5 };
                b.rect(x - dot / 2.0, y - dot / 2.0, dot, dot, "#ff4444", 1.0);
            }
        }
        for p in &world.pickups {
            if let Some((x, y)) = place(p.x, p.y) {
                let color = match p.kind {
                    PickupType::Chest => "#c8a23c",
                    PickupType::Coin => "#ffd700",
                    PickupType::Food => "#ff3333",
                    _ => "#4488ff",
                };
                b.rect(x - 1.0, y - 1.0, 2.0, 2.0, color, 1.0);
            }
        }
        b.circle(cx, cy, 3.0, "#ffffff", 1.0);
        b.arc(cx, cy, half - 1.0, half + 1.0, 0.0, PI / 2.0, "#aaaacc", 0.6);
        b.arc(cx, cy, half - 1.0, half + 1.0, PI / 2.0, PI, "#aaaacc", 0.6);
        b.arc(cx, cy, half - 1.0, half + 1.0, PI, PI * 1.5, "#aaaacc", 0.6);
        b.arc(cx, cy, half - 1.0, half + 1.0, PI * 1.5, PI * 2.0, "#aaaacc", 0.6);
        self.out.over_labels.push(Label {
            text: "TAB — Minimap".into(),
            size: 10,
            plain: true,
            color: "#ffffff".into(),
            outline: None,
            middle: false,
            x: cx,
            y: cy - half - 4.0,
            alpha: 0.5,
        });
    }
}

fn prop_hp(kind: PropType) -> f64 {
    match kind {
        PropType::Tombstone | PropType::Barrel | PropType::Urn => 2.0,
        PropType::FenceH | PropType::FenceV => 5.0,
        PropType::FencePost => 8.0,
        PropType::Wall | PropType::WallV => 12.0,
        PropType::Hedge => 3.0,
        PropType::Crate => 4.0,
        PropType::Well => 999.0,
    }
}

/// `drawPropVector`.
fn prop_shapes(b: &mut Batch, prop: &DestructibleProp, x: f64, y: f64) {
    const POST: &str = "#6b5535";
    let r = |b: &mut Batch, dx: f64, dy: f64, w: f64, h: f64, color: &str| {
        b.rect(x + dx, y + dy, w, h, color, 1.0);
    };
    match prop.kind {
        PropType::Tombstone => {
            r(b, -8.0, -20.0, 16.0, 20.0, "#666677");
            b.circle(x, y - 20.0, 8.0, "#666677", 1.0);
        }
        PropType::Barrel => {
            b.circle(x, y - 6.0, 11.0, "#6b4e2a", 1.0);
            r(b, -10.0, -10.0, 20.0, 2.0, "#8b7355");
            r(b, -10.0, -2.0, 20.0, 2.0, "#8b7355");
        }
        PropType::Urn => {
            r(b, -5.0, -14.0, 10.0, 14.0, "#8b7355");
            r(b, -3.0, -16.0, 6.0, 2.0, "#8b7355");
        }
        PropType::FenceH => {
            r(b, -26.0, -12.0, 52.0, 4.0, "#8b6f47");
            r(b, -26.0, -4.0, 52.0, 4.0, "#8b6f47");
            r(b, -24.0, -16.0, 4.0, 18.0, POST);
            r(b, 20.0, -16.0, 4.0, 18.0, POST);
        }
        PropType::FenceV => {
            r(b, -4.0, -26.0, 4.0, 52.0, "#8b6f47");
            r(b, 4.0, -26.0, 4.0, 52.0, "#8b6f47");
            r(b, -6.0, -24.0, 16.0, 4.0, POST);
            r(b, -6.0, 20.0, 16.0, 4.0, POST);
        }
        PropType::FencePost => {
            r(b, -6.0, -18.0, 12.0, 20.0, POST);
            r(b, -7.0, -19.0, 14.0, 4.0, "#5a4a2a");
        }
        PropType::Wall => {
            r(b, -26.0, -14.0, 52.0, 20.0, "#5a5a5a");
            r(b, -26.0, -6.0, 52.0, 1.0, "#444444");
        }
        PropType::WallV => {
            r(b, -10.0, -26.0, 20.0, 52.0, "#5a5a5a");
            r(b, -2.0, -26.0, 1.0, 52.0, "#444444");
        }
        PropType::Hedge => {
            b.circle(x, y - 6.0, 22.0, "#1e4a1e", 1.0);
            b.circle(x - 8.0, y - 10.0, 10.0, "#2d5a2d", 1.0);
            b.circle(x + 6.0, y - 8.0, 12.0, "#2d5a2d", 1.0);
            b.circle(x - 2.0, y - 16.0, 8.0, "#2d5a2d", 1.0);
        }
        PropType::Crate => {
            r(b, -11.0, -16.0, 22.0, 18.0, "#7a5c30");
            r(b, -11.0, -16.0, 22.0, 3.0, "#8b7340");
        }
        PropType::Well => {
            b.circle(x, y - 4.0, 14.0, "#6a6a7a", 1.0);
            b.circle(x, y - 6.0, 8.0, "#1a1a2a", 1.0);
            b.ring(x, y - 4.0, 14.0, 2.0, "#555566", 1.0);
            r(b, -12.0, -22.0, 3.0, 20.0, POST);
            r(b, 9.0, -22.0, 3.0, 20.0, POST);
            r(b, -13.0, -24.0, 26.0, 3.0, POST);
        }
    }
    let max = prop_hp(prop.kind);
    if prop.hp < max && prop.hp > 0.0 {
        let color = faded("#ff6464", 0.3 + 0.3 * (1.0 - prop.hp / max));
        b.quad(super::batch::WHITE, x - 3.0, y - 12.0, 2.0, 7.0, [0.5; 4], color);
        b.quad(super::batch::WHITE, x - 1.0, y - 18.0, 2.0, 6.0, [0.5; 4], color);
    }
}

fn pickup_shapes(b: &mut Batch, kind: PickupType, x: f64, y: f64) {
    match kind {
        PickupType::Coin => {
            b.circle(x, y, 5.0, "#ffd700", 1.0);
            b.ring(x, y, 5.0, 1.0, "#b8960f", 1.0);
        }
        PickupType::Food => {
            b.rect(x - 2.0, y - 6.0, 4.0, 12.0, "#ff3333", 1.0);
            b.rect(x - 6.0, y - 2.0, 12.0, 4.0, "#ff3333", 1.0);
        }
        PickupType::Magnet => b.diamond(x, y, 6.0, "#ff6600", 1.0),
        PickupType::Vacuum => b.diamond(x, y, 7.0, "#cc00ff", 1.0),
        PickupType::Rosary => b.diamond(x, y, 7.0, "#ffffff", 1.0),
        PickupType::Chest => {
            b.rect(x - 8.0, y - 6.0, 16.0, 12.0, "#c8a23c", 1.0);
            b.rect(x - 2.0, y - 2.0, 4.0, 4.0, "#8b6914", 1.0);
        }
        PickupType::Clock => {
            b.circle(x, y, 6.0, "#66ccff", 1.0);
            b.ring(x, y, 6.0, 1.5, "#3399cc", 1.0);
        }
        PickupType::ShieldOrb => {
            b.circle(x, y, 6.0, "#66aaff", 1.0);
            b.ring(x, y, 6.0, 2.0, "#88ccff", 1.0);
            b.circle(x - 1.0, y - 2.0, 2.0, "rgba(255,255,255,0.4)", 1.0);
        }
        PickupType::Bomb => {
            b.circle(x, y + 1.0, 6.0, "#333333", 1.0);
            b.ring(x, y + 1.0, 6.0, 1.5, "#ff4444", 1.0);
            b.circle(x + 4.0, y - 8.0, 2.0, "#ffaa00", 1.0);
        }
        PickupType::XpSmall | PickupType::XpMedium | PickupType::XpLarge => {}
    }
}

/// An XP orb's colour and size.
fn xp_orb(value: f64) -> (&'static str, f64) {
    match value {
        v if v >= 50.0 => ("#ff4444", 11.0),
        v if v >= 25.0 => ("#ff8800", 10.0),
        v if v >= 10.0 => ("#ffcc00", 9.0),
        v if v >= 5.0 => ("#44cc44", 8.0),
        v if v >= 3.0 => ("#66bbff", 6.0),
        _ => ("#4488ff", 6.0),
    }
}

/// `renderFrame`. `players` is empty in a solo run.
pub fn draw(
    out: &mut Frame,
    state: &mut State,
    art: &dyn Art,
    world: &GameWorld,
    tiles: &TileGenerator,
    players: &[PlayerMarker],
) {
    out.clear();
    let mut p = Painter { art, out, world };
    p.tiles(tiles);
    p.props(tiles);
    p.auras();
    p.pools();
    p.pickups();
    p.melee();
    p.summons();
    p.enemies();
    p.projectiles();
    p.player(state);
    p.markers(state, players);
    p.particles();
    p.boss_warning();
    if world.input_state.keys.iter().any(|k| k == "tab") {
        p.minimap();
    }
}
