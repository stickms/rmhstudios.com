/** What the brain core (core/src/lib.rs) exports. Change both together, and the version with a changed meaning. */
export const FLY_ABI_VERSION = 1;

export interface FlyCoreExports {
  memory: WebAssembly.Memory;
  fly_abi_version(): number;
  fly_new(
    neurons: number,
    edges: number,
    delaySteps: number,
    refractorySteps: number,
    decayG: number,
    decayU: number,
    gToU: number,
    threshold: number,
    kick: number,
    dtSeconds: number,
    seed: number,
  ): void;
  fly_offsets(): number;
  fly_edges(): number;
  fly_weights(): number;
  fly_u(): number;
  fly_g(): number;
  fly_spikes(): number;
  fly_active(): number;
  fly_drive_alloc(slot: number, len: number): number;
  fly_drive_set(slot: number, hz: number): void;
  fly_noise(hz: number): void;
  fly_wake(neuron: number): void;
  fly_reset(): void;
  fly_advance(): number;
}
