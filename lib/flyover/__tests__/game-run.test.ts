/**
 * Spine Run's run (Sprint 16, 22, FR-4, FR-5): the state machine against a fake page. Inert goes on with a run and comes off
 * on EVERY exit (fell, finished, close, Escape, navigation, the globe, an error, the engine going away); focus is saved once
 * and restored; the globe pauses and resumes the clock; the run is announced; the keys are the shortcut registry's.
 */
import { afterEach, describe, expect, it, vi } from 'vitest';
import type { GameAudio } from '../game/audio';
import { actionFor, BINDINGS, isStartKey, keyName, SCOPE, spineRunShortcuts } from '../game/keys';
import {
  createRun,
  formatTime,
  HOP_BUFFER,
  MAX_FRAME_S,
  type RunEnv,
  type SimPort,
  type StepResult,
} from '../game/run';
import type { Input } from '../game/physics';
import type { Tally } from '../game/score';
import type { OverlayView } from '../game/ui';
import type { FrameContext, SurfaceKind } from '../types';

const frame = (dt = 1 / 60): FrameContext => ({ dt }) as unknown as FrameContext;
const RUNNING: StepResult = { status: 'running', words: 0, nodes: 0, hopped: false, landed: false };
const TALLY: Tally = { nodesEaten: 3, nodesSeen: 6, wordsEaten: 40, wordsSeen: 200, jumps: 1, holes: 2 };

interface Fake {
  env: RunEnv;
  sim: SimPort & {
    steps: number;
    next: StepResult;
    ok: boolean;
    throwNext: boolean;
    inputs: Input[];
  };
  log: string[];
  views: OverlayView[];
  times: string[];
  saved: Array<Record<string, number>>;
  audio: GameAudio & { calls: string[]; paused: boolean; mutedNow: boolean };
  focused: { value: string };
  setStored(t: Record<string, number>): void;
}

function fake(opts: { coarse?: boolean; kind?: SurfaceKind } = {}): Fake {
  const log: string[] = [];
  const views: OverlayView[] = [];
  const times: string[] = [];
  const saved: Array<Record<string, number>> = [];
  const focused = { value: 'compose' };
  let stored: Record<string, number> = {};
  const audio = {
    calls: [] as string[],
    paused: false,
    mutedNow: false,
    start() {
      this.calls.push('start');
    },
    stop() {
      this.calls.push('stop');
    },
    effect(e: string) {
      this.calls.push(`fx:${e}`);
    },
    setMuted(m: boolean) {
      this.mutedNow = m;
    },
    muted() {
      return this.mutedNow;
    },
    setPaused(p: boolean) {
      this.paused = p;
    },
    dispose() {},
  };
  const sim = {
    steps: 0,
    next: RUNNING,
    ok: true,
    throwNext: false,
    inputs: [] as Input[],
    reset() {
      log.push('sim:reset');
      return this.ok;
    },
    step(_f: FrameContext, input: Input) {
      if (this.throwNext) throw new Error('boom');
      this.steps += 1;
      this.inputs.push({ ...input });
      return this.next;
    },
    tally: () => TALLY,
    pathPx: () => 7000,
    teardown() {
      log.push('sim:teardown');
    },
  };
  const env: RunEnv = {
    setInert: (on) => void log.push(`inert:${on ? 'on' : 'off'}`),
    saveFocus: () => {
      const was = focused.value;
      log.push(`focus:save:${was}`);
      return () => {
        focused.value = was;
        log.push(`focus:restore:${was}`);
      };
    },
    focusOverlay: (t) => void log.push(`focus:overlay:${t}`),
    announce: (text) => void log.push(`say:${text}`),
    setPlaying: (on) => void log.push(`playing:${on ? 'on' : 'off'}`),
    render: (v) => void views.push(v),
    setTime: (t) => void times.push(t),
    rewind: () => void log.push('rewind'),
    request: () => void log.push('request'),
    audio: audio as unknown as GameAudio,
    labels: {},
    format: (n) => String(n),
    surfaceKind: () => opts.kind ?? 'feed',
    coarse: () => opts.coarse ?? false,
    best: { load: () => stored, save: (t) => void (saved.push(t), (stored = t)) },
  };
  return {
    env,
    sim: sim as unknown as Fake['sim'],
    log,
    views,
    times,
    saved,
    audio: audio as Fake['audio'],
    focused,
    setStored: (t) => void (stored = t),
  };
}

const count = (log: string[], entry: string): number => log.filter((l) => l === entry).length;
const lastView = (f: Fake): OverlayView => f.views[f.views.length - 1] as OverlayView;

afterEach(() => vi.restoreAllMocks());

describe('starting', () => {
  it('goes ready -> playing: inert, native input blocked, sound, announcement, overlay, focus saved first', () => {
    const f = fake();
    const run = createRun(f.env, f.sim);
    expect(run.phase()).toBe('ready');
    expect(run.begin()).toBe(true);
    expect(run.phase()).toBe('playing');
    expect(run.inert()).toBe(true);
    expect(f.log.indexOf('focus:save:compose')).toBeLessThan(f.log.indexOf('inert:on'));
    expect(f.log).toContain('playing:on');
    expect(f.log).toContain('say:Spine Run started');
    expect(f.audio.calls).toEqual(['start']);
    expect(lastView(f)).toMatchObject({ phase: 'playing', touch: false });
    expect(f.times).toEqual(['0:00.0']);
    expect(f.log).toContain('focus:overlay:play');
  });
  it('does not start without a pad to run on, or while a run is on', () => {
    const f = fake();
    f.sim.ok = false;
    const run = createRun(f.env, f.sim);
    expect(run.begin()).toBe(false);
    expect(run.phase()).toBe('ready');
    expect(run.inert()).toBe(false);
    expect(f.audio.calls).toEqual([]);
    f.sim.ok = true;
    expect(run.begin()).toBe(true);
    expect(run.begin()).toBe(false);
  });
  it('shows the touch controls for a coarse pointer', () => {
    const f = fake({ coarse: true });
    const run = createRun(f.env, f.sim);
    run.begin();
    expect(lastView(f).touch).toBe(true);
  });
});

describe('inert comes off on every exit path', () => {
  const exits: Array<[string, (run: ReturnType<typeof createRun>, f: Fake) => void]> = [
    ['fell', (run, f) => ((f.sim.next = { ...RUNNING, status: 'fell' }), void run.frame(frame()))],
    ['finished', (run, f) => ((f.sim.next = { ...RUNNING, status: 'finished' }), void run.frame(frame()))],
    ['the close button', (run) => run.close('close')],
    ['Escape', (run) => void run.key({ key: 'Escape' }, true)],
    ['navigation', (run) => run.close('navigation')],
    ['the globe', (run) => run.close('globe')],
    ['an error', (run, f) => ((f.sim.throwNext = true), void run.frame(frame()))],
    ['the engine going away', (run) => run.dispose()],
  ];
  it.each(exits)('%s', (_name, exit) => {
    const f = fake();
    const run = createRun(f.env, f.sim);
    run.begin();
    exit(run, f);
    expect(run.inert()).toBe(false);
    expect(count(f.log, 'inert:on')).toBe(1);
    expect(count(f.log, 'inert:off')).toBe(1);
    expect(count(f.log, 'playing:on')).toBe(1);
    expect(count(f.log, 'playing:off')).toBe(1);
    expect(f.audio.calls).toContain('stop');
    expect(f.log.at(-1)).not.toBe('inert:on');
  });
  it('is idempotent: closing twice, or closing a run that never began, takes inert off once and touches nothing', () => {
    const f = fake();
    const run = createRun(f.env, f.sim);
    run.close('close');
    run.dispose();
    expect(f.log).toEqual([]);
    const g = fake();
    const r2 = createRun(g.env, g.sim);
    r2.begin();
    r2.close('close');
    r2.close('close');
    expect(count(g.log, 'inert:off')).toBe(1);
  });
  it('after a fall or a finish the page is not inert while the card shows', () => {
    const f = fake();
    const run = createRun(f.env, f.sim);
    run.begin();
    f.sim.next = { ...RUNNING, status: 'fell' };
    run.frame(frame());
    expect(run.phase()).toBe('fell');
    expect(run.inert()).toBe(false);
    expect(lastView(f).phase).toBe('fell');
  });
});

describe('focus', () => {
  it('goes back to the element focused before play on close and on Escape', () => {
    for (const exit of ['close', 'escape'] as const) {
      const f = fake();
      const run = createRun(f.env, f.sim);
      run.begin();
      f.focused.value = 'the-overlay';
      if (exit === 'close') run.close('close');
      else run.key({ key: 'Escape' }, true);
      expect(f.log).toContain('focus:restore:compose');
      expect(f.focused.value).toBe('compose');
    }
  });
  it('is saved once across any number of "again"s and restored at the end of the chain', () => {
    const f = fake();
    const run = createRun(f.env, f.sim);
    run.begin();
    f.sim.next = { ...RUNNING, status: 'fell' };
    run.frame(frame());
    f.focused.value = 'again-button';
    run.again();
    expect(run.phase()).toBe('ready');
    expect(f.log).toContain('rewind');
    f.sim.next = RUNNING;
    run.padUp();
    expect(run.phase()).toBe('playing');
    expect(f.log.filter((l) => l.startsWith('focus:save:'))).toEqual(['focus:save:compose']);
    run.close('close');
    expect(f.log).toContain('focus:restore:compose');
    expect(f.log.filter((l) => l.startsWith('focus:restore:'))).toHaveLength(1);
  });
  it('gives the finish card focus', () => {
    const f = fake();
    const run = createRun(f.env, f.sim);
    run.begin();
    f.sim.next = { ...RUNNING, status: 'finished' };
    run.frame(frame());
    expect(f.log.at(-1)).toBe('focus:overlay:card');
  });
});

describe('again', () => {
  it('goes back to the end of the page and starts the next run when the pad is up, not before', () => {
    const f = fake();
    const run = createRun(f.env, f.sim);
    run.begin();
    f.sim.next = { ...RUNNING, status: 'finished' };
    run.frame(frame());
    f.sim.next = RUNNING;
    run.again();
    expect(run.phase()).toBe('ready');
    expect(count(f.log, 'sim:reset')).toBe(1);
    run.padUp();
    expect(run.phase()).toBe('playing');
    expect(count(f.log, 'sim:reset')).toBe(2);
    expect(count(f.log, 'inert:on')).toBe(2);
    expect(count(f.log, 'inert:off')).toBe(2 - 1);
  });
  it('is only for a finished or fallen run, and a padUp with no "again" pending starts nothing', () => {
    const f = fake();
    const run = createRun(f.env, f.sim);
    run.again();
    run.padUp();
    expect(run.phase()).toBe('ready');
    expect(f.log).toEqual([]);
  });
  it('Close ends a pending "again" without starting', () => {
    const f = fake();
    const run = createRun(f.env, f.sim);
    run.begin();
    f.sim.next = { ...RUNNING, status: 'fell' };
    run.frame(frame());
    run.again();
    run.close('close');
    run.padUp();
    expect(run.phase()).toBe('ready');
  });
});

describe('the globe', () => {
  it('pauses the run: no steps, no clock, the sound quiet; and resumes it', () => {
    const f = fake();
    const run = createRun(f.env, f.sim);
    run.begin();
    run.frame(frame(0.1));
    const before = f.sim.steps;
    run.setGlobeOpen(true);
    expect(run.paused()).toBe(true);
    expect(f.audio.paused).toBe(true);
    expect(run.frame(frame(0.1))).toBe(false);
    expect(f.sim.steps).toBe(before);
    // Still a run, still inert (the page stays as it was under the globe).
    expect(run.phase()).toBe('playing');
    expect(run.inert()).toBe(true);
    run.setGlobeOpen(false);
    expect(run.paused()).toBe(false);
    expect(f.audio.paused).toBe(false);
    expect(run.frame(frame(0.1))).toBe(true);
    expect(f.sim.steps).toBe(before + 1);
    // 0.2 s on the clock, not 0.3.
    expect(f.times.at(-1)).toBe('0:00.2');
  });
  it('holds while the engine itself is paused (a hidden tab)', () => {
    const f = fake();
    const run = createRun(f.env, f.sim);
    run.begin();
    run.setEnginePaused(true);
    expect(run.paused()).toBe(true);
    run.setGlobeOpen(true);
    run.setEnginePaused(false);
    expect(run.paused()).toBe(true);
    run.setGlobeOpen(false);
    expect(run.paused()).toBe(false);
  });
  it('drops held keys on a pause, so a key lifted while paused cannot stick', () => {
    const f = fake();
    const run = createRun(f.env, f.sim);
    run.begin();
    run.key({ key: 'ArrowLeft' }, true);
    run.setGlobeOpen(true);
    run.setGlobeOpen(false);
    run.frame(frame());
    expect(f.sim.inputs.at(-1)).toMatchObject({ left: false });
  });
  it('lets the run end from the card with the globe closed, and does not let a key through while it is open', () => {
    const f = fake();
    const run = createRun(f.env, f.sim);
    run.begin();
    run.setGlobeOpen(true);
    expect(run.key({ key: 'ArrowUp' }, true)).toBe(false);
    // Escape is the globe's then, not the run's.
    expect(run.key({ key: 'Escape' }, true)).toBe(false);
    expect(run.phase()).toBe('playing');
    run.setGlobeOpen(false);
    expect(run.key({ key: 'Escape' }, true)).toBe(true);
    expect(run.phase()).toBe('ready');
  });
});

describe('announcements', () => {
  it('says "Fell in a hole" on a fall', () => {
    const f = fake();
    const run = createRun(f.env, f.sim);
    run.begin();
    f.sim.next = { ...RUNNING, status: 'fell' };
    run.frame(frame());
    expect(f.log).toContain('say:Fell in a hole');
    expect(f.audio.calls).toEqual(['start', 'stop', 'fx:fall']);
    expect(lastView(f).result).toMatchObject({ fell: true, grade: '' });
  });
  it('says the time and grade on a finish, with the breakdown and the best on the card', () => {
    const f = fake();
    const run = createRun(f.env, f.sim);
    run.begin();
    for (let i = 0; i < 61; i += 1) run.frame(frame(1 / 30)); // 2.03 s at 30 Hz
    f.sim.next = { ...RUNNING, status: 'finished' };
    run.frame(frame(1 / 30));
    const result = lastView(f).result;
    expect(result).toMatchObject({ fell: false, time: '0:02.0', newBest: true });
    expect(result?.breakdown).toBe('3 nodes + 40 words + 1 for jumps');
    expect(result?.best).toBe('Best 0:02.0');
    expect(f.log).toContain(`say:Finished in 0:02.0. Grade ${result?.grade}.`);
    expect(f.audio.calls).toContain('fx:finish');
  });
  it('uses the labels it is given', () => {
    const f = fake();
    (f.env as { labels: Record<string, string> }).labels = {
      'game-started': 'Lauf begonnen',
      'game-fell': 'In ein Loch gefallen',
    };
    const run = createRun(f.env, f.sim);
    run.begin();
    expect(f.log).toContain('say:Lauf begonnen');
    f.sim.next = { ...RUNNING, status: 'fell' };
    run.frame(frame());
    expect(f.log).toContain('say:In ein Loch gefallen');
  });
});

describe('the best time', () => {
  it('is saved per surface kind on a finish that beats it, and not on one that does not', () => {
    const f = fake({ kind: 'profile' });
    f.setStored({ profile: 1000 });
    const run = createRun(f.env, f.sim);
    run.begin();
    for (let i = 0; i < 30; i += 1) run.frame(frame(1 / 30));
    f.sim.next = { ...RUNNING, status: 'finished' };
    run.frame(frame(1 / 30));
    expect(f.saved).toEqual([]);
    expect(lastView(f).result).toMatchObject({ newBest: false, best: 'Best 0:01.0' });
    const g = fake({ kind: 'profile' });
    g.setStored({ feed: 1000 });
    const r2 = createRun(g.env, g.sim);
    r2.begin();
    g.sim.next = { ...RUNNING, status: 'finished' };
    r2.frame(frame(1 / 30));
    expect(g.saved).toEqual([{ feed: 1000, profile: 33 }]);
  });
  it('is not recorded for a fall', () => {
    const f = fake();
    const run = createRun(f.env, f.sim);
    run.begin();
    f.sim.next = { ...RUNNING, status: 'fell' };
    run.frame(frame());
    expect(f.saved).toEqual([]);
  });
});

describe('input', () => {
  it('holds a key as a flag and releases it', () => {
    const f = fake();
    const run = createRun(f.env, f.sim);
    run.begin();
    expect(run.key({ key: 'ArrowLeft' }, true)).toBe(true);
    run.key({ key: 'w' }, true);
    run.frame(frame());
    expect(f.sim.inputs.at(-1)).toMatchObject({ left: true, faster: true, right: false, brake: false });
    run.key({ key: 'ArrowLeft' }, false);
    run.frame(frame());
    expect(f.sim.inputs.at(-1)).toMatchObject({ left: false, faster: true });
  });
  it('buffers a hop for a few frames and clears it when it takes', () => {
    const f = fake();
    const run = createRun(f.env, f.sim);
    run.begin();
    run.key({ key: ' ' }, true);
    run.frame(frame());
    expect(f.sim.inputs.at(-1)?.hop).toBe(true);
    // Not taken: it stays for HOP_BUFFER and then lapses.
    for (let i = 0; i < Math.ceil(HOP_BUFFER * 60) + 1; i += 1) run.frame(frame());
    expect(f.sim.inputs.at(-1)?.hop).toBe(false);
    run.key({ key: ' ' }, true);
    f.sim.next = { ...RUNNING, hopped: true };
    run.frame(frame());
    f.sim.next = RUNNING;
    run.frame(frame());
    expect(f.sim.inputs.at(-1)?.hop).toBe(false);
    expect(f.audio.calls).toContain('fx:hop');
  });
  it('ignores a held space bar repeating, and the keys it does not own', () => {
    const f = fake();
    const run = createRun(f.env, f.sim);
    run.begin();
    run.key({ key: ' ' }, true);
    run.frame(frame());
    for (let i = 0; i < 20; i += 1) run.frame(frame());
    run.key({ key: ' ', repeat: true }, true);
    run.frame(frame());
    expect(f.sim.inputs.at(-1)?.hop).toBe(false);
    expect(run.key({ key: 'q' }, true)).toBe(false);
    expect(run.key({ key: 'a', ctrlKey: true }, true)).toBe(false);
  });
  it('takes touch controls like keys', () => {
    const f = fake({ coarse: true });
    const run = createRun(f.env, f.sim);
    run.begin();
    run.touch('right', true);
    run.touch('hop', true);
    run.frame(frame());
    expect(f.sim.inputs.at(-1)).toMatchObject({ right: true, hop: true });
    run.touch('right', false);
    run.frame(frame());
    expect(f.sim.inputs.at(-1)).toMatchObject({ right: false });
  });
  it("leaves the keys to the page when no run is on, and lets Escape be the page's", () => {
    const f = fake();
    const run = createRun(f.env, f.sim);
    expect(run.key({ key: 'ArrowUp' }, true)).toBe(false);
    expect(run.key({ key: 'Escape' }, true)).toBe(false);
  });
  it('lets Escape close the finish card', () => {
    const f = fake();
    const run = createRun(f.env, f.sim);
    run.begin();
    f.sim.next = { ...RUNNING, status: 'finished' };
    run.frame(frame());
    expect(run.key({ key: 'Escape' }, true)).toBe(true);
    expect(run.phase()).toBe('ready');
    expect(f.log).toContain('focus:restore:compose');
  });
  it('mutes through the audio and re-renders the overlay with it', () => {
    const f = fake();
    const run = createRun(f.env, f.sim);
    run.begin();
    run.setMuted(true);
    expect(f.audio.mutedNow).toBe(true);
    expect(lastView(f).muted).toBe(true);
  });
});

describe('the timer', () => {
  it('counts game time in tenths, written only when the tenth changes', () => {
    const f = fake();
    const run = createRun(f.env, f.sim);
    run.begin();
    for (let i = 0; i < 7; i += 1) run.frame(frame(1 / 60));
    // Past 0.1 s: one new tenth.
    expect(f.times).toEqual(['0:00.0', '0:00.0', '0:00.1']);
    expect(formatTime(75.34, (n) => String(n))).toBe('1:15.3');
    expect(formatTime(5, (n) => `<${n}>`)).toBe('<0>:<0><5>.<0>');
  });

  it("runs on real time from the frame clock, not on the engine's clamped dt (a slow box still plays at pace)", () => {
    const f = fake();
    const dts: number[] = [];
    const step = f.sim.step.bind(f.sim);
    f.sim.step = (fc, input) => {
      dts.push(fc.dt);
      return step(fc, input);
    };
    const run = createRun(f.env, f.sim);
    run.begin();
    // Five frames 400 ms apart, each carrying the engine's clamped 1/30 s.
    for (let i = 0; i < 5; i += 1) run.frame({ dt: 1 / 30, now: 1000 + i * 400 } as unknown as FrameContext);
    // The first frame after the press has no previous one: it takes the engine's dt; every later one takes 0.4 s.
    expect(dts[0]).toBeCloseTo(1 / 30, 6);
    for (const dt of dts.slice(1)) expect(dt).toBeCloseTo(0.4, 6);
    expect(f.times.at(-1)).toBe('0:01.6');
    // A stall (a debugger, a swapped-out tab) carries at most MAX_FRAME_S.
    run.frame({ dt: 1 / 30, now: 1000 + 4 * 400 + 10_000 } as unknown as FrameContext);
    expect(dts.at(-1)).toBeCloseTo(MAX_FRAME_S, 6);
  });

  it('starts the clock afresh after the globe: the time it was open is not played', () => {
    const f = fake();
    const dts: number[] = [];
    const step = f.sim.step.bind(f.sim);
    f.sim.step = (fc, input) => {
      dts.push(fc.dt);
      return step(fc, input);
    };
    const run = createRun(f.env, f.sim);
    run.begin();
    run.frame({ dt: 1 / 60, now: 1000 } as unknown as FrameContext);
    run.frame({ dt: 1 / 60, now: 1100 } as unknown as FrameContext);
    run.setGlobeOpen(true);
    run.setGlobeOpen(false);
    run.frame({ dt: 0, now: 60_000 } as unknown as FrameContext);
    run.frame({ dt: 1 / 60, now: 60_100 } as unknown as FrameContext);
    expect(dts.map((d) => Math.round(d * 1000))).toEqual([17, 100, 0, 100]);
  });
});

describe('the keys as shortcuts', () => {
  it('maps the reference keys', () => {
    expect(actionFor({ key: 'ArrowUp' })).toBe('faster');
    expect(actionFor({ key: 'W' })).toBe('faster');
    expect(actionFor({ key: 'ArrowDown' })).toBe('brake');
    expect(actionFor({ key: 's' })).toBe('brake');
    expect(actionFor({ key: 'ArrowLeft' })).toBe('left');
    expect(actionFor({ key: 'a' })).toBe('left');
    expect(actionFor({ key: 'ArrowRight' })).toBe('right');
    expect(actionFor({ key: 'D' })).toBe('right');
    expect(actionFor({ key: ' ' })).toBe('hop');
    expect(actionFor({ key: 'Escape' })).toBe('quit');
    expect(actionFor({ key: 'x' })).toBeNull();
    expect(keyName({ key: ' ' })).toBe('space');
    expect(isStartKey({ key: 'ArrowUp' })).toBe(true);
    expect(isStartKey({ key: 'ArrowDown' })).toBe(false);
  });
  it('is declared as game:spine-run shortcuts that the conflict check sees and finds clean', async () => {
    const reg = await import('@/lib/shortcuts/registry');
    const off = reg.registerShortcuts(spineRunShortcuts());
    try {
      const ids = BINDINGS.map((b) => b.id);
      const mine = reg.ALL_SHORTCUTS().filter((s) => ids.includes(s.id));
      expect(mine).toHaveLength(BINDINGS.length);
      expect(mine.every((s) => s.scope === SCOPE && s.ns === 'flyover-game' && s.labelKey.startsWith('game-'))).toBe(
        true,
      );
      expect(reg.findShortcutConflicts().filter((c) => ids.includes(c.a.id) || ids.includes(c.b.id))).toEqual([]);
      expect(reg.shortcutsForScope(SCOPE).map((s) => s.id)).toEqual(expect.arrayContaining(ids));
      expect(reg.shortcutsForScope('feed').map((s) => s.id)).not.toContain('spine-run.hop');
    } finally {
      off();
    }
    expect(reg.ALL_SHORTCUTS().some((s) => s.id.startsWith('spine-run.'))).toBe(false);
  });
});
