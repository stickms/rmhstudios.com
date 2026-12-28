use crate::sweep;

/// |v - V_rest| and |g| below this (mV) are rest, and are set to exactly rest.
pub const REST_EPS: f32 = 1e-3;
/// Sweep every neuron once more than 1 in this many is active, and go back to the list below half of that.
const DENSE_FRACTION: usize = 10;
/// Neurons per block of the sweep; a block with no spike is never scanned one by one.
const BLOCK: usize = 64;
pub const TARGET_BITS: u32 = 18;
const TARGET_MASK: u32 = (1 << TARGET_BITS) - 1;

pub struct Params {
    pub delay_steps: u32,
    pub refractory_steps: u32,
    pub decay_g: f32,
    pub decay_u: f32,
    pub g_to_u: f32,
    pub threshold: f32,
    pub kick: f32,
    pub dt_seconds: f64,
}

#[derive(Default)]
struct Drive {
    neurons: Vec<u32>,
    hz: f64,
}

/// lib/core/rng.ts `mulberry32`, the same sequence for the same seed.
struct Rng(u32);
impl Rng {
    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x6d2b_79f5);
        let s = self.0;
        let mut t = (s ^ (s >> 15)).wrapping_mul(1 | s);
        t = t.wrapping_add((t ^ (t >> 7)).wrapping_mul(61 | t)) ^ t;
        f64::from(t ^ (t >> 14)) / 4_294_967_296.0
    }
}

pub struct Brain {
    n: usize,
    p: Params,
    pub offsets: Vec<u32>,
    pub edges: Vec<u32>,
    pub weights: Vec<f32>,
    /// v - V_rest, mV
    pub u: Vec<f32>,
    /// synaptic term, mV
    pub g: Vec<f32>,
    /// the first step at which the neuron integrates again
    until: Vec<u32>,
    /// the neurons whose `until` is ahead
    refractory: Vec<u32>,
    /// what the sweep hides of them
    frozen: Vec<(f32, f32)>,
    /// neurons that spiked in the last step (room for all of them, so it never moves)
    pub spikes: Vec<u32>,
    no_refractory: Vec<u8>,
    active: Vec<u32>,
    active_count: usize,
    in_active: Vec<u8>,
    dense: bool,
    ring: Vec<Vec<u32>>,
    drives: Vec<Drive>,
    pub noise_hz: f64,
    rng: Rng,
    step: u32,
}

impl Brain {
    pub fn new(n: usize, edges: usize, p: Params, seed: u32) -> Self {
        assert!(n <= 1 << TARGET_BITS);
        Brain {
            n,
            offsets: vec![0; n + 1],
            edges: vec![0; edges],
            weights: vec![0.0; n],
            u: vec![0.0; n],
            g: vec![0.0; n],
            until: vec![0; n],
            refractory: Vec::new(),
            frozen: Vec::new(),
            spikes: vec![0; n],
            no_refractory: vec![0; n],
            active: vec![0; n],
            active_count: 0,
            in_active: vec![0; n],
            dense: false,
            ring: vec![Vec::new(); p.delay_steps as usize],
            drives: Vec::new(),
            noise_hz: 0.0,
            rng: Rng(seed),
            step: 0,
            p,
        }
    }

    pub fn active_neurons(&self) -> usize {
        self.active_count
    }

    pub fn reset(&mut self) {
        self.u.fill(0.0);
        self.g.fill(0.0);
        self.until.fill(0);
        self.refractory.clear();
        self.in_active.fill(0);
        self.active_count = 0;
        self.dense = false;
        self.ring.iter_mut().for_each(Vec::clear);
        self.step = 0;
    }

    pub fn drive_alloc(&mut self, slot: usize, len: usize) -> *mut u32 {
        if self.drives.len() <= slot {
            self.drives.resize_with(slot + 1, Drive::default);
        }
        self.drives[slot].neurons = vec![0; len];
        self.drives[slot].neurons.as_mut_ptr()
    }

    /// Stimulated neurons have no refractory period (the published model's `poi`).
    pub fn drive_set(&mut self, slot: usize, hz: f64) {
        self.drives[slot].hz = hz;
        self.no_refractory.fill(0);
        for drive in self.drives.iter().filter(|d| d.hz > 0.0) {
            for &i in &drive.neurons {
                self.no_refractory[i as usize] = 1;
            }
        }
    }

    pub fn wake(&mut self, i: usize) {
        if !self.dense && self.in_active[i] == 0 {
            self.in_active[i] = 1;
            self.active[self.active_count] = i as u32;
            self.active_count += 1;
        }
    }

    fn kick(&mut self, i: usize) {
        self.u[i] += self.p.kick;
        self.wake(i);
    }

    pub fn advance(&mut self) -> usize {
        self.choose_way();
        self.step_one_way()
    }

    fn step_one_way(&mut self) -> usize {
        self.refractory.retain(|&i| self.until[i as usize] > self.step);
        let ns = if self.dense { self.integrate_all() } else { self.integrate_active() };
        self.deliver();
        self.inputs();
        self.reset_spikes(ns);
        self.step += 1;
        ns
    }

    fn choose_way(&mut self) {
        let line = self.n / DENSE_FRACTION;
        if !self.dense && self.active_count > line {
            self.dense = true;
        } else if self.dense && self.active_count < line / 2 {
            self.dense = false;
            self.active_count = 0;
            for i in 0..self.n {
                let awake = self.u[i] != 0.0 || self.g[i] != 0.0 || self.until[i] > self.step;
                self.in_active[i] = u8::from(awake);
                if awake {
                    self.active[self.active_count] = i as u32;
                    self.active_count += 1;
                }
            }
        }
    }

    /// Integrate and threshold the listed neurons, and drop the ones back at rest.
    fn integrate_active(&mut self) -> usize {
        let Params { decay_g, decay_u, g_to_u, threshold, .. } = self.p;
        let mut ns = 0;
        let mut a = 0;
        while a < self.active_count {
            let i = self.active[a] as usize;
            if self.until[i] > self.step {
                a += 1;
                continue;
            }
            let u = self.u[i] * decay_u + self.g[i] * g_to_u;
            let g = self.g[i] * decay_g;
            if u.abs() < REST_EPS && g.abs() < REST_EPS {
                self.u[i] = 0.0;
                self.g[i] = 0.0;
                self.in_active[i] = 0;
                self.active_count -= 1;
                self.active[a] = self.active[self.active_count];
                continue;
            }
            self.u[i] = u;
            self.g[i] = g;
            if u > threshold {
                self.spikes[ns] = i as u32;
                ns += 1;
            }
            a += 1;
        }
        ns
    }

    /// The same for every neuron, in order. The few refractory ones are hidden from the sweep (at rest) and put back.
    fn integrate_all(&mut self) -> usize {
        let Params { decay_g, decay_u, g_to_u, threshold, .. } = self.p;
        self.frozen.clear();
        for &i in &self.refractory {
            let i = i as usize;
            self.frozen.push((self.u[i], self.g[i]));
            self.u[i] = 0.0;
            self.g[i] = 0.0;
        }
        let k = sweep::Step { decay_g, decay_u, g_to_u, threshold };
        let mut ns = 0;
        let mut awake = self.refractory.len();
        for (b, (us, gs)) in self.u.chunks_mut(BLOCK).zip(self.g.chunks_mut(BLOCK)).enumerate() {
            let (fired, up) = sweep::block(&k, us, gs);
            awake += up;
            if fired {
                for (i, &u) in us.iter().enumerate() {
                    if u > threshold {
                        self.spikes[ns] = (b * BLOCK + i) as u32;
                        ns += 1;
                    }
                }
            }
        }
        for (&i, &(u, g)) in self.refractory.iter().zip(&self.frozen) {
            self.u[i as usize] = u;
            self.g[i as usize] = g;
        }
        self.active_count = awake;
        ns
    }

    /// Add the spikes of `delay` ago to their targets.
    fn deliver(&mut self) {
        let slot = self.step as usize % self.ring.len();
        let list = core::mem::take(&mut self.ring[slot]);
        for &j in &list {
            let j = j as usize;
            let weight = self.weights[j];
            let row = &self.edges[self.offsets[j] as usize..self.offsets[j + 1] as usize];
            if self.dense {
                for &e in row {
                    self.g[(e & TARGET_MASK) as usize] += weight * (e >> TARGET_BITS) as f32;
                }
            } else {
                for &e in row {
                    let t = (e & TARGET_MASK) as usize;
                    self.g[t] += weight * (e >> TARGET_BITS) as f32;
                    if self.in_active[t] == 0 {
                        self.in_active[t] = 1;
                        self.active[self.active_count] = t as u32;
                        self.active_count += 1;
                    }
                }
            }
        }
        self.ring[slot] = list;
    }

    /// This step's Poisson input, and the spontaneous spikes.
    fn inputs(&mut self) {
        let drives = core::mem::take(&mut self.drives);
        for drive in drives.iter().filter(|d| d.hz > 0.0) {
            let chance = drive.hz * self.p.dt_seconds;
            for &i in &drive.neurons {
                if self.rng.next() < chance {
                    self.kick(i as usize);
                }
            }
        }
        self.drives = drives;
        if self.noise_hz > 0.0 {
            // a Poisson count over all neurons (Knuth for small means, normal above)
            let mean = self.n as f64 * self.noise_hz * self.p.dt_seconds;
            let mut k = 0;
            if mean < 30.0 {
                let floor = (-mean).exp();
                let mut product = self.rng.next();
                while product > floor {
                    k += 1;
                    product *= self.rng.next();
                }
            } else {
                let radius = (-2.0 * self.rng.next().max(1e-12).ln()).sqrt();
                let z = radius * (core::f64::consts::TAU * self.rng.next()).cos();
                k = (mean + mean.sqrt() * z).round().max(0.0) as usize;
            }
            for _ in 0..k {
                let i = (self.rng.next() * self.n as f64) as usize;
                self.kick(i);
            }
        }
    }

    /// Reset this step's spikes and queue them for delivery `delay` from now, in the slot just delivered.
    fn reset_spikes(&mut self, ns: usize) {
        let slot = self.step as usize % self.ring.len();
        let out = &mut self.ring[slot];
        out.clear();
        out.extend_from_slice(&self.spikes[..ns]);
        for &i in &self.spikes[..ns] {
            let i = i as usize;
            self.u[i] = 0.0; // V_reset = V_rest in this model
            self.g[i] = 0.0;
            if self.no_refractory[i] == 0 {
                self.until[i] = self.step + self.p.refractory_steps;
                self.refractory.push(i as u32);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const N: usize = 1000;

    /// Every neuron feeds its next 40; one in five inhibits.
    fn network(seed: u32) -> Brain {
        let p = Params {
            delay_steps: 18,
            refractory_steps: 22,
            decay_g: (-0.1f32 / 5.0).exp(),
            decay_u: (-0.1f32 / 20.0).exp(),
            g_to_u: (5.0 / -15.0) * ((-0.1f32 / 5.0).exp() - (-0.1f32 / 20.0).exp()),
            threshold: 7.0,
            kick: 68.75,
            dt_seconds: 1e-4,
        };
        let mut b = Brain::new(N, N * 40, p, seed);
        for i in 0..N {
            b.offsets[i + 1] = (i as u32 + 1) * 40;
            b.weights[i] = if i % 5 == 0 { -0.275 } else { 0.275 };
            for k in 0..40 {
                b.edges[i * 40 + k] = ((i + k + 1) % N) as u32 | ((5 + (k as u32 % 7)) << TARGET_BITS);
            }
        }
        b.noise_hz = 20.0;
        b
    }

    /// `step_one_way` leaves `dense` alone, so one brain lists its neurons throughout and the other sweeps. Rounding differs only by the order of the sums into `g`,
    /// and each spike of one step reaches a target once here, so the two must agree to the last spike for a while.
    #[test]
    fn the_sweep_and_the_list_spike_alike() {
        let (mut list, mut sweep) = (network(7), network(7));
        sweep.dense = true;
        let mut total = 0;
        for _ in 0..2000 {
            let mut spikes = [&mut list, &mut sweep].map(|b| {
                let ns = b.step_one_way();
                b.spikes[..ns].to_vec()
            });
            spikes.iter_mut().for_each(|s| s.sort_unstable());
            assert_eq!(spikes[0], spikes[1]);
            total += spikes[0].len();
        }
        assert!(total > 2000, "a quiet network proves nothing ({total} spikes)");
    }
}
