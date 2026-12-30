/**
 * Runs of Slice It played by the TypeScript `GameEngine`, for the Rust one to repeat (`scripts/web-rs/traces.ts`,
 * `tests/traces.rs`). Time, the audio position and `Math.random` are the trace's own. A bot presses near the notes, far
 * from them, twice, late in being heard of and not at all, under every modifier and both offsets; every other call of
 * the engine comes up too. The first act of a game compares the pure rules and the stored settings.
 */
import { registerHooks } from 'node:module';
import * as React from 'react';

type Fx = unknown[];
const world = {
  now: 1000,
  at: 0,
  render: 0,
  duration: 0,
  fx: [] as Fx[],
  storage: new Map<string, string>(),
};
Object.assign(globalThis, { __sliceFx: world.fx });
Object.defineProperty(globalThis, 'localStorage', {
  configurable: true,
  value: {
    getItem: (key: string) => world.storage.get(key) ?? null,
    setItem: (key: string, value: string) => void world.storage.set(key, value),
    removeItem: (key: string) => void world.storage.delete(key),
  },
});
Object.defineProperty(globalThis.navigator, 'vibrate', {
  configurable: true,
  value: (ms: number) => world.fx.push(['vibrate', ms]),
});
globalThis.performance.now = () => world.now;
// `useRunSummary` outside React: it only reads the store.
Object.assign((React as unknown as { default: object }).default, {
  useSyncExternalStore: (_: unknown, get: () => unknown) => get(),
  useCallback: (fn: unknown) => fn,
  useDebugValue: () => {},
});
registerHooks({
  load: (url, context, next) =>
    url.endsWith('/features/slice-it/engine/net/client.ts')
      ? {
          format: 'module',
          shortCircuit: true,
          source: `export const reportScore = (r) => globalThis.__sliceFx.push(['score', r]);
                   export const reportFinish = (r) => globalThis.__sliceFx.push(['finish', r]);`,
        }
      : next(url, context),
});

// zustand's `persist` asks for `window.localStorage` as the store is made, and only then.
Object.assign(globalThis, { window: { localStorage: globalThis.localStorage } });
const store = await import('@features/slice-it/engine/store');
delete (globalThis as { window?: unknown }).window;
const { AudioManager } = await import('@/lib/audio/AudioManager');
const { GameEngine } = await import('@features/slice-it/engine/engine');
const C = await import('@features/slice-it/engine/constants');
const mods = await import('@features/slice-it/engine/modifiers');
const scoring = await import('@features/slice-it/engine/scoring');
const integrity = await import('@features/slice-it/engine/integrity');
const pools = await import('@features/slice-it/engine/pools');
const drill = await import('@features/slice-it/engine/drill');
const course = await import('@features/slice-it/engine/course');
const session = await import('@features/slice-it/engine/session');
const nested = await import('@features/slice-it/engine/nested-chart');
const replay = await import('@features/slice-it/engine/replay');
const input = await import('@features/slice-it/engine/input');
const pool = await import('@features/slice-it/engine/hit-sound-pool');
const { useRunSummary: runSummary } = await import('@features/slice-it/engine/useSubmitScore');
const { useSliceItStore } = store;

const audio = AudioManager.getInstance() as unknown as Record<string, unknown>;
Object.assign(audio, {
  stop: () => {
    world.at = world.render = 0;
    world.fx.push(['stop']);
  },
  pause: () => world.fx.push(['pause']),
  play: (lead = 0) => world.fx.push(['play', lead]),
  seek: (seconds: number) => {
    world.at = world.render = Math.max(0, Math.min(seconds, world.duration || seconds));
    world.fx.push(['seek', seconds]);
  },
  setPlaybackRate: (rate: number) => world.fx.push(['rate', rate]),
  getCurrentTime: () => world.at,
  getRenderPosition: () => world.render,
  getDuration: () => world.duration,
  getContext: () => ({ currentTime: 0 }),
  loadFromBuffer: () => {},
  preloadHitSound: (url: string) => {
    world.fx.push(['preload', url]);
    return Promise.resolve();
  },
  playHitSoundFile: (url: string, volume: number, pitch: number) =>
    world.fx.push(['file', url, Math.max(0, Math.min(1, volume)), pitch]),
  playSfX: (freq: number, _type: string, duration: number, volume: number) =>
    world.fx.push(['sfx', freq, duration, volume]),
  scheduleSfx: (freq: number, type: string, duration: number, volume: number, when: number) => {
    if (when >= 0) world.fx.push(['tick', freq, type, duration, volume, when]);
  },
});

/* ─── Chance ─────────────────────────────────────────────────────────────── */

function mulberry(seed: number) {
  let h = seed | 0;
  return () => {
    h = (h + 0x6d2b79f5) | 0;
    let t = Math.imul(h ^ (h >>> 15), 1 | h);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}
type Random = () => number;
const upTo = (r: Random, n: number) => Math.floor(r() * n);
const pick = <T>(r: Random, from: readonly T[]) => from[upTo(r, from.length)]!;
const chance = (r: Random, p: number) => r() < p;
const between = (r: Random, a: number, b: number) => a + r() * (b - a);

/* ─── Charts and settings ────────────────────────────────────────────────── */

type Note = Record<string, unknown> & { id: string; time: number; type: string; lane: number; duration?: number };

function notes(r: Random, count: number, steady: boolean): Note[] {
  const out: Note[] = [];
  let time = chance(r, 0.2) ? 0 : between(r, 0, 2);
  for (let i = 0; i < count; i++) {
    const kind = steady ? r() * 0.66 : r();
    const type =
      kind < 0.62
        ? 'STANDARD'
        : kind < 0.82
          ? 'LONG'
          : kind < 0.88
            ? 'BOMB'
            : kind < 0.91
              ? 'SILENT'
              : kind < 0.94
                ? 'SPEED'
                : kind < 0.97
                  ? 'SWITCH'
                  : 'MOVING';
    const note: Note = {
      id: type === 'BOMB' && chance(r, 0.5) ? `mine:${i}` : chance(r, 0.01) && i ? 'n0' : `n${i}`,
      time: chance(r, 0.5) ? time : Math.round(time * 1000) / 1000,
      type,
      lane: upTo(r, 2),
    };
    if (type === 'LONG' && chance(r, 0.93)) note.duration = chance(r, 0.03) ? 0 : between(r, 0.05, 1.5);
    if (chance(r, 0.5)) note.sound = pick(r, ['low', 'mid', 'high']);
    if (chance(r, 0.4)) note.quant = 1 + upTo(r, 4);
    if (type === 'SPEED' && chance(r, 0.5)) note.speedMultiplier = 1.5;
    out.push(note);
    // Chords, streams and rests.
    time += steady ? between(r, 0.2, 0.5) : chance(r, 0.08) ? 0 : chance(r, 0.6) ? between(r, 0.08, 0.5) : between(r, 0.5, 1.4);
  }
  // The order a chart is stored in is not promised.
  if (chance(r, 0.15)) out.reverse();
  return out;
}

function chart(r: Random, seed: number, steady: boolean) {
  const all = notes(r, steady ? 60 + upTo(r, 90) : 8 + upTo(r, chance(r, 0.2) ? 150 : 60), steady);
  const sorted = [...all].sort((a, b) => a.time - b.time);
  const tiers: Record<string, Note[]> = {};
  // In the order of their names, which the trace's line writes them in: a chart with neither the difficulty nor
  // `normal` gives the first it has.
  for (const [name, keep] of [
    ['easy', 0.4],
    ['expert', 1],
    ['hard', 0.85],
    ['normal', 0.7],
  ] as const) {
    if (chance(r, 0.85)) tiers[name] = sorted.filter(() => keep === 1 || chance(r, keep));
  }
  return {
    id: `song-${seed}-${upTo(r, 1e6)}${chance(r, 0.05) ? '-é𝄞' : ''}`,
    name: 'Name',
    artist: 'Artist',
    audioUrl: '/a.ogg',
    bpm: chance(r, 0.15) ? 0 : between(r, 60, 220),
    slices: chance(r, 0.5) ? all : tiers,
  };
}

function modifiers(r: Random) {
  const m: Record<string, unknown> = { ...mods.DEFAULT_MODIFIERS };
  const calm = chance(r, 0.3);
  for (const [key, p] of [
    ['invisible', 0.15],
    ['bombs', 0.25],
    ['switching', 0.25],
    ['spin', 0.1],
    ['strictTiming', 0.2],
    ['oneTrack', 0.12],
    ['healthGauge', 0.35],
    ['suddenDeath', 0.1],
    ['lenientTiming', 0.15],
    ['perfectionist', 0.08],
    ['noFail', 0.08],
    ['assist', 0.05],
    ['sRandom', 0.25],
    ['tapHolds', 0.12],
  ] as const)
    m[key] = !calm && chance(r, p);
  m.speed = calm ? 1 : pick(r, [0.5, 0.7, 1, 1, 1, 1.3, 1.5, 2]);
  m.difficulty = pick(r, C.DIFFICULTIES);
  // A blob from before a field existed.
  if (chance(r, 0.1)) for (const key of ['lenientTiming', 'perfectionist', 'noFail', 'sRandom', 'tapHolds']) delete m[key];
  return (chance(r, 0.85) ? mods.applyExclusions(m as never) : m) as unknown as typeof mods.DEFAULT_MODIFIERS;
}

function settings(r: Random) {
  return {
    audioOffset: chance(r, 0.4) ? 0 : upTo(r, 601) - 300,
    inputOffset: chance(r, 0.5) ? 0 : upTo(r, 201) - 100,
    volume: chance(r, 0.6) ? 100 : upTo(r, 101),
    musicVolume: chance(r, 0.6) ? 100 : upTo(r, 101),
    sfxVolume: chance(r, 0.6) ? 80 : upTo(r, 101),
    hitSound: pick(r, ['default', 'default', 'random', 'tick.wav', 'all purpose clap.wav']),
    metronome: chance(r, 0.15),
    assistTick: chance(r, 0.15),
    showJudgementsBelow: pick(r, ['MARVELOUS', 'MARVELOUS', 'PERFECT', 'GREAT', 'MISS', 'nonsense']),
    modifiers: modifiers(r),
  };
}

const DEFAULTS = useSliceItStore.getState();
const options = useSliceItStore.persist.getOptions();
const persisted = () => JSON.parse(JSON.stringify(options.partialize!(useSliceItStore.getState() as never)));

/* ─── The pure rules ─────────────────────────────────────────────────────── */

const RESULTS = ['MARVELOUS', 'PERFECT', 'GREAT', 'GOOD', 'BAD', 'MISS'] as const;

/** A stored blob of some version, with keys dropped, added and replaced. */
function blob(r: Random) {
  useSliceItStore.setState({
    ...DEFAULTS,
    ...settings(r),
    keybinds: { lane1: pick(r, ['ArrowLeft', 'KeyD']), lane2: 'ArrowRight' },
    extraBinds: [chance(r, 0.5) ? ['KeyF'] : [], []],
    lanePalette: pick(r, ['default', 'mono']),
    backdrop: pick(r, ['pulse', 'none', 'bars']),
    effectIntensity: between(r, 0, 1),
    linePosition: between(r, 0.08, 0.4),
    scrollSpeed: pick(r, [0.5, 1, 1.7, 3]),
    scrollMode: pick(r, ['constant', 'bpm']),
    visibilityMode: pick(r, ['fadeOut', 'fadeIn', 'flashlight', 'laneCover']),
    comboPosition: pick(r, ['center', 'left', 'hidden']),
    modifierPresets: chance(r, 0.3) ? [{ id: 'x1', name: 'Mine', modifiers: modifiers(r) }] : [],
  });
  const state = persisted() as Record<string, unknown>;
  const version = chance(r, 0.4) ? 10 : 1 + upTo(r, 10);
  if (version < 10) {
    state.userName = 'op';
    if (chance(r, 0.5)) state.mirror = true;
    for (const key of Object.keys(state))
      if (key !== 'keybinds' && chance(r, 0.25)) delete state[key];
    if (version < 3 && state.modifiers && chance(r, 0.7))
      delete (state.modifiers as Record<string, unknown>).healthGauge;
  } else if (chance(r, 0.3)) {
    delete state[pick(r, Object.keys(state))];
  }
  if (chance(r, 0.3)) state.later = { a: [1, 'two'] };
  return { state, version };
}

function pure(r: Random, map: ReturnType<typeof chart>) {
  const a = modifiers(r);
  const combo = upTo(r, 1500);
  const offset = chance(r, 0.3)
    ? pick(r, Object.values(C.HIT_WINDOWS)) * pick(r, [1, 0.7, 1.4, 2, -1])
    : between(r, -0.5, 0.5);
  const seconds = between(r, -5, 400);
  const tiers = Array.isArray(map.slices) ? null : (map.slices as never);
  const sections = Array.from({ length: 4 }, (_, i) => ({ start: i * 8, end: (i + 1) * 8 }));
  const log = Array.from({ length: 60 }, () => ({
    time: between(r, 0, 32),
    result: pick(r, RESULTS),
    offset: between(r, -50, 50),
  }));
  const curveLog = log.map((e, i) => ({ time: e.time, score: i * 100 })).sort((x, y) => x.time - y.time);
  const mode = pick(r, ['warmup', 'endless', 'marathon', 'timeAttack'] as const);
  const rating = between(r, -3, 25);
  let run = session.startSession(mode, rating);
  const ids = Array.from({ length: 9 }, (_, i) => `c${i}`);
  const charts = ids.map((id) => ({ id, rating: chance(r, 0.2) ? null : between(r, 1, 20) }));
  const played: (string | null)[] = [];
  const turns = Array.from({ length: 6 }, () => ({
    accuracy: between(r, 0.8, 1),
    cleared: chance(r, 0.8),
    score: upTo(r, 9999),
    duration: between(r, 30, 300),
  }));
  for (const turn of turns) {
    const next = session.pickNextChart(run, charts, 'seed');
    played.push(next);
    run = session.advanceSession(run, next ?? 'x', turn, { timeLimit: 600 });
  }
  let courseState = course.startCourse(['a', 'b', 'c']);
  const outcomes: unknown[] = [];
  const songs = Array.from({ length: 3 }, () => ({
    score: upTo(r, 999),
    health: upTo(r, 101),
    maxCombo: upTo(r, 99),
  }));
  for (const song of songs) {
    const out = course.advance(courseState, song);
    outcomes.push(out);
    if (out.status !== 'continue') break;
    courseState = out.state;
  }
  const startRate = between(r, 0.3, 1.1);
  let drilling = drill.startDrill(sections[1] as never, startRate);
  const accuracies = Array.from({ length: 8 }, () => between(r, 0.7, 1));
  const drills = accuracies.map((accuracy) => (drilling = drill.advanceDrill(drilling, accuracy)));
  const raw = pick(r, [
    null,
    'x',
    [],
    {},
    { speed: between(r, -1, 4), difficulty: pick(r, ['easy', 'nope', 3]), bombs: pick(r, [true, 1, 'true']) },
    a,
    { ...a, switching: true, oneTrack: true, noFail: true, suddenDeath: true },
  ]);
  const claim = {
    score: upTo(r, 2e6),
    accuracy: r(),
    maxCombo: upTo(r, 300),
    notesResolved: upTo(r, 300),
    chartNotes: upTo(r, 300),
    durationSeconds: between(r, 0, 300),
    modifiers: a,
  };
  const stored = blob(r);
  // What zustand makes of it: migrated when the version differs, then over the defaults, then `partialize`.
  const migrated =
    stored.version === 10 ? stored.state : options.migrate!(structuredClone(stored.state), stored.version);
  useSliceItStore.setState({ ...DEFAULTS, ...(migrated as object) });
  const read = { ...(migrated as Record<string, unknown>), ...persisted() };
  const scrollSpeed = pick(r, [0.5, 1, 1.3, 3]);
  const act = {
    pure: {
      modifiers: a,
      combo,
      offset,
      seconds,
      sections,
      log: log.map((e) => [e.time, RESULTS.indexOf(e.result), e.offset]),
      curve: curveLog.map((e) => [e.time, e.score]),
      raw: JSON.stringify(raw),
      claim,
      blob: JSON.stringify(stored),
      scrollSpeed,
      bpm: map.bpm,
      rate: between(r, 0.3, 1.1),
      clock: upTo(r, 2e12),
      mode,
      rating,
      ratings: charts.map((c) => c.rating),
      turns,
      course: songs,
      startRate,
      drills: accuracies,
    },
  };
  const p = act.pure;
  const scale = scoring.timingScale(a);
  const result = scoring.judge(offset, scale);
  const verdict = integrity.checkConsistency(claim);
  const state = {
    scale,
    result,
    multiplier: [scoring.calculateScoreMultiplier(a), scoring.calculateScoreMultiplier(a, { gaugeBroken: true })],
    points: scoring.pointsFor(result, combo, scoring.calculateScoreMultiplier(a)),
    grade: scoring.gradeFor(Math.abs(offset) * 2),
    above: scoring.nextGradeAbove(Math.abs(offset) * 2)?.grade ?? null,
    allowed: scoring.missesAllowedFor(combo * 37, combo % 90, combo % 200, 0.9),
    ceiling: [scoring.maxPlausibleScore(seconds, a), scoring.maxPlausibleCombo(seconds)],
    verdict,
    elapsed: integrity.checkElapsed({ elapsedMs: combo * 200, durationSeconds: seconds, speed: a.speed }),
    timing: integrity.checkTiming({ samples: combo % 60, meanMs: offset * 900, stdDevMs: Math.abs(offset) * 20 }),
    pool: [pools.poolOf(a), pools.poolOfStoredRow({ modifiers: a, speedMod: scrollSpeed })],
    normal: mods.normalizeModifiers(raw),
    unranked: mods.unrankedReason(a, combo % 2 === 0),
    active: mods.activeModifierKeys(a),
    ranked: mods.isRankedModifierSet(a),
    lobby: mods.forMultiplayer(a),
    alpha: (['fadeOut', 'fadeIn', 'flashlight', 'laneCover'] as const).map((mode) =>
      mods.visibilityAlpha(Math.abs(offset) * 2, mode, p.rate - 0.3),
    ),
    drills,
    nextRate: [drill.nextRate(p.rate, true), drill.nextRate(p.rate, false)],
    worst: drill.worstSection(log, sections as never),
    breakdown: drill.sectionBreakdown(log, sections as never),
    sampled: drill.sampleCurve(curveLog, Math.abs(seconds) / 10),
    pace: drill.paceAgainst(drill.sampleCurve(curveLog, 32), seconds / 10, combo),
    played,
    session: run,
    outcomes,
    weekly: session.weeklyModifierKeys(`2026-W${combo % 53}`),
    week: session.weekKeyOf(new Date(p.clock)),
    trimmed: nested.trimToDifficulty(map as never, a.difficulty).slices,
    packed: tiers ? nested.packNested(tiers) : null,
    unpacked: tiers && nested.packNested(tiers) ? nested.unpackAll(nested.packNested(tiers)!) : null,
    seed: replay.replaySeed(map.id, a),
    fromReplay: replay.modsFromReplay(replay.replayMods(a)),
    ghosting: input.suggestGhostSafe(['Space']),
    lanes: ['ArrowLeft', 'KeyF', 'KeyD', 'q'].map((key) =>
      input.laneForKey({ lane1: 'KeyD', lane2: 'ArrowLeft' }, [['KeyF'], ['KeyD']], key),
    ),
    preload: pool.hitSoundPreloadList(pick(mulberry(combo), ['default', 'random', 'tick.wav', ''])),
    approach: [store.approachSeconds(map.bpm, scrollSpeed, 'bpm'), store.approachSeconds(map.bpm, scrollSpeed, 'constant')],
    window: store.reactionWindowMs(store.approachSeconds(map.bpm, scrollSpeed, 'bpm'), p.rate - 0.3),
    gain: [store.musicGain(seconds, combo % 130), store.sfxGain(combo % 100, seconds)],
    stored: { state: read, version: 10 },
  };
  return [act, state] as const;
}

/* ─── A run ──────────────────────────────────────────────────────────────── */

export function* trace(seed: number): Generator<[act: unknown, state: unknown] | [start: unknown]> {
  const r = mulberry(seed * 7919 + 13);
  // One game in six is a good player's long chain: combos, milestones and what breaks them.
  const steady = seed % 6 === 0;
  const map = chart(r, seed, steady);
  const chosen = settings(r);
  const dice = upTo(r, 1e9);
  const set = {
    multiplayer: chance(r, 0.2),
    autoplay: chance(r, 0.07),
    practice: chance(r, 0.12),
    haptics: pick(r, [null, 0.7, 0.7, 1, 0.3]),
    runToken: chance(r, 0.5) ? 'token' : null,
    playingChart:
      chance(r, 0.2) ? { id: 'chart', name: 'C', status: pick(r, ['public', 'ranked', 'draft']), noteCount: 9 } : null,
  };
  // The game before this one must leave nothing behind.
  world.storage.clear();
  const [pureAct, pureState] = pure(r, map);
  useSliceItStore.setState({ ...DEFAULTS, ...chosen, ...(set as object), status: 'PLAYING' });
  world.storage.set('rmh:haptics:enabled', set.haptics === null ? '0' : '1');
  world.storage.set('rmh:haptics:intensity', String(set.haptics ?? 0.7));
  Math.random = mulberry(dice);
  world.now = between(r, 100, 100000);
  world.at = world.render = 0;
  world.duration = 0;
  yield [{ map, settings: persisted(), dice, ...set }];
  yield [pureAct, pureState];

  const engine = new GameEngine();
  const inner = engine as unknown as {
    activeHolds: Map<number, Note>;
    slices: Note[];
    replayInput: unknown;
  };
  world.fx.length = 0;

  const snapshot = (whole: boolean) => {
    const run = useSliceItStore.getState();
    const slices = engine.getSlices() as unknown as Note[];
    const ring = engine.getRecentOffsets();
    const summary = runSummary(set.multiplayer, engine);
    const { getReplay, ...body } = summary ?? {};
    const state = {
      state: engine.getState(),
      stats: engine.getRunStats(),
      timing: engine.getTimingStats(),
      enough: engine.getTimingSummary(),
      offsets: Array.from(ring.offsets).filter((_, i) => ring.times[i] !== 0),
      times: Array.from(ring.times).filter((t) => t !== 0),
      run: {
        status: run.status,
        songId: run.songId,
        score: run.score,
        combo: run.combo,
        maxCombo: run.maxCombo,
        accuracy: run.accuracy,
        multiplier: run.multiplier,
        isPaused: run.isPaused,
      },
      fx: world.fx.splice(0),
      feedback: engine.feedbackQueue,
      comboBreak: engine.getComboBreak(),
      milestone: engine.getComboMilestone(),
      processed: slices.map((s) => (engine.getProcessedSliceIds().has(s.id) ? '1' : '0')).join(''),
      hits: slices.flatMap((s, i) => (s.hit || s.hitTime !== undefined ? [[i, !!s.hit, s.hitTime ?? null]] : [])),
      holds: Array.from(inner.activeHolds, ([lane, slice]) => [lane, slices.indexOf(slice)]),
      replay: [engine.getReplayStats().count, engine.getReplayStats().truncated],
      log: engine.getReplayLog(),
      unrankable: engine.isUnrankable(),
      summary: summary ? { body, replay: getReplay?.() ?? null } : null,
      slices: whole ? slices : null,
      targets: [engine.getTargetedSlice(0), engine.getTargetedSlice(1)].map((s) =>
        s ? slices.indexOf(s as unknown as Note) : null,
      ),
    };
    return structuredClone(state);
  };

  /** The clock as the act says, then the call. */
  const call = (op: string, args: Record<string, unknown> = {}, whole = false) => {
    const act = { [op]: { now: world.now, at: world.at, render: world.render, duration: world.duration, ...args } };
    const e = engine as unknown as Record<string, (...a: unknown[]) => void>;
    switch (op) {
      case 'load':
        void engine.loadMap(map as never, {} as AudioBuffer);
        break;
      case 'setup':
        engine.setMultiplayer(set.multiplayer);
        engine.setAutoplay(set.autoplay);
        engine.setPractice(set.practice, args.loop as never);
        break;
      case 'press':
        engine.submitInput(args.lane as number, (args.pressed as number | null) ?? undefined);
        break;
      case 'release':
        engine.submitRelease(args.lane as number);
        break;
      case 'reset':
        engine.reset((args.health as number | null) ?? undefined);
        break;
      case 'seek':
        engine.seek(args.to as number);
        break;
      case 'unpause':
        useSliceItStore.setState({ isPaused: false });
        break;
      case 'status':
        useSliceItStore.setState({ status: args.to as 'MENU' });
        break;
      case 'replaySelf':
        engine.loadReplay(engine.getReplayLog());
        engine.reset();
        break;
      case 'advanceReplay':
        engine.advanceReplay(args.to as number);
        break;
      case 'seekReplay':
        engine.seekReplay(args.to as number);
        break;
      default:
        e[op]!.call(engine);
    }
    return [act, snapshot(whole)] as [unknown, unknown];
  };

  yield call('load', {}, true);
  const slices = engine.getSlices() as unknown as Note[];
  const end = slices.length ? Math.max(...slices.map((s) => s.time + (s.duration ?? 0))) : 4;
  const duration = chance(r, 0.05) ? 0 : end * between(r, 0.8, 1.15) + 0.2;
  const loop = set.practice && chance(r, 0.7) ? { start: between(r, 0, end / 2), end: between(r, end / 3, end) } : null;
  yield call('setup', { loop });
  yield call('start');

  const rate = chosen.modifiers.speed;
  const offsets = (chosen.audioOffset + chosen.inputOffset) / 1000;
  /** How well this player plays, seconds. */
  const sloppy = (steady ? 0.012 : pick(r, [0.004, 0.012, 0.03, 0.08, 0.2])) * rate;
  const attentive = steady ? 0.995 : pick(r, [1, 0.99, 0.9, 0.6]);
  let position = -C.LEAD_IN_SECONDS;
  const latency = chance(r, 0.5) ? 0 : between(r, 0, 0.2);
  world.duration = duration;

  /** Moves the clock to where the judge would see `to`. */
  const goto = (to: number) => {
    const step = to - position;
    world.now += chance(r, 0.02) ? 0 : (Math.abs(step) / rate) * 1000;
    position = to;
    world.at = position + offsets;
    world.render = world.at + latency;
  };
  const aimed = new Set<number>();
  const releases = new Map<number, number>();
  let practiced = 0;

  for (let step = 0; step < (steady ? 2500 : 900); step++) {
    if (useSliceItStore.getState().status !== 'PLAYING') break;
    const frame = position + (chance(r, 0.02) ? between(r, 0.2, 1.5) : between(r, 0.004, 0.12)) * rate;

    // The next thing a hand does before the next frame.
    let next: { time: number; press?: number; release?: number; delay: number } | null = null;
    for (const [i, slice] of (slices as Note[]).entries()) {
      if (slice.time > frame + 0.3) break;
      if (aimed.has(i) || engine.getProcessedSliceIds().has(slice.id)) continue;
      const lane = slice.type === 'SWITCH' ? 1 - slice.lane : slice.lane;
      const exact = chance(r, steady ? 0.01 : 0.05) ? pick(r, Object.values(C.HIT_WINDOWS)) * engine.getTimingScale() : null;
      const error = exact === null ? (r() + r() + r() - 1.5) * sloppy : exact * pick(r, [1, -1]);
      const time = slice.time + error;
      if (time > frame) continue;
      aimed.add(i);
      const wants = slice.type === 'BOMB' ? chance(r, 0.15) : chance(r, attentive);
      if (!wants) continue;
      next = {
        time: Math.max(position, time),
        press: chance(r, steady ? 0.003 : 0.04) ? 1 - lane : lane,
        delay: chance(r, 0.4) ? 0 : chance(r, 0.9) ? between(r, 0, 0.03) : between(r, -0.02, 0.3),
      };
      break;
    }
    for (const [lane, slice] of inner.activeHolds) {
      if (!releases.has(lane)) {
        const late = chance(r, 0.1) ? 9 : (r() + r() - 1) * sloppy * 3;
        releases.set(lane, slice.time + (slice.duration ?? 0) + late);
      }
      const at = releases.get(lane)!;
      if (at <= frame && (!next || at < next.time)) next = { time: Math.max(position, at), release: lane, delay: 0 };
    }

    if (next?.press !== undefined) {
      // The judge takes the dispatch delay off again, up to 100 ms.
      goto(next.time + Math.max(0, Math.min(next.delay, 0.1)));
      const pressed = next.delay === 0 && chance(r, 0.3) ? null : world.now - next.delay * 1000;
      yield call('press', { lane: next.press, pressed });
      if (chance(r, steady ? 0.005 : 0.05)) {
        world.now += between(r, 0, 80);
        yield call('press', { lane: next.press, pressed: world.now });
      }
      continue;
    }
    if (next?.release !== undefined) {
      goto(next.time);
      releases.delete(next.release);
      yield call('release', { lane: next.release });
      continue;
    }

    goto(frame);
    yield call('update');
    for (const lane of releases.keys()) if (!inner.activeHolds.has(lane)) releases.delete(lane);
    if (set.practice && engine.getPracticeLoop() && position >= engine.getPracticeLoop()!.end) {
      position = engine.getPracticeLoop()!.start - offsets;
      aimed.clear();
      if (++practiced > 3) break;
    }

    // What else happens to a run.
    const odd = steady ? r() * 40 : r();
    if (odd < 0.012) yield call('press', { lane: upTo(r, 2), pressed: world.now });
    else if (odd < 0.016) yield call('release', { lane: upTo(r, 2) });
    else if (odd < 0.02) {
      yield call('pause');
      yield call('update');
      yield call('press', { lane: 0, pressed: null });
      yield call('resume');
    } else if (odd < 0.023) {
      const to = position + between(r, -1, 6);
      yield call('seek', { to });
      position = Math.max(0, Math.min(Math.max(0, to), duration || to)) - offsets;
    } else if (odd < 0.025) {
      yield call('reset', { health: pick(r, [null, 30, 250, -5]) }, true);
      yield call('start');
      position = -C.LEAD_IN_SECONDS;
      aimed.clear();
      releases.clear();
    } else if (odd < 0.026) {
      yield call('status', { to: 'MENU' });
      yield call('update');
      yield call('resume');
      yield call('status', { to: 'PLAYING' });
    }
  }
  // Past the end of the track.
  if (chance(r, 0.6)) {
    goto(Math.max(position, duration) + between(r, -0.3, 0.5));
    yield call('update', {}, true);
    goto(duration + 0.6);
    yield call('update', {}, true);
  }

  // What was recorded, watched.
  if (chance(r, 0.35)) {
    yield call('status', { to: 'MENU' });
    yield call('replaySelf', {}, true);
    let watched = 0;
    for (let i = 0; i < 40 && watched < end; i++) {
      watched += between(r, 0.05, end / 10);
      world.now += 16;
      if (chance(r, 0.08)) yield call('seekReplay', { to: between(r, 0, end) }, true);
      else if (chance(r, 0.05)) {
        yield call('pause');
        yield call('advanceReplay', { to: watched });
        yield call('seekReplay', { to: watched }, true);
        yield call('unpause');
      } else yield call('advanceReplay', { to: watched });
    }
    yield call('seekReplay', { to: end + 2 }, true);
  }
}
