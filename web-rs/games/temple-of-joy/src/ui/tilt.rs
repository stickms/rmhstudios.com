//! "Turn with the phone": the sums of `lib/device-attitude.ts` that the globes use, and the switch of
//! `useDeviceAttitude`. The sensor is heard in `web`.

use std::f64::consts::{FRAC_1_SQRT_2, PI};

const DEG: f64 = PI / 180.0;
/// Site-wide: a grant made anywhere counts everywhere.
pub const CONSENT_KEY: &str = "rmh-motion-ok";
const GAIN: f64 = 0.85;
const YAW_LIMIT: f64 = 52.0;
const PITCH_LIMIT: f64 = 34.0;
const SMOOTHING: f64 = 0.18;
const WATCHDOG_MS: f64 = 2_500.0;

type Quat = [f64; 4];
const IDENTITY: Quat = [0.0, 0.0, 0.0, 1.0];

fn multiply([ax, ay, az, aw]: Quat, [bx, by, bz, bw]: Quat) -> Quat {
    [
        ax * bw + aw * bx + ay * bz - az * by,
        ay * bw + aw * by + az * bx - ax * bz,
        az * bw + aw * bz + ax * by - ay * bx,
        aw * bw - ax * bx - ay * by - az * bz,
    ]
}

fn normalize(q: Quat) -> Quat {
    let len = (q.iter().map(|v| v * v).sum::<f64>()).sqrt();
    if len == 0.0 { IDENTITY } else { q.map(|v| v / len) }
}

fn about(x: f64, y: f64, z: f64, angle: f64) -> Quat {
    let s = (angle / 2.0).sin();
    [x * s, y * s, z * s, (angle / 2.0).cos()]
}

/// `deviceQuaternion`.
fn device(alpha: f64, beta: f64, gamma: f64, screen: f64) -> Quat {
    let (x, y, z) = (beta * DEG / 2.0, alpha * DEG / 2.0, -gamma * DEG / 2.0);
    let (c1, s1, c2, s2, c3, s3) = (x.cos(), x.sin(), y.cos(), y.sin(), z.cos(), z.sin());
    let euler = [
        s1 * c2 * c3 + c1 * s2 * s3,
        c1 * s2 * c3 - s1 * c2 * s3,
        c1 * c2 * s3 - s1 * s2 * c3,
        c1 * c2 * c3 + s1 * s2 * s3,
    ];
    let screened = multiply(euler, [-FRAC_1_SQRT_2, 0.0, 0.0, FRAC_1_SQRT_2]);
    multiply(screened, about(0.0, 0.0, 1.0, -screen * DEG))
}

/// Where it points: how far round from "forward", and how far above the horizon.
fn pointing([x, y, z, w]: Quat) -> (f64, f64) {
    // The rotation of (0, 0, −1).
    let f = [-2.0 * (x * z + w * y), -2.0 * (y * z - w * x), -1.0 + 2.0 * (x * x + y * y)];
    let heading = if f[0].abs() < 1e-9 && f[2].abs() < 1e-9 { 0.0 } else { (-f[0]).atan2(-f[2]) };
    (heading, f[1].clamp(-1.0, 1.0).asin())
}

/// `orbitRotation`.
fn orbit(now: Quat, neutral: Quat) -> Quat {
    let ((h, e), (h0, e0)) = (pointing(now), pointing(neutral));
    let turned = h - h0;
    let yaw = (turned - 2.0 * PI * (turned / (2.0 * PI)).round()) * GAIN;
    let pitch = ((e - e0) * GAIN).clamp(-88.0 * DEG, 88.0 * DEG);
    multiply(about(1.0, 0.0, 0.0, -pitch), about(0.0, 1.0, 0.0, -yaw))
}

#[derive(Default)]
pub struct Tilt {
    /// A touch screen with the sensor's event.
    pub capable: bool,
    pub enabled: bool,
    /// When it was switched on, until a sample comes.
    waiting: Option<f64>,
    silent: bool,
    neutral: Option<Quat>,
    screen: f64,
    target: Option<Quat>,
    current: Option<Quat>,
}

impl Tilt {
    /// `gate`: the platform asks before it gives the sensor (iOS).
    pub fn new(capable: bool, gate: bool, consent: Option<&str>, now: f64) -> Self {
        let enabled = if gate { consent == Some("1") } else { consent != Some("0") };
        Self { capable, enabled, waiting: (capable && enabled).then_some(now), ..Self::default() }
    }

    /// Whether the switch is worth showing.
    pub fn offered(&self) -> bool {
        self.capable && !self.silent
    }

    pub fn listening(&self) -> bool {
        self.capable && self.enabled
    }

    pub fn set(&mut self, on: bool, now: f64) {
        self.enabled = on;
        self.silent = false;
        self.waiting = on.then_some(now);
        (self.neutral, self.target, self.current) = (None, None, None);
    }

    /// A sample of `deviceorientation`, with the screen's own turn.
    pub fn sample(&mut self, alpha: f64, beta: f64, gamma: f64, screen: f64) {
        if !self.listening() {
            return;
        }
        // A turned screen: the pose it is in is the front from here on.
        if screen != self.screen {
            (self.screen, self.neutral) = (screen, None);
        }
        let now = device(alpha, beta, gamma, screen);
        let neutral = *self.neutral.get_or_insert(now);
        self.target = Some(orbit(now, neutral));
        (self.waiting, self.silent) = (None, false);
    }

    /// A frame: the lean as (yaw, pitch) in degrees.
    pub fn step(&mut self, now: f64) -> (f64, f64) {
        if self.waiting.is_some_and(|since| now - since >= WATCHDOG_MS) {
            (self.waiting, self.silent) = (None, true);
        }
        let Some(target) = self.target.filter(|_| self.listening()) else { return (0.0, 0.0) };
        let from = self.current.unwrap_or(IDENTITY);
        let dot: f64 = from.iter().zip(&target).map(|(a, b)| a * b).sum();
        let sign = if dot < 0.0 { -1.0 } else { 1.0 };
        let q = normalize([0, 1, 2, 3].map(|i| from[i] + (target[i] * sign - from[i]) * SMOOTHING));
        self.current = Some(q);
        // `tiltAngles`.
        let pitch = 2.0 * q[0].atan2(q[3]) / DEG;
        let yaw = 2.0 * q[1].atan2(q[3]) / DEG;
        (yaw.clamp(-YAW_LIMIT, YAW_LIMIT), pitch.clamp(-PITCH_LIMIT, PITCH_LIMIT))
    }
}
