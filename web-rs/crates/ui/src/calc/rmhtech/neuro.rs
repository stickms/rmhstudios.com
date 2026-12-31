//! The neuron models of `lib/adaptive-intelligence/neuro.ts` and `neuro-sheet.ts`, step for step.

/// Membrane time constant, rest, reset, threshold, resistance and refractory time of `LIF_DEFAULTS`.
const TAU_M: f64 = 20.0;
const V_REST: f64 = -70.0;
const V_RESET: f64 = -70.0;
const V_TH: f64 = -50.0;
const R: f64 = 40.0;
const T_REF: f64 = 2.0;

#[derive(Default)]
pub struct Trace {
    pub t: Vec<f64>,
    pub v: Vec<f64>,
    pub spikes: Vec<f64>,
}

pub fn lif_rate(current: f64) -> f64 {
    let drive = R * current;
    let a = drive - (V_RESET - V_REST);
    let b = drive - (V_TH - V_REST);
    if b <= 0.0 {
        return 0.0;
    }
    1000.0 / (T_REF + TAU_M * (a / b).ln())
}

pub fn lif_trace(current: f64, total: f64, dt: f64) -> Trace {
    let decay = (-dt / TAU_M).exp();
    let v_inf = V_REST + R * current;
    let mut out = Trace::default();
    let mut v = V_RESET;
    let mut refractory = 0.0;
    let steps = (total / dt).round() as u32;
    for i in 0..=steps {
        let now = f64::from(i) * dt;
        if i % 5 == 0 {
            out.t.push(now);
            out.v.push(v);
        }
        if refractory > 0.0 {
            refractory -= dt;
            v = V_RESET;
            continue;
        }
        v = v_inf + (v - v_inf) * decay;
        if v >= V_TH {
            out.spikes.push(now);
            v = V_RESET;
            refractory = T_REF;
        }
    }
    out
}

/* Hodgkin-Huxley */

pub type Hh = [f64; 4];

struct Rates {
    am: f64,
    bm: f64,
    ah: f64,
    bh: f64,
    an: f64,
    bn: f64,
}

fn alpha_beta(v: f64) -> Rates {
    let am = if (v + 40.0).abs() < 1e-7 { 1.0 } else { (0.1 * (v + 40.0)) / (1.0 - (-(v + 40.0) / 10.0).exp()) };
    let an = if (v + 55.0).abs() < 1e-7 { 0.1 } else { (0.01 * (v + 55.0)) / (1.0 - (-(v + 55.0) / 10.0).exp()) };
    Rates {
        am,
        bm: 4.0 * (-(v + 65.0) / 18.0).exp(),
        ah: 0.07 * (-(v + 65.0) / 20.0).exp(),
        bh: 1.0 / (1.0 + (-(v + 35.0) / 10.0).exp()),
        an,
        bn: 0.125 * (-(v + 65.0) / 80.0).exp(),
    }
}

fn hh_deriv(s: Hh, current: f64) -> Hh {
    let [v, m, h, n] = s;
    let r = alpha_beta(v);
    let i_na = 120.0 * m.powi(3) * h * (v - 50.0);
    let i_k = 36.0 * n.powi(4) * (v - -77.0);
    let i_l = 0.3 * (v - -54.387);
    [current - i_na - i_k - i_l, r.am * (1.0 - m) - r.bm * m, r.ah * (1.0 - h) - r.bh * h, r.an * (1.0 - n) - r.bn * n]
}

fn add(a: Hh, b: Hh, k: f64) -> Hh {
    std::array::from_fn(|j| a[j] + k * b[j])
}

fn hh_rest() -> Hh {
    let v = -65.0;
    let r = alpha_beta(v);
    [v, r.am / (r.am + r.bm), r.ah / (r.ah + r.bh), r.an / (r.an + r.bn)]
}

#[derive(Default)]
pub struct Gates {
    pub t: Vec<f64>,
    pub v: Vec<f64>,
    pub m: Vec<f64>,
    pub h: Vec<f64>,
    pub n: Vec<f64>,
    pub spikes: Vec<f64>,
}

/// RK4, keeping the three gating variables, one sample each 0.1 ms.
pub fn hh_gates(current: f64, total: f64, dt: f64) -> Gates {
    let mut s = hh_rest();
    let steps = (total / dt).round() as u32;
    let every = (0.1 / dt).round().max(1.0) as u32;
    let mut out = Gates::default();
    for i in 0..=steps {
        if i % every == 0 {
            out.t.push(f64::from(i) * dt);
            out.v.push(s[0]);
            out.m.push(s[1]);
            out.h.push(s[2]);
            out.n.push(s[3]);
        }
        let k1 = hh_deriv(s, current);
        let k2 = hh_deriv(add(s, k1, dt / 2.0), current);
        let k3 = hh_deriv(add(s, k2, dt / 2.0), current);
        let k4 = hh_deriv(add(s, k3, dt), current);
        let next: Hh = std::array::from_fn(|j| s[j] + (dt / 6.0) * (k1[j] + 2.0 * k2[j] + 2.0 * k3[j] + k4[j]));
        if s[0] < 0.0 && next[0] >= 0.0 {
            out.spikes.push((f64::from(i) + (0.0 - s[0]) / (next[0] - s[0])) * dt);
        }
        s = next;
    }
    out
}

/* Izhikevich */

/// `a`, `b`, `c`, `d` of `IZHIKEVICH_KINDS`: regular spiking, intrinsic bursting, chattering, fast spiking.
pub const IZHIKEVICH_KINDS: [[f64; 4]; 4] =
    [[0.02, 0.2, -65.0, 8.0], [0.02, 0.2, -55.0, 4.0], [0.02, 0.2, -50.0, 2.0], [0.1, 0.2, -65.0, 2.0]];

/// The trace, and the `(v, u)` path of the phase plane.
pub struct Izhikevich {
    pub trace: Trace,
    pub phase_v: Vec<f64>,
    pub phase_u: Vec<f64>,
}

pub fn izhikevich(kind: [f64; 4], current: f64, total: f64) -> Izhikevich {
    let [a, b, c, d] = kind;
    let mut v = -65.0;
    let mut u = b * v;
    let mut out = Izhikevich { trace: Trace::default(), phase_v: Vec::new(), phase_u: Vec::new() };
    let dt = 0.5;
    for i in 0..=(total / dt) as u32 {
        for _ in 0..2 {
            v += 0.5 * dt * (0.04 * v * v + 5.0 * v + 140.0 - u + current);
        }
        u += dt * a * (b * v - u);
        out.trace.t.push(f64::from(i) * dt);
        if v >= 30.0 {
            out.trace.v.push(30.0);
            out.phase_v.push(30.0);
            out.phase_u.push(u);
            v = c;
            u += d;
        } else {
            out.trace.v.push(v);
        }
        out.phase_v.push(v);
        out.phase_u.push(u);
    }
    out
}

/* two compartments */

pub struct TwoCompartment {
    pub t: Vec<f64>,
    pub soma: Vec<f64>,
    pub dendrite: Vec<f64>,
    pub spikes: Vec<f64>,
}

pub fn two_compartment_rheobase() -> f64 {
    let x = V_TH - V_REST;
    let y = (x * (10.0 + 20.0)) / 20.0;
    10.0 * y + 20.0 * (y - x)
}

pub fn two_compartment_run(current: f64, total: f64) -> TwoCompartment {
    let dt = 0.05;
    let (mut vs, mut vd, mut refractory) = (-70.0, -70.0, 0.0);
    let mut out = TwoCompartment { t: Vec::new(), soma: Vec::new(), dendrite: Vec::new(), spikes: Vec::new() };
    let steps = (total / dt).round() as u32;
    for i in 0..=steps {
        if i % 10 == 0 {
            out.t.push(f64::from(i) * dt);
            out.soma.push(vs);
            out.dendrite.push(vd);
        }
        let d_vd = (-10.0 * (vd - V_REST) + 20.0 * (vs - vd) + current) / 400.0;
        let d_vs = (-10.0 * (vs - V_REST) + 20.0 * (vd - vs)) / 200.0;
        vd += dt * d_vd;
        if refractory > 0.0 {
            refractory -= dt;
            vs = V_RESET;
            continue;
        }
        vs += dt * d_vs;
        if vs >= V_TH {
            out.spikes.push(f64::from(i) * dt);
            vs = V_RESET;
            refractory = T_REF;
        }
    }
    out
}

/* rate model: tau 10, rMax 100, theta 20, width 5, w 0.4 */

pub const RATE_W: f64 = 0.4;

pub fn rate_phi(x: f64) -> f64 {
    100.0 / (1.0 + (-(x - 20.0) / 5.0).exp())
}

/// Each fixed point and whether it is stable.
pub fn rate_fixed_points(h: f64) -> Vec<(f64, bool)> {
    let g = |r: f64| rate_phi(RATE_W * r + h) - r;
    let mut roots = Vec::new();
    let n = 1000;
    let mut prev = g(0.0);
    for i in 1..=n {
        let r1 = (f64::from(i) / f64::from(n)) * 100.0;
        let cur = g(r1);
        if prev * cur < 0.0 || (cur == 0.0 && prev != 0.0) {
            let mut lo = (f64::from(i - 1) / f64::from(n)) * 100.0;
            let mut hi = r1;
            for _ in 0..40 {
                let mid = (lo + hi) / 2.0;
                if g(lo) * g(mid) <= 0.0 {
                    hi = mid;
                } else {
                    lo = mid;
                }
            }
            let r = (lo + hi) / 2.0;
            roots.push((r, (g(r + 0.01) - g(r - 0.01)) / 0.02 < 0.0));
        }
        prev = cur;
    }
    roots
}

pub fn rate_trace(h: f64, r0: f64, total: f64) -> (Vec<f64>, Vec<f64>) {
    let dt = 0.5;
    let mut r = r0;
    let (mut t, mut out) = (Vec::new(), Vec::new());
    for i in 0..=(total / dt) as u32 {
        t.push(f64::from(i) * dt);
        out.push(r);
        r += (dt / 10.0) * (-r + rate_phi(RATE_W * r + h));
    }
    (t, out)
}

/* the miniature Brunel network */

/// `BrunelParams`. [`Brunel::MINI`] is `BRUNEL_MINI`.
#[derive(Clone, Copy)]
pub struct Brunel {
    pub ne: usize,
    pub ni: usize,
    pub ce: usize,
    pub j: f64,
    pub g: f64,
    pub eta: f64,
    pub delay: f64,
    pub dt: f64,
    pub total: f64,
    pub seed: u32,
}

impl Brunel {
    pub const MINI: Self =
        Self { ne: 800, ni: 200, ce: 100, j: 0.5, g: 7.0, eta: 1.0, delay: 1.5, dt: 0.1, total: 300.0, seed: 2000 };
}

pub struct Raster {
    /// Time and neuron.
    pub spikes: Vec<(f64, usize)>,
    pub n: usize,
    pub rate: f64,
    pub cv: f64,
}

/// `mulberry32` of `lib/core/rng.ts`.
pub fn mulberry32(state: &mut u32) -> f64 {
    *state = state.wrapping_add(0x6d2b_79f5);
    let s = *state;
    let mut t = (s ^ (s >> 15)).wrapping_mul(1 | s);
    t = t.wrapping_add((t ^ (t >> 7)).wrapping_mul(61 | t)) ^ t;
    f64::from(t ^ (t >> 14)) / 4_294_967_296.0
}

pub fn brunel_raster(p: Brunel) -> Raster {
    let mut state = p.seed;
    let mut rand = move || mulberry32(&mut state);
    let n = p.ne + p.ni;
    let ci = ((p.ce as f64 / 4.0).round() as usize).max(1);
    let (tau, theta, vr, t_ref) = (20.0, 20.0, 10.0, 2.0);
    let mut targets: Vec<Vec<usize>> = vec![Vec::new(); n];
    for i in 0..n {
        for _ in 0..p.ce {
            targets[(rand() * p.ne as f64) as usize].push(i);
        }
        for _ in 0..ci {
            targets[p.ne + (rand() * p.ni as f64) as usize].push(i);
        }
    }
    let nu_thr = theta / (p.j * p.ce as f64 * tau);
    let ext_per_step = p.eta * nu_thr * p.ce as f64 * p.dt;
    let delay_steps = (p.delay / p.dt).round() as usize;
    let mut ring = vec![vec![0.0f64; n]; delay_steps + 1];
    let mut v: Vec<f64> = (0..n).map(|_| rand() * theta).collect();
    let mut refractory = vec![0u32; n];
    let decay = (-p.dt / tau).exp();
    let steps = (p.total / p.dt).round() as usize;
    let mut spikes = Vec::new();
    let ref_steps = (t_ref / p.dt).round() as u32;
    let limit = (-ext_per_step).exp();
    for step in 0..steps {
        let now = step % ring.len();
        let land = (step + delay_steps) % ring.len();
        for i in 0..n {
            if refractory[i] > 0 {
                refractory[i] -= 1;
                v[i] = vr;
                ring[now][i] = 0.0;
                continue;
            }
            let mut k = 0u32;
            let mut pr = 1.0;
            loop {
                k += 1;
                pr *= rand();
                if pr <= limit {
                    break;
                }
            }
            v[i] = v[i] * decay + ring[now][i] + p.j * f64::from(k - 1);
            ring[now][i] = 0.0;
            if v[i] >= theta {
                v[i] = vr;
                refractory[i] = ref_steps;
                spikes.push((step as f64 * p.dt, i));
                let w = if i >= p.ne { -p.g * p.j } else { p.j };
                for &j in &targets[i] {
                    ring[land][j] += w;
                }
            }
        }
    }
    let half = p.total / 2.0;
    let mut late = 0usize;
    // Each neuron's spike times, in the order the neurons first spiked, as the TypeScript's `Map` keeps them.
    let mut order = Vec::new();
    let mut times: Vec<Vec<f64>> = vec![Vec::new(); n];
    for &(t, i) in spikes.iter().filter(|(t, _)| *t >= half) {
        late += 1;
        if times[i].is_empty() {
            order.push(i);
        }
        times[i].push(t);
    }
    let rate = late as f64 / n as f64 / (half / 1000.0);
    let cvs: Vec<f64> = order
        .iter()
        .filter(|&&i| times[i].len() >= 4)
        .map(|&i| {
            let d: Vec<f64> = times[i].windows(2).map(|w| w[1] - w[0]).collect();
            let mean = d.iter().sum::<f64>() / d.len() as f64;
            (d.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / d.len() as f64).sqrt() / mean
        })
        .collect();
    let cv = if cvs.is_empty() { f64::NAN } else { cvs.iter().sum::<f64>() / cvs.len() as f64 };
    Raster { spikes, n, rate, cv }
}
