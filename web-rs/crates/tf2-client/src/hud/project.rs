//! Points of the world on the screen, as `GetVectorInHudSpace` puts a panel over something.

use source_formats::math::{Basis, QAngle, Vec3, angle_vectors, js};

use super::state::{Place, Spot};

#[derive(Clone, Copy, Debug)]
pub struct Lens {
    pub eye: Vec3,
    pub angles: QAngle,
    /// Up and down, in degrees.
    pub fov: f64,
    /// Width to height.
    pub aspect: f64,
}

impl Lens {
    /// Shares of the screen across and down, which are outside 0 to 1 for a point off it. None is behind the eye.
    pub fn spot(&self, at: Vec3) -> Option<Spot> {
        let Basis { forward, right, up } = angle_vectors(self.angles);
        let to = Vec3 { x: at.x - self.eye.x, y: at.y - self.eye.y, z: at.z - self.eye.z };
        let along = |way: Vec3| to.x * way.x + to.y * way.y + to.z * way.z;
        let depth = along(forward);
        if depth <= 1.0 {
            return None;
        }
        let half = js::tan(self.fov * std::f64::consts::PI / 360.0) * depth;
        Some(Spot { x: 0.5 + along(right) / (2.0 * half * self.aspect), y: 0.5 - along(up) / (2.0 * half) })
    }
}

/// How long a call for a Medic shows (`AddMedicCaller`).
pub const CALL_SECONDS: f64 = 5.0;

/// Where the number of a hit starts: over the one who was hit, and higher when he is further off.
pub fn number_origin(victim: Vec3, me: Vec3) -> Place {
    let [x, y, z] = [victim.x - me.x, victim.y - me.y, victim.z - me.z];
    let far = x * x + y * y + z * z;
    let up = (1.0 + 15.0 * js::min(1.0, far / 40000.0)).trunc();
    Place { x: victim.x, y: victim.y, z: victim.z + 82.0 + up }
}

/// Degrees to the right of straight ahead (`CTFArrowPanel::GetAngleRotation`), in steps of three.
pub fn bearing(view: super::View, x: f64, y: f64) -> f64 {
    let at = js::atan2(y - view.origin.y, x - view.origin.x) * 180.0 / std::f64::consts::PI;
    let turn = ((view.yaw - at) % 360.0 + 540.0) % 360.0;
    js::round((turn - 180.0) / 3.0) * 3.0
}
