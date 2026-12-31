//! What the renderer and the HUD need of a frame (`SpWorld.snapshot`).

use super::SpWorld;
use crate::entities::base::{Extra, Kind};
use crate::entities::brush::BrushClass;
use crate::player::Portalgun;
use crate::portal::service::PortalState;
use source_formats::math::Vec3;
use source_sim::game::entity::EF_NODRAW;
use source_sim::types::NO_ENTITY;

#[derive(Clone, Debug, PartialEq)]
pub struct AnimSnapshot {
    pub sequence: String,
    pub start_time: f64,
    pub rate: f64,
    pub looped: bool,
    /// 0 to 1.
    pub cycle: f64,
}

/// An entity that can be drawn.
#[derive(Clone, Debug, PartialEq)]
pub struct EntitySnapshot {
    pub id: i32,
    pub classname: String,
    pub targetname: String,
    pub model: String,
    pub bsp_model: i32,
    pub origin: Vec3,
    pub angles: Vec3,
    pub skin: f64,
    pub body: f64,
    pub effects: u32,
    pub render_mode: i32,
    pub render_alpha: f64,
    pub render_color: u32,
    pub parent: i32,
    pub visible: bool,
    pub anim: Option<AnimSnapshot>,
    pub extra: Option<Extra>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PlayerSnapshot {
    pub origin: Vec3,
    pub velocity: Vec3,
    pub eye_angles: Vec3,
    pub view_offset_z: f64,
    pub punch_angle: Vec3,
    pub ducked: bool,
    pub on_ground: bool,
    pub health: f64,
    pub armor: f64,
    pub has_suit: bool,
    pub suit_power: f64,
    pub sprinting: bool,
    pub flashlight: bool,
    pub dead: bool,
    /// −1 for nothing.
    pub held: i32,
    pub portalgun: Option<Portalgun>,
}

/// The camera of an active point_viewcontrol.
#[derive(Clone, Debug, PartialEq)]
pub struct ViewSnapshot {
    pub entity: i32,
    pub origin: Vec3,
    pub angles: Vec3,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SpSnapshot {
    pub tick: u32,
    pub curtime: f64,
    pub map: String,
    pub player: PlayerSnapshot,
    /// `None` is the player's own eyes.
    pub view: Option<ViewSnapshot>,
    pub entities: Vec<EntitySnapshot>,
    pub portals: Vec<PortalState>,
    pub soundscape: String,
}

impl SpWorld {
    pub fn snapshot(&self) -> SpSnapshot {
        let drawn = |e: &_| {
            let ent = &self[*e];
            *e != self.world_entity
                && *e != self.player
                && (!ent.model.is_empty() || ent.bsp_model > 0 || ent.extra.is_some())
        };
        let entities = self.live().filter(drawn).map(|e| {
            let ent = &self[e];
            let off = ent.bsp_model > 0
                && ent.classname == "func_brush"
                && matches!(&ent.kind, Kind::Brush(b) if matches!(b.class, BrushClass::Func { disabled: true }));
            EntitySnapshot {
                id: e.id,
                classname: ent.classname.clone(),
                targetname: ent.targetname().into(),
                model: ent.model.clone(),
                bsp_model: ent.bsp_model,
                origin: ent.origin,
                angles: ent.angles,
                skin: ent.skin,
                body: ent.body,
                effects: ent.effects,
                render_mode: ent.render_mode,
                render_alpha: ent.render_alpha,
                render_color: ent.render_color,
                parent: ent.parent,
                visible: ent.effects & EF_NODRAW == 0 && !off && ent.visual_on,
                anim: ent.anim.as_ref().map(|a| AnimSnapshot {
                    sequence: a.sequence.clone(),
                    start_time: a.start_time,
                    rate: a.rate,
                    looped: a.looped,
                    cycle: self.anim_cycle(e),
                }),
                extra: ent.extra.clone(),
            }
        });
        let p = self.p();
        SpSnapshot {
            tick: self.tick_count,
            curtime: self.curtime,
            map: self.map_name.clone(),
            player: PlayerSnapshot {
                origin: self[self.player].origin,
                velocity: p.mv.velocity,
                eye_angles: p.eye_angles,
                view_offset_z: p.mv.view_offset_z,
                punch_angle: p.mv.punch_angle,
                ducked: p.mv.ducked,
                on_ground: p.on_ground(),
                health: self[self.player].health,
                armor: p.armor,
                has_suit: p.has_suit,
                suit_power: p.suit_power,
                sprinting: p.sprinting,
                flashlight: p.flashlight,
                dead: p.dead,
                held: p.held.map_or(NO_ENTITY, |h| h.id),
                portalgun: p.portalgun,
            },
            view: self.view_control.map(|v| ViewSnapshot {
                entity: v.id,
                origin: self[v].origin,
                angles: self[v].angles,
            }),
            entities: entities.collect(),
            portals: self.portal_states(),
            soundscape: self.soundscape.clone(),
        }
    }
}
