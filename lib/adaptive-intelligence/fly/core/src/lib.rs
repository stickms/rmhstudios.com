//! The fly brain's inner loop: the whole-brain leaky integrate-and-fire network of ../lif.ts, compiled to WebAssembly
//! (`pnpm fly:wasm`). lif.ts owns the model's constants and explains the schedule; this file steps it.
//!
//! A neuron at rest costs nothing while the network is quiet: the active neurons are kept in a list and only those are
//! integrated. Once more than one neuron in `DENSE_FRACTION` is active the list costs more than it saves, so the step
//! sweeps every neuron in order instead, four at a time with SIMD (sweep.rs). Both ways do the same arithmetic.
//!
//! One brain per instance, so there are no handles: JavaScript makes a new instance for a new brain.

mod brain;
mod sweep;

use brain::{Brain, Params};
use core::cell::UnsafeCell;

struct Slot(UnsafeCell<Option<Brain>>);
// SAFETY: a WebAssembly instance without shared memory has one thread.
unsafe impl Sync for Slot {}
static BRAIN: Slot = Slot(UnsafeCell::new(None));

fn brain() -> &'static mut Brain {
    // SAFETY: single-threaded, and no export calls another while it holds the reference.
    unsafe { (*BRAIN.0.get()).as_mut().expect("fly_new first") }
}

#[no_mangle]
pub extern "C" fn fly_abi_version() -> u32 {
    1
}

/// Make the brain. JavaScript then fills `fly_offsets` (n + 1), `fly_edges` (`target | synapses << 18`) and
/// `fly_weights` (mV per synapse, signed, one per presynaptic neuron) before the first step.
#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub extern "C" fn fly_new(
    neurons: u32,
    edges: u32,
    delay_steps: u32,
    refractory_steps: u32,
    decay_g: f32,
    decay_u: f32,
    g_to_u: f32,
    threshold: f32,
    kick: f32,
    dt_seconds: f64,
    seed: u32,
) {
    let params = Params { delay_steps, refractory_steps, decay_g, decay_u, g_to_u, threshold, kick, dt_seconds };
    // SAFETY: as in `brain`.
    unsafe { *BRAIN.0.get() = Some(Brain::new(neurons as usize, edges as usize, params, seed)) };
}

#[no_mangle]
pub extern "C" fn fly_offsets() -> *mut u32 {
    brain().offsets.as_mut_ptr()
}
#[no_mangle]
pub extern "C" fn fly_edges() -> *mut u32 {
    brain().edges.as_mut_ptr()
}
#[no_mangle]
pub extern "C" fn fly_weights() -> *mut f32 {
    brain().weights.as_mut_ptr()
}
#[no_mangle]
pub extern "C" fn fly_u() -> *mut f32 {
    brain().u.as_mut_ptr()
}
#[no_mangle]
pub extern "C" fn fly_g() -> *mut f32 {
    brain().g.as_mut_ptr()
}
#[no_mangle]
pub extern "C" fn fly_spikes() -> *const u32 {
    brain().spikes.as_ptr()
}
#[no_mangle]
pub extern "C" fn fly_active() -> u32 {
    brain().active_neurons() as u32
}

/// Room for `len` neuron indices of the Poisson input in `slot`; JavaScript writes them, then calls `fly_drive_set`.
#[no_mangle]
pub extern "C" fn fly_drive_alloc(slot: u32, len: u32) -> *mut u32 {
    brain().drive_alloc(slot as usize, len as usize)
}
#[no_mangle]
pub extern "C" fn fly_drive_set(slot: u32, hz: f64) {
    brain().drive_set(slot as usize, hz);
}
#[no_mangle]
pub extern "C" fn fly_noise(hz: f64) {
    brain().noise_hz = hz;
}
/// Put a neuron whose state was written from outside back among the integrated ones.
#[no_mangle]
pub extern "C" fn fly_wake(neuron: u32) {
    brain().wake(neuron as usize);
}
#[no_mangle]
pub extern "C" fn fly_reset() {
    brain().reset();
}
/// Advance one step; returns how many neurons spiked (`fly_spikes` lists them).
#[no_mangle]
pub extern "C" fn fly_advance() -> u32 {
    brain().advance() as u32
}
