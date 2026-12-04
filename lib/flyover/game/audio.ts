/**
 * Spine Run's sound (Sprint 16, feature 22, FR-4): a generated four-bar loop and four effects, all synthesised at run time
 * on the page's one shared audio context (`getAudioContext`, never `new AudioContext`, `audio-context-ratchet.test.ts`).
 * Nothing here ships a recording and nothing of the reference's is used.
 *
 * Nothing sounds before the start press: the context is asked for (and resumed) only from `start()`, which the start
 * gesture calls. The loop is rendered once into an `AudioBuffer` (a pulse-wave bass and a triangle lead over four chords,
 * eight seconds at 120 beats a minute, on the spine's rhythm: a beat for each station) and played with `loop = true`, so no
 * timer or frame is needed to keep it going (P-4). Master gain is 0.3 (30 %); mute drops it to 0 and a pause (the globe
 * open, the tab hidden) does too.
 */
import { getAudioContext, resumeAudioContext } from '@/lib/shared/platform';

export type Effect = 'eat' | 'hop' | 'fall' | 'finish';

export interface GameAudio {
  /** From the start gesture: make the context, resume it and begin the loop. */
  start(): void;
  /** Fade the loop out and let it go. */
  stop(): void;
  effect(e: Effect): void;
  setMuted(muted: boolean): void;
  muted(): boolean;
  /** The game is paused (the globe is open): silence, and the loop picks up where it was. */
  setPaused(paused: boolean): void;
  dispose(): void;
}

/** Master gain: music at 30 %. */
export const MASTER_GAIN = 0.3;
export const LOOP_BPM = 120;
export const LOOP_BARS = 4;
/** The loop's length in seconds. */
export const LOOP_SECONDS = (LOOP_BARS * 4 * 60) / LOOP_BPM;

/** MIDI note to Hz. */
export function midiHz(note: number): number {
  return 440 * 2 ** ((note - 69) / 12);
}

// Am, F, C, G: the bass root of each bar (MIDI) and the lead's four notes on its beats.
const BASS_ROOTS = [33, 29, 36, 31];
const BASS_PATTERN = [0, 0, 12, 0, 0, 0, 7, 0];
const LEAD = [
  [69, 72, 76, 72],
  [65, 69, 72, 69],
  [64, 67, 72, 67],
  [67, 71, 74, 71],
];

const pulse = (phase: number, duty: number): number => (phase % 1 < duty ? 1 : -1);
const triangle = (phase: number): number => 1 - 4 * Math.abs((phase % 1) - 0.5);

/** The loop's samples (mono, in `[-1, 1]`) at `sampleRate`. Deterministic: the same rate gives the same bytes. */
export function renderLoop(sampleRate: number): Float32Array {
  const length = Math.round(LOOP_SECONDS * sampleRate);
  const out = new Float32Array(length);
  const beat = 60 / LOOP_BPM;
  const eighth = beat / 2;
  for (let bar = 0; bar < LOOP_BARS; bar += 1) {
    const root = BASS_ROOTS[bar] ?? 33;
    for (let i = 0; i < 8; i += 1) {
      const t0 = (bar * 8 + i) * eighth;
      const f = midiHz(root + (BASS_PATTERN[i] ?? 0));
      const a = Math.floor(t0 * sampleRate);
      const n = Math.floor(eighth * 0.9 * sampleRate);
      for (let k = 0; k < n && a + k < length; k += 1) {
        const t = k / sampleRate;
        out[a + k] = (out[a + k] ?? 0) + 0.32 * pulse(f * t, 0.25) * Math.exp(-t * 7);
      }
    }
    const notes = LEAD[bar] ?? [];
    for (let i = 0; i < notes.length; i += 1) {
      const t0 = (bar * 4 + i) * beat;
      const f = midiHz(notes[i] ?? 69);
      const a = Math.floor(t0 * sampleRate);
      const n = Math.floor(beat * 0.85 * sampleRate);
      for (let k = 0; k < n && a + k < length; k += 1) {
        const t = k / sampleRate;
        out[a + k] = (out[a + k] ?? 0) + 0.28 * triangle(f * t) * Math.exp(-t * 3.2);
      }
    }
  }
  let peak = 0;
  for (const s of out) peak = Math.max(peak, Math.abs(s));
  if (peak > 0.95) for (let i = 0; i < length; i += 1) out[i] = (out[i] ?? 0) * (0.95 / peak);
  return out;
}

interface Voice {
  type: OscillatorType;
  from: number;
  to: number;
  seconds: number;
  gain: number;
  /** Start offset from now, s. */
  at?: number;
}

/** The effects as the voices that make them (frequencies in Hz). */
export const EFFECTS: Readonly<Record<Effect, readonly Voice[]>> = {
  eat: [{ type: 'triangle', from: 660, to: 990, seconds: 0.08, gain: 0.5 }],
  hop: [{ type: 'square', from: 280, to: 560, seconds: 0.12, gain: 0.3 }],
  fall: [{ type: 'sawtooth', from: 440, to: 70, seconds: 0.55, gain: 0.35 }],
  finish: [
    { type: 'triangle', from: 523, to: 523, seconds: 0.14, gain: 0.5, at: 0 },
    { type: 'triangle', from: 659, to: 659, seconds: 0.14, gain: 0.5, at: 0.12 },
    { type: 'triangle', from: 784, to: 784, seconds: 0.14, gain: 0.5, at: 0.24 },
    { type: 'triangle', from: 1047, to: 1047, seconds: 0.4, gain: 0.5, at: 0.36 },
  ],
};

let mutedPref = false;

export function createAudio(): GameAudio {
  let ctx: AudioContext | null = null;
  let master: GainNode | null = null;
  let music: { source: AudioBufferSourceNode; gain: GainNode } | null = null;
  let buffer: AudioBuffer | null = null;
  let paused = false;
  let started = false;

  const level = (): number => (mutedPref || paused ? 0 : MASTER_GAIN);
  const apply = (): void => {
    if (master && ctx) master.gain.setTargetAtTime(level(), ctx.currentTime, 0.02);
  };

  function ensure(): AudioContext | null {
    if (ctx) return ctx;
    ctx = getAudioContext();
    if (!ctx) return null;
    master = ctx.createGain();
    master.gain.value = level();
    master.connect(ctx.destination);
    return ctx;
  }

  function loop(c: AudioContext, dest: GainNode): void {
    if (music) return;
    if (!buffer) {
      const data = renderLoop(c.sampleRate);
      buffer = c.createBuffer(1, data.length, c.sampleRate);
      buffer.copyToChannel(data as Float32Array<ArrayBuffer>, 0);
    }
    const source = c.createBufferSource();
    source.buffer = buffer;
    source.loop = true;
    const gain = c.createGain();
    gain.gain.value = 0.85;
    source.connect(gain);
    gain.connect(dest);
    source.start();
    music = { source, gain };
  }

  return {
    start() {
      started = true;
      const c = ensure();
      if (!c || !master) return;
      resumeAudioContext();
      loop(c, master);
    },
    stop() {
      const m = music;
      music = null;
      if (!m || !ctx) return;
      const now = ctx.currentTime;
      m.gain.gain.setTargetAtTime(0, now, 0.05);
      try {
        m.source.stop(now + 0.3);
      } catch {
        /* already stopped */
      }
      m.source.onended = () => {
        m.source.disconnect();
        m.gain.disconnect();
      };
    },
    effect(e) {
      // An effect before the start press would be sound before a gesture: only a started run has any.
      if (!started || mutedPref || paused) return;
      const c = ensure();
      if (!c || !master) return;
      const now = c.currentTime;
      for (const v of EFFECTS[e]) {
        const osc = c.createOscillator();
        const g = c.createGain();
        const t0 = now + (v.at ?? 0);
        osc.type = v.type;
        osc.frequency.setValueAtTime(v.from, t0);
        if (v.to !== v.from) osc.frequency.exponentialRampToValueAtTime(Math.max(1, v.to), t0 + v.seconds);
        g.gain.setValueAtTime(v.gain, t0);
        g.gain.exponentialRampToValueAtTime(0.001, t0 + v.seconds);
        osc.connect(g);
        g.connect(master);
        osc.start(t0);
        osc.stop(t0 + v.seconds + 0.02);
        osc.onended = () => {
          osc.disconnect();
          g.disconnect();
        };
      }
    },
    setMuted(m) {
      mutedPref = m;
      apply();
    },
    muted: () => mutedPref,
    setPaused(p) {
      paused = p;
      apply();
    },
    dispose() {
      this.stop();
      started = false;
    },
  };
}
