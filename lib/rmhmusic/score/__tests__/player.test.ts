import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { blankScore } from '../blank';
import { buildTimeline } from '../playback';
import { createPlayer, MAX_HOLD_MS, type Player } from '../player';
import type { Duration, NoteHead, ScoreDoc, ScoreEvent } from '../schema';

const H = (letter: NoteHead['pitch']['letter'], octave = 4): NoteHead => ({ pitch: { letter, alter: 0, octave } });
const N = (dur: Duration, ...heads: NoteHead[]): ScoreEvent => ({ kind: 'note', heads, dur, dots: 0 });
const doc = (...events: ScoreEvent[]): ScoreDoc => ({ ...blankScore('piano'), measures: [{ events }] });

let started: { midi: number; at: number }[];
let released: number[];
let positions: { i: number; at: number }[];
let ended: number;
let player: Player;
const now = () => performance.now();

function make(d: ScoreDoc, bpm = 60) {
  started = [];
  released = [];
  positions = [];
  ended = 0;
  player = createPlayer(
    buildTimeline(d),
    { bpm, onPosition: (i) => positions.push({ i, at: now() }), onEnd: () => ended++ },
    {
      now,
      playNote: (midi) => {
        started.push({ midi, at: now() });
        return () => released.push(midi);
      },
    },
  );
}

beforeEach(() => {
  vi.useFakeTimers();
  vi.setSystemTime(0);
  // performance.now follows the fake clock.
});
afterEach(() => {
  player?.dispose();
  vi.useRealTimers();
});

// At 60 bpm a quarter is 1000 ms.
describe('player', () => {
  it('starts each note on its beat and reports the position', () => {
    make(doc(N('q', H('C')), N('q', H('D')), N('h', H('E'))));
    const t0 = now();
    player.play();
    vi.advanceTimersByTime(0);
    expect(started.map((s) => s.midi)).toEqual([60]);
    vi.advanceTimersByTime(1000);
    expect(started.map((s) => s.midi)).toEqual([60, 62]);
    vi.advanceTimersByTime(1000);
    expect(started.map((s) => s.midi)).toEqual([60, 62, 64]);
    expect(positions.map((p) => p.i)).toEqual([0, 1, 2]);
    expect(positions.map((p) => p.at - t0)).toEqual([0, 1000, 2000]);
  });

  it('ends after the last note rings out, once', () => {
    make(doc(N('q', H('C')), N('q', H('D'))));
    player.play();
    vi.advanceTimersByTime(1999);
    expect(ended).toBe(0);
    vi.advanceTimersByTime(1);
    expect(ended).toBe(1);
    expect(player.playing).toBe(false);
    vi.advanceTimersByTime(5000);
    expect(ended).toBe(1);
  });

  it('lets a note go just before its length is up', () => {
    make(doc(N('h', H('C'))));
    player.play();
    vi.advanceTimersByTime(1920);
    expect(released).toEqual([60]);
  });

  it('starts every head of a chord together', () => {
    make(doc(N('q', H('C'), H('E'), H('G'))));
    player.play();
    vi.advanceTimersByTime(0);
    expect(started.map((s) => s.midi)).toEqual([60, 64, 67]);
    expect(new Set(started.map((s) => s.at)).size).toBe(1);
  });

  it('never holds a note longer than the cap', () => {
    make(doc(N('w', H('C')), N('w', H('C'))), 20);
    player.play();
    vi.advanceTimersByTime(MAX_HOLD_MS);
    expect(released).toEqual([60]);
  });

  it('pauses: nothing more sounds, held notes are let go, and play resumes where it stopped', () => {
    make(doc(N('q', H('C')), N('q', H('D')), N('q', H('E'))));
    player.play();
    vi.advanceTimersByTime(1500);
    player.pause();
    expect(player.playing).toBe(false);
    expect(released).toContain(62);
    vi.advanceTimersByTime(10_000);
    expect(started.map((s) => s.midi)).toEqual([60, 62]);
    player.play(2);
    vi.advanceTimersByTime(0);
    expect(started.map((s) => s.midi)).toEqual([60, 62, 64]);
  });

  it('seeks while playing and carries on from there', () => {
    make(doc(N('q', H('C')), N('q', H('D')), N('q', H('E')), N('q', H('F'))));
    player.play();
    vi.advanceTimersByTime(500);
    player.seek(2);
    vi.advanceTimersByTime(0);
    expect(started.map((s) => s.midi).at(-1)).toBe(64);
    vi.advanceTimersByTime(1000);
    expect(started.map((s) => s.midi).at(-1)).toBe(65);
  });

  it('changes speed from the beat it is at, not from the start', () => {
    make(doc(N('q', H('C')), N('q', H('D')), N('q', H('E'))));
    player.play();
    vi.advanceTimersByTime(1500); // half way into beat 2
    player.setSpeed(2); // twice as fast: a beat is 500 ms
    vi.advanceTimersByTime(250); // beat 2 started at 1000; at 2x the third note is due 250 ms after
    expect(started.map((s) => s.midi)).toEqual([60, 62, 64]);
  });

  it('changes speed while waiting out the last note, and still ends', () => {
    make(doc(N('q', H('C')), N('h', H('D'))));
    player.play();
    vi.advanceTimersByTime(1500); // 0.5 s into the half note's 2 s
    player.setSpeed(2);
    expect(ended).toBe(0);
    vi.advanceTimersByTime(750); // 1.5 beats left at 500 ms a beat
    expect(ended).toBe(1);
  });

  it('loops a range from its end back to its start without drifting', () => {
    make(doc(N('q', H('C')), N('q', H('D')), N('q', H('E'))));
    player.setLoop({ from: 1, to: 2 });
    player.play(1);
    vi.advanceTimersByTime(0);
    // A zero-delay timer fires 1 ms late (as in a browser); every entry is timed from the origin, so it never adds up.
    vi.advanceTimersByTime(2001);
    expect(started.map((s) => s.midi)).toEqual([62, 64, 62]);
    vi.advanceTimersByTime(4000);
    expect(started.map((s) => s.midi)).toEqual([62, 64, 62, 64, 62, 64, 62]);
    const third = started[4]!.at - started[0]!.at;
    expect(third).toBeGreaterThanOrEqual(4000);
    expect(third).toBeLessThanOrEqual(4001);
    expect(ended).toBe(0);
  });

  it('does nothing for an empty score', () => {
    make(doc());
    player.play();
    vi.advanceTimersByTime(5000);
    expect(started).toEqual([]);
    expect(player.playing).toBe(false);
  });

  it('plays nothing after dispose', () => {
    make(doc(N('q', H('C')), N('q', H('D'))));
    player.play();
    vi.advanceTimersByTime(0);
    player.dispose();
    vi.advanceTimersByTime(5000);
    expect(started).toHaveLength(1);
    expect(released).toEqual([60]);
  });
});
