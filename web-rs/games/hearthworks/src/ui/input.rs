//! A finger or the mouse on the town (`ui/scene/CameraRig.tsx` and `Scene.tsx`): a press that hardly moves uses the
//! tool on a tile, a drag pans the view or lays a road or a zone, two fingers and the wheel zoom.

use kit::{Pointer, Pointing};

use super::Town;
use crate::engine::types::Tile;
use crate::play::city_input::{road_commands, zone_command};
use crate::play::store::{Tool, ViewKind};
use crate::play::tools::interact_at;

/// A press that moves less than this many pixels is a click.
const SLOP: f64 = 6.0;

#[derive(Default)]
pub struct HandsOn {
    /// Fingers that are down, where each last was, and whether it is the left button.
    fingers: Vec<(i32, f64, f64, bool)>,
    apart: f64,
    travelled: f64,
    pressed: Option<(i32, f64, f64)>,
    /// The tile under the pointer.
    pub hover: Option<Tile>,
    /// A road or zone being dragged: where it began and where it is.
    pub stroke: Option<(Tile, Tile)>,
}

impl Town {
    fn pick(&mut self, p: &Pointer) -> Option<Tile> {
        self.scene.look(self.rig.pose());
        self.scene.pick(&self.store, p.x, p.y, p.width, p.height)
    }

    /// The view from above, fully there: only then are tiles pressed.
    fn above(&self) -> bool {
        self.store.view == ViewKind::Iso && self.rig.runtime.progress < 0.01
    }

    fn apart(&self) -> f64 {
        match self.hands_on.fingers[..] {
            [(_, ax, ay, _), (_, bx, by, _)] => crate::engine::math::hypot(ax - bx, ay - by),
            _ => 0.0,
        }
    }

    pub(super) fn on_town(&mut self, p: Pointer) {
        // Dragged, the pointer is still heard here when it has left the town.
        let on = (0.0..=p.width).contains(&p.x) && (0.0..=p.height).contains(&p.y);
        match p.what {
            Pointing::Down => {
                self.hands_on.fingers.retain(|f| f.0 != p.id);
                self.hands_on.fingers.push((p.id, p.x, p.y, p.button == 0));
                self.hands_on.travelled = 0.0;
                if self.hands_on.fingers.len() == 2 {
                    self.hands_on.apart = self.apart();
                }
                if p.button != 0 {
                    return;
                }
                let tile = self.pick(&p);
                let drags = matches!(self.store.tool, Tool::Road | Tool::Zone { .. });
                match tile {
                    Some(tile) if drags && self.above() && self.hands_on.fingers.len() == 1 => {
                        self.hands_on.stroke = Some((tile, tile));
                    }
                    _ => self.hands_on.pressed = Some((p.id, p.x, p.y)),
                }
            }
            Pointing::Move => {
                let tile = if on { self.pick(&p) } else { None };
                self.hands_on.hover = tile;
                if let (Some(stroke), Some(tile)) = (&mut self.hands_on.stroke, tile) {
                    stroke.1 = tile;
                }
                if let Some(at) = self.hands_on.fingers.iter().position(|f| f.0 == p.id) {
                    self.drag(at, &p);
                }
                self.scene.show_aim(&self.store, self.hands_on.hover, self.hands_on.stroke);
            }
            Pointing::Up | Pointing::Cancel => {
                self.hands_on.fingers.retain(|f| f.0 != p.id);
                self.hands_on.apart = 0.0;
                let lifted = p.what == Pointing::Up;
                let pressed = self.hands_on.pressed.take_if(|pressed| pressed.0 == p.id);
                if let Some((from, to)) = self.hands_on.stroke.take() {
                    if lifted {
                        match self.store.tool {
                            Tool::Road => {
                                for command in road_commands(from, to, false) {
                                    self.store.dispatch(command);
                                }
                            }
                            Tool::Zone { zone } => self.store.dispatch(zone_command(zone, from, to)),
                            _ => {}
                        }
                    }
                } else if let Some((_, x, y)) = pressed
                    && lifted
                    && on
                    && p.button == 0
                    && crate::engine::math::hypot(p.x - x, p.y - y) <= SLOP
                    && self.above()
                    && let Some(tile) = self.pick(&p)
                {
                    interact_at(&mut self.store, tile.x, tile.z);
                }
                self.scene.show_aim(&self.store, self.hands_on.hover, self.hands_on.stroke);
            }
            Pointing::Leave => {
                self.hands_on.hover = None;
                self.scene.show_aim(&self.store, None, self.hands_on.stroke);
            }
            Pointing::Wheel => {
                if self.store.view == ViewKind::Iso {
                    self.rig.wheel(p.dy);
                }
            }
        }
    }

    fn drag(&mut self, at: usize, p: &Pointer) {
        let (_, x, y, left) = self.hands_on.fingers[at];
        let (dx, dy) = (p.x - x, p.y - y);
        self.hands_on.fingers[at] = (p.id, p.x, p.y, left);
        self.hands_on.travelled += crate::engine::math::hypot(dx, dy);
        let walking = self.store.view == ViewKind::Third;
        if walking || self.rig.runtime.progress > 0.001 {
            if walking && self.hands_on.travelled > SLOP {
                self.rig.runtime.cam_yaw -= dx * 0.006;
            }
            return;
        }
        let two = self.hands_on.fingers.len() == 2;
        if two {
            let now = self.apart();
            self.rig.pinch(self.hands_on.apart, now);
            self.hands_on.apart = now;
        }
        // A stroke has the one finger or the left button; two fingers and the right button still pan.
        let strokes = matches!(self.store.tool, Tool::Road | Tool::Zone { .. });
        if self.hands_on.travelled < SLOP || (strokes && self.hands_on.fingers.len() == 1 && left) {
            return;
        }
        self.rig.pan(self.store.world.size, dx, dy, p.height, if two { 2 } else { 1 });
    }
}
