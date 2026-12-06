//! mjify-core: the solvers, the physics sim and the GIF encoder of MJify, compiled to raw WebAssembly.
//!
//! The exported functions below are the whole ABI (`features/mjify/engine/abi.ts` is the contract). They take
//! pointers into linear memory and handles that are boxed pointers cast to `u32`; `unsafe` lives here and nowhere
//! else except where a module says so. A handle of 0 is "refused" and every function tolerates it.

pub mod consts;
pub mod cost;
pub mod draw;
pub mod gif;
pub mod raster;
pub mod rng;
pub mod sim;
pub mod solver_fast;
pub mod solver_optimal;

use std::alloc::{alloc, dealloc, Layout};
use std::slice;

use consts::*;

pub const ABI_VERSION: u32 = 1;
const ALGORITHM_FAST: u32 = 0;
const ALGORITHM_OPTIMAL: u32 = 1;
const ALIGN: usize = 8;

enum Solver {
    Fast(solver_fast::FastSolver),
    Optimal(solver_optimal::OptimalSolver),
}

/// Box a value and hand out its address. An address that does not fit 32 bits (only possible off wasm) is refused.
fn to_handle<T>(value: T) -> u32 {
    let ptr = Box::into_raw(Box::new(value));
    match u32::try_from(ptr as usize) {
        Ok(h) => h,
        Err(_) => {
            // SAFETY: `ptr` came from `Box::into_raw` just above and was not shared.
            drop(unsafe { Box::from_raw(ptr) });
            0
        }
    }
}

/// SAFETY (caller): `h` is 0 or a live handle of type `T` returned by `to_handle::<T>` and not yet freed.
unsafe fn from_handle<'a, T>(h: u32) -> Option<&'a mut T> {
    if h == 0 {
        None
    } else {
        Some(&mut *(h as usize as *mut T))
    }
}

/// SAFETY (caller): same contract as `from_handle`; the box is consumed.
unsafe fn free_handle<T>(h: u32) {
    if h != 0 {
        drop(Box::from_raw(h as usize as *mut T));
    }
}

fn valid_side(n: u32) -> bool {
    (SIDE_MIN as u32..=SIDE_MAX as u32).contains(&n)
}

fn valid_proximity(p: i32) -> bool {
    (PROXIMITY_MIN..=PROXIMITY_MAX).contains(&p)
}

// ── Memory ───────────────────────────────────────────────────────────────────────────────────────────────────

#[no_mangle]
pub extern "C" fn mj_abi_version() -> u32 {
    ABI_VERSION
}

#[no_mangle]
pub extern "C" fn mj_alloc(size: usize) -> *mut u8 {
    if size == 0 {
        return ALIGN as *mut u8;
    }
    let Ok(layout) = Layout::from_size_align(size, ALIGN) else { std::process::abort() };
    // SAFETY: the layout has a non-zero size.
    let ptr = unsafe { alloc(layout) };
    if ptr.is_null() {
        std::process::abort();
    }
    ptr
}

/// # Safety
/// `ptr` and `size` are a pair returned by / passed to `mj_alloc`, or `size` is 0.
#[no_mangle]
pub unsafe extern "C" fn mj_free(ptr: *mut u8, size: usize) {
    if size == 0 || ptr.is_null() {
        return;
    }
    if let Ok(layout) = Layout::from_size_align(size, ALIGN) {
        dealloc(ptr, layout);
    }
}

// ── Solver ───────────────────────────────────────────────────────────────────────────────────────────────────

/// # Safety
/// `src_rgb` and `tgt_rgb` point at n*n*3 readable bytes, `weights` at n*n.
#[no_mangle]
pub unsafe extern "C" fn solver_new(
    n: u32,
    src_rgb: *const u8,
    tgt_rgb: *const u8,
    weights: *const u8,
    proximity: i32,
    algorithm: u32,
    swaps_per_pixel: u32,
    seed: u32,
) -> u32 {
    if !valid_side(n) || src_rgb.is_null() || tgt_rgb.is_null() || weights.is_null() || !valid_proximity(proximity) {
        return 0;
    }
    let n = n as usize;
    let cells = n * n;
    let (src, tgt, w) = (
        slice::from_raw_parts(src_rgb, cells * 3),
        slice::from_raw_parts(tgt_rgb, cells * 3),
        slice::from_raw_parts(weights, cells),
    );
    match algorithm {
        ALGORITHM_FAST if swaps_per_pixel >= 1 => {
            to_handle(Solver::Fast(solver_fast::FastSolver::new(n, src, tgt, w, proximity, swaps_per_pixel, seed)))
        }
        ALGORITHM_OPTIMAL => to_handle(Solver::Optimal(solver_optimal::OptimalSolver::new(n, src, tgt, w, proximity))),
        _ => 0,
    }
}

/// # Safety
/// `handle` is 0 or a live solver handle.
#[no_mangle]
pub unsafe extern "C" fn solver_step(handle: u32, budget: u32) -> u32 {
    match from_handle::<Solver>(handle) {
        Some(Solver::Fast(s)) => s.step(budget) as u32,
        Some(Solver::Optimal(s)) => s.step(budget) as u32,
        None => 0,
    }
}

/// # Safety
/// `handle` is 0 or a live solver handle.
#[no_mangle]
pub unsafe extern "C" fn solver_progress(handle: u32) -> f32 {
    match from_handle::<Solver>(handle) {
        Some(Solver::Fast(s)) => s.progress(),
        Some(Solver::Optimal(s)) => s.progress(),
        None => 0.0,
    }
}

/// # Safety
/// `handle` is 0 or a live solver handle.
#[no_mangle]
pub unsafe extern "C" fn solver_assignments(handle: u32) -> *const u32 {
    match from_handle::<Solver>(handle) {
        Some(Solver::Fast(s)) => s.assignments().as_ptr(),
        Some(Solver::Optimal(s)) => s.assignments().as_ptr(),
        None => std::ptr::null(),
    }
}

/// # Safety
/// `handle` is 0 or a live solver handle; `out_rgb` points at n*n*3 writable bytes.
#[no_mangle]
pub unsafe extern "C" fn solver_preview(handle: u32, out_rgb: *mut u8) {
    if out_rgb.is_null() {
        return;
    }
    match from_handle::<Solver>(handle) {
        Some(Solver::Fast(s)) => s.preview(slice::from_raw_parts_mut(out_rgb, s.cells() * 3)),
        Some(Solver::Optimal(s)) => s.preview(slice::from_raw_parts_mut(out_rgb, s.cells() * 3)),
        None => {}
    }
}

/// # Safety
/// `handle` is 0 or a live solver handle.
#[no_mangle]
pub unsafe extern "C" fn solver_total_cost(handle: u32) -> f64 {
    match from_handle::<Solver>(handle) {
        Some(Solver::Fast(s)) => s.total_cost(),
        Some(Solver::Optimal(s)) => s.total_cost(),
        None => 0.0,
    }
}

/// # Safety
/// `handle` is 0 or a live solver handle that is not used afterwards.
#[no_mangle]
pub unsafe extern "C" fn solver_free(handle: u32) {
    free_handle::<Solver>(handle);
}

// ── Drawing solver ───────────────────────────────────────────────────────────────────────────────────────────

/// # Safety
/// `tgt_rgb` points at 128*128*3 readable bytes, `weights` at 128*128.
#[no_mangle]
pub unsafe extern "C" fn draw_new(tgt_rgb: *const u8, weights: *const u8, proximity: i32, seed: u32) -> u32 {
    if tgt_rgb.is_null() || weights.is_null() || !valid_proximity(proximity) {
        return 0;
    }
    let cells = DRAW_SIDE * DRAW_SIDE;
    to_handle(draw::DrawSolver::new(
        slice::from_raw_parts(tgt_rgb, cells * 3),
        slice::from_raw_parts(weights, cells),
        proximity,
        seed,
    ))
}

/// # Safety
/// `handle` is 0 or a live drawing-solver handle; `colors_rgb` points at 128*128*3 readable bytes and `stroke_ids`
/// at 128*128 aligned u32.
#[no_mangle]
pub unsafe extern "C" fn draw_step(handle: u32, colors_rgb: *const u8, stroke_ids: *const u32) -> u32 {
    if colors_rgb.is_null() || stroke_ids.is_null() {
        return 0;
    }
    let cells = DRAW_SIDE * DRAW_SIDE;
    match from_handle::<draw::DrawSolver>(handle) {
        Some(d) => d.step(slice::from_raw_parts(colors_rgb, cells * 3), slice::from_raw_parts(stroke_ids, cells)),
        None => 0,
    }
}

/// # Safety
/// `handle` is 0 or a live drawing-solver handle.
#[no_mangle]
pub unsafe extern "C" fn draw_assignments(handle: u32) -> *const u32 {
    match from_handle::<draw::DrawSolver>(handle) {
        Some(d) => d.assignments().as_ptr(),
        None => std::ptr::null(),
    }
}

/// # Safety
/// `handle` is 0 or a live drawing-solver handle that is not used afterwards.
#[no_mangle]
pub unsafe extern "C" fn draw_free(handle: u32) {
    free_handle::<draw::DrawSolver>(handle);
}

// ── Physics sim ──────────────────────────────────────────────────────────────────────────────────────────────

#[no_mangle]
pub extern "C" fn sim_new(n: u32, space: f32) -> u32 {
    if !valid_side(n) || !space.is_finite() || space <= 0.0 {
        return 0;
    }
    to_handle(sim::Sim::new(n as usize, space))
}

/// # Safety
/// `handle` is 0 or a live sim handle.
#[no_mangle]
pub unsafe extern "C" fn sim_positions(handle: u32) -> *const f32 {
    match from_handle::<sim::Sim>(handle) {
        Some(s) => s.positions().as_ptr(),
        None => std::ptr::null(),
    }
}

/// # Safety
/// `handle` is 0 or a live sim handle; `assignments` points at n*n aligned u32.
#[no_mangle]
pub unsafe extern "C" fn sim_set_assignments(handle: u32, assignments: *const u32) {
    if assignments.is_null() {
        return;
    }
    if let Some(s) = from_handle::<sim::Sim>(handle) {
        s.set_assignments(slice::from_raw_parts(assignments, s.cells()));
    }
}

/// # Safety
/// `handle` is 0 or a live sim handle.
#[no_mangle]
pub unsafe extern "C" fn sim_set_dst_force(handle: u32, dst_force: f32) {
    if let Some(s) = from_handle::<sim::Sim>(handle) {
        s.set_dst_force(dst_force);
    }
}

/// # Safety
/// `handle` is 0 or a live sim handle.
#[no_mangle]
pub unsafe extern "C" fn sim_prepare_play(handle: u32, reverse: u32) {
    if let Some(s) = from_handle::<sim::Sim>(handle) {
        s.prepare_play(reverse != 0);
    }
}

/// # Safety
/// `handle` is 0 or a live sim handle.
#[no_mangle]
pub unsafe extern "C" fn sim_step(handle: u32, steps: u32) -> f32 {
    from_handle::<sim::Sim>(handle).map_or(0.0, |s| s.step(steps))
}

/// # Safety
/// `handle` is 0 or a live sim handle.
#[no_mangle]
pub unsafe extern "C" fn sim_return_step(handle: u32, k: f32) -> f32 {
    from_handle::<sim::Sim>(handle).map_or(0.0, |s| s.return_step(k))
}

/// # Safety
/// `handle` is 0 or a live sim handle.
#[no_mangle]
pub unsafe extern "C" fn sim_progress(handle: u32) -> f32 {
    from_handle::<sim::Sim>(handle).map_or(0.0, |s| s.progress())
}

/// # Safety
/// `handle` is 0 or a live sim handle.
#[no_mangle]
pub unsafe extern "C" fn sim_paint(handle: u32, index: u32, dst_force: f32, stroke_id: u32) {
    if let Some(s) = from_handle::<sim::Sim>(handle) {
        s.paint(index as usize, dst_force, stroke_id);
    }
}

/// # Safety
/// `handle` is 0 or a live sim handle that is not used afterwards.
#[no_mangle]
pub unsafe extern "C" fn sim_free(handle: u32) {
    free_handle::<sim::Sim>(handle);
}

// ── GIF export ───────────────────────────────────────────────────────────────────────────────────────────────

/// # Safety
/// `src_rgb` points at n*n*3 readable bytes, `assignments` at n*n aligned u32.
#[no_mangle]
pub unsafe extern "C" fn gif_new(n: u32, src_rgb: *const u8, assignments: *const u32, reverse: u32) -> u32 {
    if !valid_side(n) || src_rgb.is_null() || assignments.is_null() {
        return 0;
    }
    let cells = (n * n) as usize;
    match gif::GifExport::new(
        n as usize,
        slice::from_raw_parts(src_rgb, cells * 3),
        slice::from_raw_parts(assignments, cells),
        reverse != 0,
    ) {
        Some(g) => to_handle(g),
        None => 0,
    }
}

/// # Safety
/// `handle` is 0 or a live GIF handle.
#[no_mangle]
pub unsafe extern "C" fn gif_step(handle: u32, frames: u32) -> u32 {
    from_handle::<gif::GifExport>(handle).map_or(0, |g| g.step(frames) as u32)
}

/// # Safety
/// `handle` is 0 or a live GIF handle.
#[no_mangle]
pub unsafe extern "C" fn gif_frames(handle: u32) -> u32 {
    from_handle::<gif::GifExport>(handle).map_or(0, |g| g.frames())
}

/// # Safety
/// `handle` is 0 or a live GIF handle.
#[no_mangle]
pub unsafe extern "C" fn gif_bytes(handle: u32) -> *const u8 {
    from_handle::<gif::GifExport>(handle).map_or(std::ptr::null(), |g| g.bytes().as_ptr())
}

/// # Safety
/// `handle` is 0 or a live GIF handle.
#[no_mangle]
pub unsafe extern "C" fn gif_len(handle: u32) -> u32 {
    from_handle::<gif::GifExport>(handle).map_or(0, |g| g.bytes().len() as u32)
}

/// # Safety
/// `handle` is 0 or a live GIF handle that is not used afterwards.
#[no_mangle]
pub unsafe extern "C" fn gif_free(handle: u32) {
    free_handle::<gif::GifExport>(handle);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_and_empty_alloc() {
        assert_eq!(mj_abi_version(), 1);
        let p = mj_alloc(0);
        assert!(!p.is_null());
        unsafe { mj_free(p, 0) };
    }

    #[test]
    fn alloc_is_aligned_and_writable() {
        let p = mj_alloc(100);
        assert_eq!(p as usize % ALIGN, 0);
        unsafe {
            p.write_bytes(7, 100);
            mj_free(p, 100);
        }
    }

    #[test]
    fn null_handles_are_tolerated() {
        unsafe {
            assert_eq!(solver_step(0, 5), 0);
            assert_eq!(solver_progress(0), 0.0);
            assert!(solver_assignments(0).is_null());
            solver_preview(0, std::ptr::null_mut());
            assert_eq!(solver_total_cost(0), 0.0);
            solver_free(0);
            assert_eq!(draw_step(0, std::ptr::null(), std::ptr::null()), 0);
            assert!(draw_assignments(0).is_null());
            draw_free(0);
            assert!(sim_positions(0).is_null());
            sim_set_assignments(0, std::ptr::null());
            sim_set_dst_force(0, 1.0);
            sim_prepare_play(0, 1);
            assert_eq!(sim_step(0, 3), 0.0);
            assert_eq!(sim_return_step(0, 0.5), 0.0);
            assert_eq!(sim_progress(0), 0.0);
            sim_paint(0, 1, 1.0, 1);
            sim_free(0);
            assert_eq!(gif_step(0, 4), 0);
            assert_eq!(gif_frames(0), 0);
            assert!(gif_bytes(0).is_null());
            assert_eq!(gif_len(0), 0);
            gif_free(0);
        }
    }

    #[test]
    fn constructors_refuse_invalid_input() {
        let buf = [0u8; 3];
        let ptr = buf.as_ptr();
        unsafe {
            assert_eq!(solver_new(63, ptr, ptr, ptr, 13, 0, 1, 1), 0);
            assert_eq!(solver_new(257, ptr, ptr, ptr, 13, 0, 1, 1), 0);
            assert_eq!(solver_new(64, std::ptr::null(), ptr, ptr, 13, 0, 1, 1), 0);
            assert_eq!(solver_new(64, ptr, ptr, ptr, 51, 0, 1, 1), 0);
            assert_eq!(solver_new(64, ptr, ptr, ptr, -1, 0, 1, 1), 0);
            assert_eq!(solver_new(64, ptr, ptr, ptr, 13, 2, 1, 1), 0);
            assert_eq!(solver_new(64, ptr, ptr, ptr, 13, 0, 0, 1), 0);
            assert_eq!(draw_new(std::ptr::null(), ptr, 13, 1), 0);
            assert_eq!(gif_new(63, ptr, std::ptr::null(), 0), 0);
            assert_eq!(gif_new(64, std::ptr::null(), std::ptr::null(), 0), 0);
        }
        assert_eq!(sim_new(63, 1024.0), 0);
        assert_eq!(sim_new(257, 1024.0), 0);
        assert_eq!(sim_new(128, 0.0), 0);
        assert_eq!(sim_new(128, f32::NAN), 0);
    }
}
