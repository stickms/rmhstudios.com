//! The camera (`client/view.ts`), after the SDK's CViewRender::SetUpView, C_BasePlayer::CalcView and the observer's
//! views, over Source positions and angles.

use source_formats::math::js::hypot;
use source_formats::math::{QAngle, Vec3, angle_vectors, clamp, vec3, vector_angles};

/// sv_rollangle and sv_rollspeed: no roll.
pub const SV_ROLLANGLE: f64 = 0.0;
pub const SV_ROLLSPEED: f64 = 200.0;
/// SmoothViewOnStairs: units a second to catch up, and the highest step that is smoothed.
pub const STAIR_SMOOTH_SPEED: f64 = 150.0;
pub const STAIR_SMOOTH_MAX: f64 = 18.0;
/// TF_WEAPON_ZOOM_FOV, and the seconds a zoom takes.
pub const TF_WEAPON_ZOOM_FOV: f64 = 20.0;
pub const TF_ZOOM_RATE: f64 = 0.1;
pub const TF_DEATH_ANIMATION_TIME: f64 = 2.0;
pub const SPEC_FREEZE_TIME: f64 = 4.0;
pub const SPEC_FREEZE_TRAVELTIME: f64 = 0.4;
pub const SPEC_FREEZE_DISTANCE: (f64, f64) = (96.0, 200.0);
/// m_flFreezeZOffset.
pub const FREEZE_Z_OFFSET: (f64, f64) = (-30.0, 20.0);
pub const CHASE_CAM_DISTANCE: (f64, f64) = (16.0, 96.0);
/// Units a second that the chasing camera backs away.
pub const CHASE_CAM_GROW: f64 = 48.0;
/// VEC_DEAD_VIEWHEIGHT.z.
pub const DEAD_VIEWHEIGHT: f64 = 14.0;
/// cam_idealdist.
pub const THIRDPERSON_DIST: f64 = 150.0;
/// The freeze cam aims half of it below the eyes.
pub const TF_HULL_HEIGHT: f64 = 82.0;

/// 3x² − 2x³.
pub fn simple_spline(x: f64) -> f64 {
    let s = x * x;
    3.0 * s - 2.0 * s * x
}

/// SimpleSplineRemapValClamped.
pub fn simple_spline_remap_clamped(v: f64, a: f64, b: f64, c: f64, d: f64) -> f64 {
    if a == b {
        return if v >= b { d } else { c };
    }
    c + (d - c) * simple_spline(clamp((v - a) / (b - a), 0.0, 1.0))
}

/// From one angle to another the short way, in degrees.
pub fn angle_between(from: f64, to: f64) -> f64 {
    let d = (to - from) % 360.0;
    if d > 180.0 {
        d - 360.0
    } else if d < -180.0 {
        d + 360.0
    } else {
        d
    }
}

pub fn lerp_angles(a: QAngle, b: QAngle, t: f64) -> QAngle {
    let one = |x: f64, y: f64| x + angle_between(x, y) * t;
    vec3(one(a.x, b.x), one(a.y, b.y), one(a.z, b.z))
}

/// CalcRoll: how far the view leans for walking sideways.
pub fn calc_roll(angles: QAngle, velocity: Vec3, angle: f64, speed: f64) -> f64 {
    let right = angle_vectors(angles).right;
    let side = velocity.x * right.x + velocity.y * right.y + velocity.z * right.z;
    let sign = if side < 0.0 { -1.0 } else { 1.0 };
    let side = side.abs();
    sign * if side < speed { side * angle / speed } else { angle }
}

/// SmoothViewOnStairs: the eye glides over a step.
#[derive(Clone, Copy, Debug, Default)]
pub struct StairSmoother {
    /// The height, and the eye's above it.
    old: Option<(f64, f64)>,
}

impl StairSmoother {
    /// What to add to the eye's height. `on_static_ground`: on something that does not move, for a lift carries the
    /// player itself.
    pub fn update(&mut self, z: f64, view_offset_z: f64, on_static_ground: bool, dt: f64) -> f64 {
        let Some((mut old, offset)) = self.old else {
            self.old = Some((z, view_offset_z));
            return 0.0;
        };
        if on_static_ground && z != old && offset == view_offset_z {
            let step = dt.max(0.0) * STAIR_SMOOTH_SPEED;
            old = if z > old {
                (old + step).min(z).max(z - STAIR_SMOOTH_MAX)
            } else {
                (old - step).max(z).min(z + STAIR_SMOOTH_MAX)
            };
            self.old = Some((old, offset));
            return old - z;
        }
        self.old = Some((z, view_offset_z));
        0.0
    }

    pub fn reset(&mut self) {
        self.old = None;
    }
}

/// C_BasePlayer::GetFOV: SetFOV begins a spline from what is shown now.
#[derive(Clone, Copy, Debug)]
pub struct FovState {
    usual: f64,
    start: f64,
    target: f64,
    since: f64,
    rate: f64,
}

impl FovState {
    pub fn new(usual: f64) -> Self {
        Self { usual, start: usual, target: usual, since: 0.0, rate: 0.0 }
    }

    /// `fov_desired` changed. While zoomed it waits for the zoom's end.
    pub fn set_default(&mut self, fov: f64) {
        let zoomed = self.is_zoomed();
        self.usual = fov;
        if !zoomed {
            (self.start, self.target) = (fov, fov);
        }
    }

    /// 0 goes back to the usual one.
    pub fn set(&mut self, fov: f64, rate: f64, now: f64) {
        let want = if fov > 0.0 { fov } else { self.usual };
        if want != self.target {
            *self = Self { usual: self.usual, start: self.current(now), target: want, since: now, rate };
        }
    }

    pub fn current(&mut self, now: f64) -> f64 {
        if self.rate <= 0.0 || self.start == self.target {
            return self.target;
        }
        let t = (now - self.since) / self.rate;
        if t >= 1.0 {
            self.start = self.target;
            return self.target;
        }
        simple_spline_remap_clamped(t, 0.0, 1.0, self.start, self.target)
    }

    pub fn is_zoomed(&self) -> bool {
        self.target != self.usual
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct FirstPerson {
    pub origin: Vec3,
    pub view_offset_z: f64,
    pub angles: QAngle,
    pub velocity: Vec3,
    pub punch: QAngle,
    pub on_static_ground: bool,
    pub dt: f64,
}

/// CalcPlayerView: where the eye is and where it looks.
pub fn first_person(p: &FirstPerson, stairs: &mut StairSmoother) -> (Vec3, QAngle) {
    let step = stairs.update(p.origin.z, p.view_offset_z, p.on_static_ground, p.dt);
    let roll = calc_roll(p.angles, p.velocity, SV_ROLLANGLE, SV_ROLLSPEED);
    (
        vec3(p.origin.x, p.origin.y, p.origin.z + p.view_offset_z + step),
        vec3(p.angles.x + p.punch.x, p.angles.y + p.punch.y, p.angles.z + roll + p.punch.z),
    )
}

/// How far a camera gets from one point towards another, and the part of the way that is
/// ([`tf2_net::load::camera_trace`]).
pub type WallTrace<'a> = &'a dyn Fn(Vec3, Vec3) -> (Vec3, f64);

fn behind(eye: Vec3, angles: QAngle, distance: f64) -> Vec3 {
    let forward = angle_vectors(angles).forward;
    vec3(eye.x - forward.x * distance, eye.y - forward.y * distance, eye.z - forward.z * distance)
}

pub fn third_person(eye: Vec3, angles: QAngle, trace: WallTrace) -> Vec3 {
    trace(eye, behind(eye, angles, THIRDPERSON_DIST)).0
}

/// CalcChaseCamView: the camera, and the distance it stands at.
pub fn chase_cam(eye: Vec3, angles: QAngle, distance: f64, trace: WallTrace) -> (Vec3, f64) {
    let distance = clamp(distance, CHASE_CAM_DISTANCE.0, CHASE_CAM_DISTANCE.1);
    let (at, fraction) = trace(eye, behind(eye, angles, distance));
    let distance =
        if fraction < 1.0 { hypot(&[eye.x - at.x, eye.y - at.y, eye.z - at.z]) } else { distance };
    (at, distance)
}

/// CalcDeathCamView: from the body, turning to whoever did it. The camera, its angles and its distance.
pub fn death_cam(
    corpse: Vec3,
    death_angles: QAngle,
    killer_eye: Option<Vec3>,
    elapsed: f64,
    distance: f64,
    trace: WallTrace,
) -> (Vec3, QAngle, f64) {
    let origin = vec3(corpse.x, corpse.y, corpse.z + DEAD_VIEWHEIGHT);
    let flat = vec3(death_angles.x, death_angles.y, 0.0);
    let t = clamp(elapsed / TF_DEATH_ANIMATION_TIME, 0.0, 1.0);
    let angles = killer_eye.map_or(flat, |eye| lerp_angles(flat, vector_angles(eye - origin), t));
    let (at, distance) = chase_cam(origin, angles, distance, trace);
    (at, angles, distance)
}

/// Where a freeze cam starts, and what was drawn for it once.
#[derive(Clone, Copy, Debug, Default)]
pub struct Freeze {
    pub start: Vec3,
    pub distance: f64,
    pub z_offset: f64,
}

/// CalcFreezeCamView: from there to a place before the killer.
pub fn freeze_cam(p: &Freeze, target_eye: Vec3, target_alive: bool, elapsed: f64, trace: WallTrace) -> (Vec3, QAngle) {
    let blend = simple_spline(clamp(elapsed / SPEC_FREEZE_TRAVELTIME, 0.0, 1.0));
    let mut aim = target_eye;
    aim.z += if target_alive { -TF_HULL_HEIGHT * 0.5 } else { DEAD_VIEWHEIGHT };
    let (dx, dy) = (aim.x - p.start.x, aim.y - p.start.y);
    let far = hypot(&[dx, dy]);
    let far = if far == 0.0 { 1.0 } else { far };
    let mut at =
        vec3(aim.x - dx / far * p.distance, aim.y - dy / far * p.distance, target_eye.z + p.z_offset);
    let (hit, fraction) = trace(aim, at);
    if fraction < 1.0 {
        // Close by it aims at the eyes, from higher up, so as not to look up at the chin.
        at = hit;
        aim = target_eye;
        at.z += (aim.z - at.z).abs() * 0.85;
        at = trace(aim, at).0;
    }
    let mut angles = vector_angles(aim - at);
    angles.z = 0.0;
    (p.start + (at - p.start) * blend, angles)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ViewMode {
    #[default]
    FirstPerson,
    ThirdPerson,
    DeathCam,
    FreezeCam,
    Chase,
    InEye,
    Roaming,
}

/// Another player.
#[derive(Clone, Copy, Debug)]
pub struct ViewTarget {
    pub id: i32,
    pub eye: Vec3,
    pub angles: QAngle,
    pub alive: bool,
}

pub struct ViewFrame<'a> {
    pub now: f64,
    pub dt: f64,
    pub alive: bool,
    pub spectator: bool,
    pub first: FirstPerson,
    /// Where the player looks.
    pub view_angles: QAngle,
    /// Where a spectator that flies about is.
    pub roam_origin: Vec3,
    pub player: &'a dyn Fn(i32) -> Option<ViewTarget>,
    /// Someone to watch after this one, or before it: -1 for nobody.
    pub pick_target: &'a dyn Fn(i32, bool) -> i32,
    pub fov: f64,
    pub third_person: bool,
    pub trace: WallTrace<'a>,
}

#[derive(Clone, Copy, Debug)]
pub struct ViewResult {
    pub origin: Vec3,
    pub angles: QAngle,
    pub fov: f64,
    pub draw_local_body: bool,
    pub draw_view_model: bool,
}

/// From life to the body, to the killer, to a teammate, until the next spawn; and what a spectator sees.
pub struct ViewController {
    pub mode: ViewMode,
    /// Who is watched, -1 for nobody.
    pub target: i32,
    pub stairs: StairSmoother,
    /// What a spectator has chosen: [`ViewMode::Roaming`], `Chase` or `InEye`.
    pub spectates: ViewMode,
    out: ViewResult,
    death_at: f64,
    killer: i32,
    corpse: Vec3,
    death_angles: QAngle,
    chase_distance: f64,
    freeze_at: f64,
    freeze: Freeze,
    was_alive: bool,
    random: Box<dyn FnMut() -> f64>,
}

impl ViewController {
    pub fn new(random: impl FnMut() -> f64 + 'static) -> Self {
        Self {
            mode: ViewMode::FirstPerson,
            target: -1,
            stairs: StairSmoother::default(),
            spectates: ViewMode::Roaming,
            out: ViewResult {
                origin: Vec3::ZERO,
                angles: Vec3::ZERO,
                fov: 90.0,
                draw_local_body: false,
                draw_view_model: true,
            },
            death_at: 0.0,
            killer: -1,
            corpse: Vec3::ZERO,
            death_angles: Vec3::ZERO,
            chase_distance: CHASE_CAM_DISTANCE.0,
            freeze_at: 0.0,
            freeze: Freeze::default(),
            was_alive: true,
            random: Box::new(random),
        }
    }

    /// The player died. A killer of -1, or the player itself, is nobody to look at.
    pub fn died(&mut self, now: f64, killer: i32, corpse: Vec3, angles: QAngle) {
        (self.death_at, self.killer, self.corpse) = (now, killer, corpse);
        self.death_angles = vec3(angles.x, angles.y, 0.0);
        self.chase_distance = CHASE_CAM_DISTANCE.0;
        self.mode = ViewMode::DeathCam;
        self.was_alive = false;
    }

    /// `spec_mode`.
    pub fn cycle_mode(&mut self) {
        self.spectates = match self.spectates {
            ViewMode::Roaming => ViewMode::Chase,
            ViewMode::Chase => ViewMode::InEye,
            _ => ViewMode::Roaming,
        };
    }

    /// `spec_next`, `spec_prev`.
    pub fn next_target(&mut self, f: &ViewFrame, back: bool) {
        self.target = (f.pick_target)(self.target, back);
    }

    pub fn update(&mut self, f: &ViewFrame) -> ViewResult {
        self.out.fov = f.fov;
        if f.alive {
            if !self.was_alive {
                self.stairs.reset();
            }
            self.was_alive = true;
            self.mode = if f.third_person { ViewMode::ThirdPerson } else { ViewMode::FirstPerson };
            (self.out.origin, self.out.angles) = first_person(&f.first, &mut self.stairs);
            if f.third_person {
                self.out.origin = third_person(self.out.origin, self.out.angles, f.trace);
            }
            (self.out.draw_local_body, self.out.draw_view_model) = (f.third_person, !f.third_person);
            return self.out;
        }
        (self.out.draw_local_body, self.out.draw_view_model) = (true, false);
        if self.was_alive {
            // Nothing said so: another team, a packet that was lost.
            self.died(f.now, -1, f.first.origin, f.view_angles);
        }
        if f.spectator && !matches!(self.mode, ViewMode::DeathCam | ViewMode::FreezeCam) {
            return self.spectate(f);
        }
        match self.mode {
            ViewMode::DeathCam => self.look_at_killer(f),
            ViewMode::FreezeCam => {
                let target = (f.player)(self.target);
                let elapsed = f.now - self.freeze_at;
                if let Some(t) = target {
                    (self.out.origin, self.out.angles) = freeze_cam(&self.freeze, t.eye, t.alive, elapsed, f.trace);
                }
                if target.is_none() || elapsed >= SPEC_FREEZE_TIME {
                    self.mode = ViewMode::Chase;
                    self.target = (f.pick_target)(-1, false);
                }
            }
            _ => self.chase(f),
        }
        self.out
    }

    fn look_at_killer(&mut self, f: &ViewFrame) {
        let elapsed = f.now - self.death_at;
        let killer = (self.killer > 0).then(|| (f.player)(self.killer)).flatten();
        self.chase_distance += f.dt * CHASE_CAM_GROW;
        let eye = killer.map(|k| k.eye);
        (self.out.origin, self.out.angles, self.chase_distance) =
            death_cam(self.corpse, self.death_angles, eye, elapsed, self.chase_distance, f.trace);
        if elapsed < TF_DEATH_ANIMATION_TIME {
            return;
        }
        let Some(killer) = killer else {
            self.mode = ViewMode::Chase;
            self.target = (f.pick_target)(-1, false);
            return;
        };
        self.mode = ViewMode::FreezeCam;
        self.freeze_at = f.now;
        self.target = killer.id;
        let mut between = |(lo, hi): (f64, f64)| lo + (hi - lo) * (self.random)();
        let distance = between(SPEC_FREEZE_DISTANCE);
        let z_offset = between(FREEZE_Z_OFFSET);
        self.freeze = Freeze { start: self.out.origin, distance, z_offset };
    }

    fn spectate(&mut self, f: &ViewFrame) -> ViewResult {
        if self.spectates == ViewMode::Roaming {
            self.mode = ViewMode::Roaming;
            self.out.origin = f.roam_origin;
            self.out.angles = vec3(f.view_angles.x, f.view_angles.y, 0.0);
            return self.out;
        }
        if self.target < 0 || (f.player)(self.target).is_none() {
            self.target = (f.pick_target)(-1, false);
        }
        if self.spectates == ViewMode::InEye
            && let Some(t) = (f.player)(self.target)
        {
            self.mode = ViewMode::InEye;
            self.out.origin = t.eye;
            self.out.angles = vec3(t.angles.x, t.angles.y, 0.0);
            return self.out;
        }
        self.chase(f);
        self.out
    }

    fn chase(&mut self, f: &ViewFrame) {
        self.mode = ViewMode::Chase;
        let mut target = (f.player)(self.target);
        if target.is_none() {
            self.target = (f.pick_target)(-1, false);
            target = (f.player)(self.target);
        }
        self.chase_distance += f.dt * CHASE_CAM_GROW;
        // With nobody to watch it stays over the body.
        let eye = target.map_or(vec3(self.corpse.x, self.corpse.y, self.corpse.z + DEAD_VIEWHEIGHT), |t| t.eye);
        (self.out.origin, self.chase_distance) = chase_cam(eye, f.view_angles, self.chase_distance, f.trace);
        self.out.angles = vec3(f.view_angles.x, f.view_angles.y, 0.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_step_is_glided_over_and_a_lift_is_not() {
        let mut stairs = StairSmoother::default();
        assert_eq!(stairs.update(0.0, 64.0, true, 0.01), 0.0);
        assert_eq!(stairs.update(16.0, 64.0, true, 0.01), -14.5);
        assert_eq!(stairs.update(60.0, 64.0, true, 0.01), -18.0);
        assert_eq!(stairs.update(90.0, 64.0, false, 0.01), 0.0);
    }

    #[test]
    fn a_zoom_takes_its_time() {
        let mut fov = FovState::new(90.0);
        fov.set(20.0, 0.1, 1.0);
        assert_eq!(fov.current(1.0), 90.0);
        assert!((fov.current(1.05) - 55.0).abs() < 1e-9);
        fov.set_default(75.0);
        assert_eq!(fov.current(1.2), 20.0);
        fov.set(0.0, 0.1, 2.0);
        assert_eq!(fov.current(2.2), 75.0);
    }

    #[test]
    fn a_death_is_watched_from_the_body_then_from_the_killer_then_from_a_friend() {
        let killer = ViewTarget { id: 2, eye: vec3(300.0, 0.0, 68.0), angles: Vec3::ZERO, alive: true };
        let mut views = ViewController::new(|| 0.5);
        let mut frame = ViewFrame {
            now: 0.0,
            dt: 0.1,
            alive: true,
            spectator: false,
            first: FirstPerson { view_offset_z: 68.0, ..FirstPerson::default() },
            view_angles: Vec3::ZERO,
            roam_origin: Vec3::ZERO,
            player: &|id| (id == 2 || id == 3).then_some(ViewTarget { id, ..killer }),
            pick_target: &|_, _| 3,
            fov: 90.0,
            third_person: false,
            trace: &|_, to| (to, 1.0),
        };
        assert_eq!(views.update(&frame).origin, vec3(0.0, 0.0, 68.0));
        views.died(0.0, 2, Vec3::ZERO, vec3(0.0, 90.0, 0.0));
        frame.alive = false;
        frame.now = 1.0;
        let seen = views.update(&frame);
        assert!((views.mode, seen.draw_view_model) == (ViewMode::DeathCam, false) && seen.angles.y < 90.0);
        frame.now = 2.0;
        views.update(&frame);
        assert_eq!((views.mode, views.target), (ViewMode::FreezeCam, 2));
        frame.now = 6.0;
        let near = views.update(&frame).origin;
        assert!((near.x - (300.0 - 148.0)).abs() < 1e-9 && (near.z - 63.0).abs() < 1e-9);
        assert_eq!((views.mode, views.target), (ViewMode::Chase, 3));
    }
}
