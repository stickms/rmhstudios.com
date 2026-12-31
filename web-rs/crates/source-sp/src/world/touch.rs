//! The touch volumes of `world/sp-world.ts` (PhysicsTouchTriggers): triggers, and the portal gun on the floor.

use super::SpWorld;
use crate::entities::base::{Ent, Kind};
use crate::entities::triggers;
use crate::portal::entities::touch_gun;
use source_formats::math::Vec3;
use std::collections::HashMap;

#[derive(Default)]
pub(super) struct Touches {
    volumes: Vec<Ent>,
    /// Who is inside each volume.
    links: HashMap<Ent, Vec<Ent>>,
    passing: bool,
    /// Volumes that went during a pass.
    gone: Vec<Ent>,
}

impl SpWorld {
    pub(crate) fn register_trigger(&mut self, t: Ent) {
        if !self.touch.volumes.contains(&t) {
            self.touch.volumes.push(t);
        }
    }

    pub(crate) fn unregister_trigger(&mut self, t: Ent) {
        self.end_all_touches(t);
        self.touch.links.remove(&t);
        if self.touch.passing {
            self.touch.gone.push(t);
        } else {
            self.touch.volumes.retain(|&v| v != t);
        }
    }

    pub fn trigger_links(&self, t: Ent) -> &[Ent] {
        self.touch.links.get(&t).map_or(&[], Vec::as_slice)
    }

    pub(crate) fn end_all_touches(&mut self, t: Ent) {
        let links = self.touch.links.get_mut(&t).map(std::mem::take).unwrap_or_default();
        for e in links {
            self.end_touch(t, e);
        }
    }

    pub(crate) fn reset_trigger_touches(&mut self, t: Ent) {
        if let Some(l) = self.touch.links.get_mut(&t) {
            l.clear();
        }
    }

    /// For checkpoints.
    pub(crate) fn touch_state(&self) -> Vec<(Ent, Vec<Ent>)> {
        self.touch.links.iter().map(|(&t, l)| (t, l.clone())).collect()
    }

    pub(crate) fn set_touch_state(&mut self, state: &[(Ent, Vec<Ent>)]) {
        self.touch.links = state.iter().cloned().collect();
    }

    pub(super) fn end_touches_of(&mut self, e: Ent) {
        let mut i = 0;
        while let Some(&t) = self.touch.volumes.get(i) {
            i += 1;
            let Some(links) = self.touch.links.get_mut(&t) else { continue };
            let Some(at) = links.iter().position(|&l| l == e) else { continue };
            links.remove(at);
            if !self[t].removed {
                self.end_touch(t, e);
            }
        }
        if self.touch.links.contains_key(&e) {
            self.unregister_trigger(e);
        }
    }

    fn overlaps(&self, t: Ent, e: Ent) -> bool {
        let ent = &self[e];
        self.volume_touches(t, ent.origin + ent.mins, ent.origin + ent.maxs)
    }

    fn volume_touches(&self, t: Ent, mins: Vec3, maxs: Vec3) -> bool {
        self.box_touches_entity(t, mins, maxs)
    }

    fn wants(&self, t: Ent, e: Ent) -> bool {
        match self[t].kind {
            Kind::Trigger(_) => triggers::wants_toucher(self, t, e),
            _ => self[e].is_player(),
        }
    }

    fn start_touch(&mut self, t: Ent, e: Ent) {
        match self[t].kind {
            Kind::Trigger(_) => triggers::start_touch(self, t, e),
            _ => touch_gun(self, t, e),
        }
    }

    fn end_touch(&mut self, t: Ent, e: Ent) {
        if let Kind::Trigger(_) = self[t].kind {
            triggers::end_touch(self, t, e);
        }
    }

    /// Everyone against every volume.
    pub(super) fn update_touches(&mut self) {
        let mut candidates = Vec::new();
        if self.alive(self.player) {
            candidates.push(self.player);
        }
        candidates.extend(self.live().filter(|&e| self.touch_candidate(e)));
        self.touch.passing = true;
        let count = self.touch.volumes.len();
        for vi in 0..count {
            let Some(&t) = self.touch.volumes.get(vi) else { break };
            if self[t].removed {
                continue;
            }
            let mut i = self.touch.links.entry(t).or_default().len();
            while i > 0 {
                i -= 1;
                let Some(&e) = self.trigger_links(t).get(i) else { continue };
                if self.alive(e) && !self.touch_disabled(t) && self.overlaps(t, e) {
                    continue;
                }
                self.touch.links.entry(t).or_default().remove(i);
                self.end_touch(t, e);
                if self[t].removed {
                    break;
                }
            }
            if self[t].removed || self.touch_disabled(t) {
                continue;
            }
            for &e in &candidates {
                if self[e].removed || e == t || !self.wants(t, e) {
                    continue;
                }
                if !self.trigger_links(t).contains(&e) {
                    if !self.overlaps(t, e) {
                        continue;
                    }
                    self.touch.links.entry(t).or_default().push(e);
                    self.start_touch(t, e);
                    if self[t].removed {
                        break;
                    }
                }
                if let Kind::Trigger(_) = self[t].kind
                    && !self[e].removed
                {
                    triggers::touch(self, t, e);
                }
                if self[t].removed {
                    break;
                }
            }
        }
        self.touch.passing = false;
        for t in std::mem::take(&mut self.touch.gone) {
            self.touch.volumes.retain(|&v| v != t);
        }
    }

    /// One entity against every volume right away, after a teleport.
    pub(super) fn touch_triggers(&mut self, e: Ent) {
        let mut i = 0;
        while let Some(&t) = self.touch.volumes.get(i) {
            i += 1;
            if self[t].removed || self.touch_disabled(t) || !self.wants(t, e) {
                continue;
            }
            self.touch.links.entry(t).or_default();
            if self.trigger_links(t).contains(&e) || !self.overlaps(t, e) {
                continue;
            }
            self.touch.links.entry(t).or_default().push(e);
            self.start_touch(t, e);
        }
    }
}
