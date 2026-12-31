//! `level/checkpoint.ts`: the world the player returns to on death, an in-memory copy made by logic_autosave
//! and at the map's start.
//!
//! Every live entity's own state is copied; entities made after the save go on restore, those removed since
//! come back into their slots. Bodies get their pose, velocities, motion and sleep back, and one that was
//! destroyed is made again. What the TypeScript does not put back is not put back here either: whether a brush
//! model is solid, the groups of a body, and the list of slots that may be used again.

use crate::entities::base::{Ent, Entity, Kind};
use crate::entities::{brush, props};
use crate::math::Quat;
use crate::physics::{BodyId, BodyKind};
use crate::portal::math::PortalFrame;
use crate::world::SpWorld;
use source_formats::math::Vec3;
use source_sim::game::io::EventQueue;
use std::collections::BTreeMap;

struct BodyRecord {
    entity: i32,
    origin: Vec3,
    quat: Quat,
    velocity: Vec3,
    angular: Vec3,
    motion: bool,
    sleeping: bool,
}

pub struct Checkpoint {
    entities: Vec<(Ent, Entity)>,
    bodies: Vec<BodyRecord>,
    queue: EventQueue,
    touch: Vec<(Ent, Vec<Ent>)>,
    globals: BTreeMap<String, f64>,
    view_control: Option<Ent>,
    soundscape: String,
}

fn body_record(w: &SpWorld, entity: i32, b: BodyId) -> BodyRecord {
    BodyRecord {
        entity,
        origin: w.physics.origin(b),
        quat: w.physics.quat(b),
        velocity: w.physics.velocity(b),
        angular: w.physics.angular_velocity(b),
        motion: w.physics[b].kind != BodyKind::Dynamic || w.physics.is_motion_enabled(b),
        sleeping: w.physics.is_sleeping(b),
    }
}

/// The saved state over what the entity is now. Its keys stay, and so do outputs that got their first
/// connection since, and the renderer's fields of a plain point that had none.
fn restore_entity(now: &mut Entity, saved: &Entity) {
    let kv = now.core.kv.take();
    let mut outputs = std::mem::take(&mut now.core.outputs);
    let extra = now.extra.take().filter(|_| !now.is_sp && saved.extra.is_none());
    *now = saved.clone();
    now.extra = now.extra.take().or(extra);
    for o in &mut now.core.outputs {
        outputs.retain(|was| !was.name.eq_ignore_ascii_case(&o.name));
    }
    now.core.outputs.append(&mut outputs);
    now.core.kv = kv;
}

impl Checkpoint {
    pub(crate) fn capture(w: &SpWorld) -> Checkpoint {
        let entities = w.entities().into_iter().filter(|&e| e != w.world_entity);
        let bodies = w.bodies_by_entity().iter().filter(|(_, b)| !w.physics[*b].removed);
        Checkpoint {
            entities: entities.map(|e| (e, w[e].clone())).collect(),
            bodies: bodies.map(|&(id, b)| body_record(w, id, b)).collect(),
            queue: w.queue.clone(),
            touch: w.touch_state(),
            globals: w.globals.clone(),
            view_control: w.view_control,
            soundscape: w.soundscape.clone(),
        }
    }

    pub(crate) fn restore(&self, w: &mut SpWorld) {
        if w.p().held.is_some() {
            w.drop_held(false);
        }
        // What was made since goes.
        for e in w.entities() {
            if e != w.world_entity && !w[e].removed && !self.entities.iter().any(|(k, _)| *k == e) {
                w.remove(e);
            }
        }
        // What was removed since comes back into its slot.
        for (e, _) in &self.entities {
            w.put_in_slot(*e);
            if w[*e].removed {
                w[*e].removed = false;
                if w.is_trigger(*e) {
                    w.register_trigger(*e);
                }
                if let Kind::PropPortal(_) = w[*e].kind {
                    w.portals.register(*e);
                }
            }
        }
        for (e, saved) in &self.entities {
            restore_entity(&mut w[*e], saved);
        }
        for &(e, _) in &self.entities {
            if w[e].bsp_model > 0 {
                w.sync_brush_model(e);
            }
            match w[e].kind {
                Kind::Brush(_) => brush::restore_physics(w, e),
                Kind::PropPhysics(_) => props::restore_physics(w, e),
                _ => {}
            }
        }
        for r in &self.bodies {
            let Some(b) = w.body_of(r.entity).filter(|&b| !w.physics[b].removed) else { continue };
            if w.physics[b].kind == BodyKind::Dynamic {
                w.physics.set_motion_enabled(b, r.motion);
            }
            w.physics.set_pose(b, r.origin, Some(r.quat));
            w.physics.set_velocity(b, r.velocity, false);
            w.physics.set_angular_velocity(b, r.angular, false);
            if r.sleeping {
                w.physics.sleep(b);
            } else {
                w.physics.wake(b);
            }
        }
        for &(e, _) in &self.entities {
            let (origin, angles) = (w[e].origin, w[e].angles);
            if let Kind::PropPortal(p) = &mut w[e].kind {
                p.frame = PortalFrame::from_angles(origin, angles);
            }
        }
        w.queue = self.queue.clone();
        w.set_touch_state(&self.touch);
        w.globals.clone_from(&self.globals);
        w.view_control = self.view_control;
        w.soundscape.clone_from(&self.soundscape);
        w.restore_portals();
        let (o, a, v) = (w.p().mv.origin, w.p().eye_angles, w.p().mv.velocity);
        w.place_player(o, Some(a), Some(v));
    }
}
