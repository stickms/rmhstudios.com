/**
 * Messages between the lab's tools and their engines. Each engine runs in a Web Worker (compose.worker.ts,
 * evolve.worker.ts) or, where workers are unavailable, on the main thread through the same host (hosts.ts), so the
 * tools never know which. Typed arrays in frames are transferred, not copied.
 */
import type { Composition } from '@/lib/adaptive-intelligence/lab/types';
import type { Genome } from '@/lib/adaptive-intelligence/lab/genome';
import type { GenerationStats, WorldConfig } from '@/lib/adaptive-intelligence/lab/world';

/* ── Compose ─────────────────────────────────────────────────────────────── */

export type ComposeIn =
  | { type: 'load'; comp: Composition }
  | { type: 'run'; speed: number }
  | { type: 'pause' }
  | { type: 'step'; ms: number }
  | { type: 'reset' }
  | { type: 'probe'; cell: number }
  | { type: 'weights'; proj: string };

export interface PopLayout {
  id: string;
  start: number;
  size: number;
  rowStart: number;
  rows: number;
}

export type ComposeOut =
  | {
      type: 'built';
      n: number;
      synapses: number;
      buildMs: number;
      rows: number;
      pops: PopLayout[];
      /** True when the edit changed parameters only and the run went on. */
      patched: boolean;
    }
  | { type: 'error'; reason: 'empty' | 'too-many-cells' | 'too-many-synapses' }
  | {
      type: 'frame';
      /** Simulated time at the end of the frame, ms. */
      t: number;
      /** [t, row] pairs. */
      spikes: Float32Array;
      binMs: number;
      /** Spike counts, population-major per bin. */
      bins: Float32Array;
      nBins: number;
      /** Membrane potential of the probed cell, one value per 0.5 ms step. */
      trace: Float32Array;
      /** Simulated ms per wall-clock second over the last second of running. */
      speed: number;
      running: boolean;
    }
  | { type: 'weights'; proj: string; hist: number[]; max: number; count: number };

/* ── Evolve ──────────────────────────────────────────────────────────────── */

export type EvolveMode = 'watch' | 'fast';

export type EvolveIn =
  | { type: 'init'; cfg: WorldConfig }
  | { type: 'run' }
  | { type: 'pause' }
  | { type: 'step' }
  | { type: 'mode'; mode: EvolveMode }
  | { type: 'select'; index: number }
  | { type: 'pick'; x: number; y: number }
  | { type: 'config'; cfg: Partial<WorldConfig> }
  | { type: 'reset'; cfg: WorldConfig };

export interface AgentInfo {
  index: number;
  genome: Genome;
  eaten: number;
  energy: number;
  alive: boolean;
  cause: 'alive' | 'starved' | 'caught';
}

export type EvolveOut =
  | {
      type: 'frame';
      generation: number;
      tick: number;
      lifetime: number;
      /** [x, y, heading, alive] per agent. */
      agents: Float32Array;
      food: Float32Array;
      /** [x, y, heading] per predator. */
      predators: Float32Array;
      light: { x: number; y: number };
      selected: number;
      /** Which of the selected agent's neurons fired since the last frame, in brain order. */
      fired: Uint8Array;
      info: AgentInfo | null;
      running: boolean;
      /** Generations per wall-clock minute in fast mode, else 0. */
      rate: number;
    }
  | { type: 'generation'; stats: GenerationStats }
  | { type: 'brain'; info: AgentInfo };
