//! A frame of the walking and the camera, and the drags that move the view from above (`ui/scene/CameraRig.tsx` and the
//! height in `ui/scene/Avatar.tsx`).

use std::f64::consts::{FRAC_1_SQRT_2, PI};

use super::avatar::step_avatar;
use super::camera::{ISO_FOV, ISO_FROM, Pose, blend, ease, iso_pose, length, step_view_progress, third_pose};
use super::runtime::{Runtime, camera_relative_move};
use super::store::{Store, ViewKind, me};
use crate::engine::nav::tile_top;
use crate::engine::types::Command;

const MIN_DISTANCE: f64 = 40.0;
const MAX_DISTANCE: f64 = 330.0;
/// How far the world is told where its player is, apart.
const MOVE_SYNC_MS: f64 = 100.0;

/// The keys that walk, held.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Keys {
    pub forward: bool,
    pub back: bool,
    pub left: bool,
    pub right: bool,
    pub turn_left: bool,
    pub turn_right: bool,
    pub run: bool,
}

impl Keys {
    /// From the places on the keyboard (`KeyboardEvent.code`).
    pub fn held(holds: impl Fn(&str) -> bool) -> Self {
        Self {
            forward: holds("KeyW") || holds("ArrowUp"),
            back: holds("KeyS") || holds("ArrowDown"),
            left: holds("KeyA") || holds("ArrowLeft"),
            right: holds("KeyD") || holds("ArrowRight"),
            turn_left: holds("KeyQ"),
            turn_right: holds("KeyE"),
            run: holds("ShiftLeft") || holds("ShiftRight"),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Rig {
    pub runtime: Runtime,
    sync: f64,
    /// `Store::worlds` of the town the runtime stands in.
    world: u64,
}

fn middle(store: &Store) -> Runtime {
    let mid = (store.world.size / 2) as f64;
    Runtime::new(mid, mid)
}

impl Rig {
    pub fn new(store: &Store) -> Self {
        Self { runtime: middle(store), sync: 0.0, world: store.worlds }
    }

    /// Moves what moves by itself on by `dt_ms`, and says where the camera is.
    pub fn frame(&mut self, store: &mut Store, keys: Keys, dt_ms: f64) -> Pose {
        let dt_ms = dt_ms.min(100.0);
        // Another town: back to its middle.
        if self.world != store.worlds {
            self.world = store.worlds;
            let iso_distance = self.runtime.iso_distance;
            self.runtime = Runtime { iso_distance, ..middle(store) };
        }
        let rt = &mut self.runtime;
        let axis = |plus: bool, minus: bool| f64::from(i8::from(plus) - i8::from(minus));
        let forward = (axis(keys.forward, keys.back) + rt.input.forward).clamp(-1.0, 1.0);
        let right = (axis(keys.right, keys.left) + rt.input.right).clamp(-1.0, 1.0);
        if keys.turn_left {
            rt.cam_yaw += 1.8 * (dt_ms / 1000.0);
        }
        if keys.turn_right {
            rt.cam_yaw -= 1.8 * (dt_ms / 1000.0);
        }
        let most = (store.world.size - 1) as f64;
        // Back above, the camera comes down where the walking ended.
        if rt.last_view != store.view {
            if store.view == ViewKind::Iso {
                rt.iso_center = (rt.avatar.x.clamp(0.0, most), rt.avatar.z.clamp(0.0, most));
            }
            rt.last_view = store.view;
        }
        rt.progress = step_view_progress(rt.progress, store.view, dt_ms);
        let walking = store.view == ViewKind::Third;
        let intent = if walking { camera_relative_move(forward, right, rt.cam_yaw) } else { (0.0, 0.0) };
        let run = keys.run || rt.input.run;
        if walking || rt.avatar.speed > 0.001 {
            rt.avatar = step_avatar(&store.world, rt.avatar, intent, run, dt_ms);
        }
        self.sync += dt_ms;
        if self.sync >= MOVE_SYNC_MS && walking && rt.avatar.speed > 0.05 {
            self.sync = 0.0;
            store.dispatch(Command::Move { player_id: me(), x: rt.avatar.x, z: rt.avatar.z });
        }
        let ground = tile_top(&store.world, rt.avatar.x, rt.avatar.z);
        rt.avatar_y += (ground - rt.avatar_y) * (1.0 - libm::exp(-16.0 * (dt_ms / 1000.0)));
        self.pose()
    }

    pub fn pose(&self) -> Pose {
        let rt = &self.runtime;
        blend(
            iso_pose(rt.iso_center, rt.iso_distance),
            third_pose(rt.avatar.x, rt.avatar.z, rt.cam_yaw, rt.avatar_y),
            ease(rt.progress),
        )
    }

    /// A drag of the view from above by so many CSS pixels of a canvas `height` high; `fingers` is 1 or 2.
    pub fn pan(&mut self, size: i64, dx: f64, dy: f64, height: f64, fingers: u8) {
        let rt = &mut self.runtime;
        let unit = (2.0 * rt.iso_distance * libm::tan((ISO_FOV * PI) / 360.0)) / height;
        let k = 1.0 / (ISO_FROM[1] / length(ISO_FROM));
        let n = if fingers == 2 { 0.5 } else { 1.0 };
        let right = [FRAC_1_SQRT_2, -FRAC_1_SQRT_2];
        let forward = [-FRAC_1_SQRT_2, -FRAC_1_SQRT_2];
        let most = (size - 1) as f64;
        rt.iso_center.0 = (rt.iso_center.0 - (right[0] * dx - forward[0] * dy * k) * unit * n).clamp(0.0, most);
        rt.iso_center.1 = (rt.iso_center.1 - (right[1] * dx - forward[1] * dy * k) * unit * n).clamp(0.0, most);
    }

    /// Two fingers that were `before` apart and are `now` apart.
    pub fn pinch(&mut self, before: f64, now: f64) {
        if before > 0.0 {
            self.zoom_by(before / now);
        }
    }

    pub fn wheel(&mut self, delta_y: f64) {
        self.zoom_by(libm::exp(delta_y * 0.0012));
    }

    fn zoom_by(&mut self, factor: f64) {
        let rt = &mut self.runtime;
        rt.iso_distance = (rt.iso_distance * factor).clamp(MIN_DISTANCE, MAX_DISTANCE);
    }
}
