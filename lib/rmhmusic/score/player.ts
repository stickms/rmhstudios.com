/**
 * The score player — schedules a timeline (`playback.ts`) against the clock and reports where it is. Client
 * only (it makes sound), but the sound and the clock are injected so the scheduling is tested exactly.
 *
 * - Each entry is timed from one origin (`origin + atBeat × beatMs`), not by chaining delays, so timer
 *   lateness never accumulates into the tempo.
 * - `setSpeed` rebases the origin so playback carries on from the same beat at the new speed.
 * - A loop (`setLoop({from, to})`, inclusive entry indexes) wraps from the end of `to` back to `from`.
 * - Pause releases every sounding note; `dispose` also drops the timers. Nothing sounds after either.
 */
import { playNote as realPlayNote, type PlayOptions } from '@/lib/rmhmusic/learn/audio/voice';
import { beatMs, totalBeats, type TimelineEntry } from './playback';

/** Longest a single note is held, so a very long tie cannot ring for minutes. */
export const MAX_HOLD_MS = 8000;
/** A note is let go this fraction of its length after it starts, so repeated notes are heard apart. */
const HOLD_FRACTION = 0.96;

export interface PlayerDeps {
  playNote: (midi: number, opts?: PlayOptions) => () => void;
  now: () => number;
}

export interface PlayerOptions {
  bpm: number;
  /** The entry that is sounding (or about to) changed. */
  onPosition?: (index: number) => void;
  /** Playback reached the end (not called when looping). */
  onEnd?: () => void;
  instrument?: PlayOptions['instrument'];
}

export interface Player {
  readonly playing: boolean;
  /** Start from an entry (default: where it stopped, or the start). */
  play(from?: number): void;
  pause(): void;
  /** Move to an entry; playing continues from there. */
  seek(index: number): void;
  setSpeed(scale: number): void;
  setLoop(range: { from: number; to: number } | null): void;
  dispose(): void;
}

export function createPlayer(
  timeline: readonly TimelineEntry[],
  opts: PlayerOptions,
  deps: PlayerDeps = { playNote: realPlayNote, now: () => performance.now() },
): Player {
  let playing = false;
  let scale = 1;
  let index = 0;
  let origin = 0;
  let loop: { from: number; to: number } | null = null;
  let timer: ReturnType<typeof setTimeout> | null = null;
  const releases = new Set<() => void>();
  const holdTimers = new Set<ReturnType<typeof setTimeout>>();

  const ms = () => beatMs(opts.bpm, scale);
  const clearTimer = () => {
    if (timer !== null) clearTimeout(timer);
    timer = null;
  };
  const releaseAll = () => {
    for (const t of holdTimers) clearTimeout(t);
    holdTimers.clear();
    for (const r of [...releases]) r();
    releases.clear();
  };
  const loopEndBeat = (): number => {
    const next = loop ? timeline[loop.to + 1] : undefined;
    return next ? next.atBeat : totalBeats(timeline);
  };

  function sound(entry: TimelineEntry): void {
    for (const n of entry.notes) {
      let stop: () => void = () => {};
      const letGo = () => {
        releases.delete(letGo);
        stop();
      };
      releases.add(letGo);
      stop = deps.playNote(n.midi, {
        ...(opts.instrument ? { instrument: opts.instrument } : {}),
        ...(entry.notes.length > 1 ? { chordOf: entry.notes.length } : {}),
      });
      const hold = setTimeout(
        () => {
          holdTimers.delete(hold);
          letGo();
        },
        Math.min(MAX_HOLD_MS, n.beats * ms() * HOLD_FRACTION),
      );
      holdTimers.add(hold);
    }
  }

  /** What the timer is waiting for: an entry to sound, or the end of the last entry to wrap or finish. */
  let phase: { kind: 'entry' | 'end'; i: number } = { kind: 'entry', i: 0 };

  /** Arm the timer for entry `i` to start. */
  function armEntry(i: number): void {
    clearTimer();
    const entry = timeline[i];
    if (!entry) return finish();
    phase = { kind: 'entry', i };
    index = i;
    timer = setTimeout(
      () => {
        timer = null;
        if (!playing) return;
        sound(entry);
        opts.onPosition?.(i);
        const last = loop ? loop.to : timeline.length - 1;
        if (i < last) armEntry(i + 1);
        else armEnd(i);
      },
      Math.max(0, origin + entry.atBeat * ms() - deps.now()),
    );
  }

  /** Arm the timer for the end of entry `i`, the last of the piece or the loop. */
  function armEnd(i: number): void {
    clearTimer();
    const entry = timeline[i];
    if (!entry) return finish();
    phase = { kind: 'end', i };
    timer = setTimeout(
      () => {
        timer = null;
        if (!playing) return;
        const from = loop ? timeline[loop.from] : undefined;
        if (loop && from) {
          origin += (loopEndBeat() - from.atBeat) * ms();
          armEntry(loop.from);
        } else finish();
      },
      Math.max(0, origin + (entry.atBeat + entry.beats) * ms() - deps.now()),
    );
  }

  function finish(): void {
    clearTimer();
    playing = false;
    index = 0;
    opts.onEnd?.();
  }

  const rebase = (i: number) => {
    const entry = timeline[i];
    origin = deps.now() - (entry ? entry.atBeat : 0) * ms();
  };

  return {
    get playing() {
      return playing;
    },
    play(from) {
      if (timeline.length === 0) return;
      releaseAll();
      playing = true;
      const start = Math.max(0, Math.min(timeline.length - 1, from ?? index));
      rebase(start);
      armEntry(start);
    },
    pause() {
      if (!playing) return;
      playing = false;
      clearTimer();
      releaseAll();
    },
    seek(i) {
      const to = Math.max(0, Math.min(timeline.length - 1, i));
      index = to;
      if (!playing) return;
      releaseAll();
      rebase(to);
      armEntry(to);
    },
    setSpeed(s) {
      if (!(s > 0)) return;
      if (!playing) {
        scale = s;
        return;
      }
      // The beat we are at, kept across the change of speed.
      const beat = (deps.now() - origin) / ms();
      scale = s;
      origin = deps.now() - beat * ms();
      if (phase.kind === 'entry') armEntry(phase.i);
      else armEnd(phase.i);
    },
    setLoop(range) {
      loop = range;
    },
    dispose() {
      playing = false;
      clearTimer();
      releaseAll();
    },
  };
}
