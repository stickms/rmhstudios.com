//! One block of the dense step: integrate, snap to rest, compare with the threshold. The WebAssembly build does four
//! neurons at a time; `scalar` is the same thing written plainly, for a short last block and for the native tests.

use crate::brain::REST_EPS;

pub struct Step {
    pub decay_g: f32,
    pub decay_u: f32,
    pub g_to_u: f32,
    pub threshold: f32,
}

/// Returns whether any neuron of the block spiked, and how many are awake.
pub fn block(k: &Step, u: &mut [f32], g: &mut [f32]) -> (bool, usize) {
    #[cfg(target_arch = "wasm32")]
    if u.len() % 4 == 0 {
        // SAFETY: an engine without SIMD would have refused the whole module.
        return unsafe { simd(k, u, g) };
    }
    scalar(k, u, g)
}

fn scalar(k: &Step, u: &mut [f32], g: &mut [f32]) -> (bool, usize) {
    let mut fired = false;
    let mut awake = 0;
    for (u, g) in u.iter_mut().zip(g) {
        let un = *u * k.decay_u + *g * k.g_to_u;
        let gn = *g * k.decay_g;
        if un.abs() < REST_EPS && gn.abs() < REST_EPS {
            *u = 0.0;
            *g = 0.0;
        } else {
            *u = un;
            *g = gn;
            fired |= un > k.threshold;
            awake += 1;
        }
    }
    (fired, awake)
}

#[cfg(target_arch = "wasm32")]
#[target_feature(enable = "simd128")]
unsafe fn simd(k: &Step, u: &mut [f32], g: &mut [f32]) -> (bool, usize) {
    use core::arch::wasm32::*;
    let (decay_u, decay_g, g_to_u) = (f32x4_splat(k.decay_u), f32x4_splat(k.decay_g), f32x4_splat(k.g_to_u));
    let (threshold, eps) = (f32x4_splat(k.threshold), f32x4_splat(REST_EPS));
    let mut fired = u32x4_splat(0);
    let mut asleep = i32x4_splat(0);
    for (u, g) in u.chunks_exact_mut(4).zip(g.chunks_exact_mut(4)) {
        // SAFETY: each chunk is four 32-bit values, and WebAssembly loads need no alignment.
        unsafe {
            let u0 = v128_load(u.as_ptr().cast());
            let g0 = v128_load(g.as_ptr().cast());
            let u1 = f32x4_add(f32x4_mul(u0, decay_u), f32x4_mul(g0, g_to_u));
            let g1 = f32x4_mul(g0, decay_g);
            let rest = v128_and(f32x4_lt(f32x4_abs(u1), eps), f32x4_lt(f32x4_abs(g1), eps));
            v128_store(u.as_mut_ptr().cast(), v128_andnot(u1, rest));
            v128_store(g.as_mut_ptr().cast(), v128_andnot(g1, rest));
            fired = v128_or(fired, f32x4_gt(u1, threshold));
            // a true lane is -1
            asleep = i32x4_sub(asleep, rest);
        }
    }
    let asleep = i32x4_extract_lane::<0>(asleep)
        + i32x4_extract_lane::<1>(asleep)
        + i32x4_extract_lane::<2>(asleep)
        + i32x4_extract_lane::<3>(asleep);
    (v128_any_true(fired), u.len() - asleep as usize)
}
