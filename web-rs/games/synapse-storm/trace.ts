/**
 * Runs of Synapse Storm played by the TypeScript engine, for the Rust one to repeat (`scripts/web-rs/traces.ts`). The
 * engine is a React hook: it is called here with a dispatcher that only keeps what it is given, and its two timers, the
 * clock and `Math.random` are in this file's hands. One in four is a match, with the hub's seed; one in four a training
 * storm; some have assists. Between the play, single puzzles of both generators are asked for, so that every kind and
 * variant comes up, and one act in ten is blind.
 */
import * as React from 'react';
import { useGameEngine as gameEngine } from '@features/synapse-storm/engine/engine';
import { generatePuzzle, resetPuzzleCounter } from '@features/synapse-storm/engine/generator';
import {
  deterministicPosition,
  generatePuzzleDeterministic,
  getSpawnTimeForIndex,
} from '@features/synapse-storm/engine/deterministic';
import { soundManager } from '@features/synapse-storm/engine/sounds';
import { synapseStormMusic } from '@features/synapse-storm/engine/music';
import { NO_ASSIST_FLAGS, type SynapseAssistFlags } from '@features/synapse-storm/engine/assist-profile';
import type { GameState, PuzzleCategory } from '@features/synapse-storm/engine/types';
import { mulberry32 } from '@/lib/core/rng';

/** React's own place for the hooks' dispatcher: a hook called with one of ours keeps its state in plain variables. */
const internals = (React as unknown as Record<string, { H: unknown }>)
  .__CLIENT_INTERNALS_DO_NOT_USE_OR_WARN_USERS_THEY_CANNOT_UPGRADE!;

type Said = unknown;
let said: Said[] = [];

const sounds: [name: string, word: string][] = [
  ['startGame', 'Start'],
  ['spawn', 'Spawn'],
  ['priority', 'Priority'],
  ['expire', 'Expire'],
  ['gameOver', 'GameOver'],
  ['solve', 'Solve'],
  ['wrong', 'Wrong'],
];

/** The sounds and the music only say their names here. */
function listen() {
  const saved: (() => void)[] = [];
  const set = (on: object, name: string, to: unknown) => {
    const object = on as Record<string, unknown>;
    const was = object[name];
    object[name] = to;
    saved.push(() => (object[name] = was));
  };
  for (const [name, word] of sounds) set(soundManager, name, () => said.push(word));
  set(soundManager, 'combo', (n: number) => said.push({ Combo: n }));
  set(soundManager, 'init', () => {});
  set(soundManager, 'ambient', () => {});
  set(synapseStormMusic, 'play', () => said.push('MusicPlay'));
  set(synapseStormMusic, 'stop', () => said.push('MusicStop'));
  set(synapseStormMusic, 'setVolume', () => {});
  return () => saved.forEach((undo) => undo());
}

interface Mp {
  seed: number;
  startAt: number;
}

/** The hook, and what it keeps and waits for. */
function mount(mp: Mp | null, assist: SynapseAssistFlags) {
  let state: GameState;
  let spawn: (() => void) | null = null;
  let tick: (() => void) | null = null;
  let delay: number | null = null;
  const was = internals.H;
  internals.H = {
    useState: (initial: GameState) => {
      state = initial;
      return [initial, (next: GameState) => (state = next)];
    },
    useRef: (current: unknown) => ({ current }),
    useCallback: (fn: unknown) => fn,
    useEffect: (fn: () => void) => void fn(),
  };
  const report = (word: string) => (stats: unknown) => said.push({ [word]: stats });
  let engine: ReturnType<typeof gameEngine>;
  try {
    engine = gameEngine(
      mp ? 'multiplayer' : 'singleplayer',
      mp
        ? {
            matchSeed: mp.seed,
            matchStartAt: mp.startAt,
            onScoreUpdate: report('Score'),
            onGameOver: report('Finished'),
          }
        : undefined,
    );
  } finally {
    internals.H = was;
  }
  engine.configureAssist(assist);

  /** Runs `act` at `now`, with these draws and this hour. */
  const at = <T>(now: number, hour: number, dice: () => number, act: () => T): T => {
    const real = {
      now: Date.now,
      random: Math.random,
      hours: Date.prototype.getHours,
      timeout: globalThis.setTimeout,
      interval: globalThis.setInterval,
      clearTimeout: globalThis.clearTimeout,
      clearInterval: globalThis.clearInterval,
    };
    const restore = listen();
    Date.now = () => now;
    Math.random = dice;
    Date.prototype.getHours = () => hour;
    Object.assign(globalThis, {
      setTimeout: (fn: () => void, ms: number) => {
        spawn = fn;
        delay = ms;
        return 1;
      },
      setInterval: (fn: () => void, ms: number) => {
        if (ms === 100) tick = fn;
        return 2;
      },
      clearTimeout: () => {},
      clearInterval: () => {},
    });
    try {
      return act();
    } finally {
      Date.now = real.now;
      Math.random = real.random;
      Date.prototype.getHours = real.hours;
      Object.assign(globalThis, {
        setTimeout: real.timeout,
        setInterval: real.interval,
        clearTimeout: real.clearTimeout,
        clearInterval: real.clearInterval,
      });
      restore();
    }
  };

  return {
    engine,
    at,
    state: () => state,
    spawn: () => spawn?.(),
    tick: () => tick?.(),
    /** The wait the last call asked for. */
    delay: () => {
      const asked = delay;
      delay = null;
      return asked;
    },
  };
}

const CATEGORIES: PuzzleCategory[] = [
  'math',
  'pattern',
  'language',
  'spatial',
  'reaction',
  'memory',
  'minigame',
  'fling',
  'meta',
  'powerup',
];

export function* trace(seed: number): Generator<[act: unknown, state: unknown] | [start: unknown]> {
  const pick = mulberry32((seed * 7919 + 13) | 0);
  const upTo = (n: number) => Math.floor(pick() * n);
  let diceState = (seed * 2654435761) | 0;
  // mulberry32, with its state where it can be told.
  const dice = () => {
    diceState = (diceState + 0x6d2b79f5) | 0;
    let t = Math.imul(diceState ^ (diceState >>> 15), 1 | diceState);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };

  let now = 1_800_000_000_000 + seed * 1000;
  const mp: Mp | null = seed % 4 === 0 ? { seed: upTo(2147483647), startAt: now + upTo(50) } : null;
  const assist: SynapseAssistFlags =
    seed % 8 === 3
      ? { ...NO_ASSIST_FLAGS, active: true, clockScale: 0.5 + upTo(5) / 10 }
      : seed % 8 === 7
        ? { ...NO_ASSIST_FLAGS, active: true, frozenTimers: true }
        : NO_ASSIST_FLAGS;
  const training = seed % 4 === 2;

  resetPuzzleCounter();
  said = [];
  const game = mount(mp, assist);

  let custom: PuzzleCategory[] | null = null;
  const view = (dealt: unknown = null, wait: number | null = null) => ({
    run: {
      state: game.state(),
      mp,
      custom,
      assist: mp ? NO_ASSIST_FLAGS : assist,
    },
    said,
    wait,
    dice: diceState,
    dealt,
  });
  yield [view()];

  /** When the spawn timer is due. */
  let due = Infinity;
  const acts = 260 + upTo(120);
  // Kind to one in three: those live long enough for late rules to come up.
  const care = seed % 3 === 0 ? 0.985 : 0.75;

  for (let step = 0; step < acts; step++) {
    said = [];
    const state = game.state();
    const hour = 1 + upTo(12);
    const live = state.activePuzzles.filter((p) => !p.solved && !p.expired);
    const roll = pick();
    let act: unknown;
    let dealt: unknown = null;

    if (state.status !== 'playing' && roll > 0.3) {
      if (state.status === 'gameover' && pick() < 0.3) {
        act = { Menu: { now } };
        game.at(now, hour, dice, () => game.engine.returnToMenu());
      } else {
        custom = training ? CATEGORIES.filter(() => pick() < 0.35) : null;
        if (custom && !custom.length) custom = ['math'];
        const chosen = custom;
        act = { Start: { now, custom: chosen } };
        game.at(now, hour, dice, () => (chosen ? game.engine.startCustomGame(chosen) : game.engine.startGame()));
      }
    } else if (roll < 0.04) {
      // A puzzle of a match, or when one comes.
      const index = upTo(400) + (pick() < 0.2 ? 0 : 1);
      const mpSeed = upTo(2147483647);
      const difficulty = 1 + pick() * 9;
      const startAt = now;
      act = { Deal: { seed: mpSeed, index, difficulty, startAt } };
      dealt = {
        puzzle: generatePuzzleDeterministic(mpSeed, index, difficulty),
        at: getSpawnTimeForIndex(index % 90, startAt),
        position: deterministicPosition(mpSeed, index),
      };
    } else if (roll < 0.1) {
      const category = CATEGORIES[upTo(CATEGORIES.length)]!;
      const difficulty = 1 + pick() * 9;
      act = { Solo: { now, hour, category, difficulty } };
      const made = game.at(now, hour, dice, () => generatePuzzle(difficulty, [], category, game.state()));
      // Its name has the generator's count, which goes on for the run's own.
      dealt = { puzzle: { ...made, id: '' }, at: 0, position: { x: 0, y: 0 } };
    } else if (roll < 0.14) {
      // Blind: at a puzzle that may not be there, or a timer that was not due.
      const id = mp ? `m-${upTo(30)}` : `puzzle-${upTo(30)}-${now}`;
      const which = upTo(5);
      if (which === 0) {
        act = { Solve: { id, correct: pick() < 0.5, now } };
        game.at(now, hour, dice, () =>
          game.engine.solvePuzzle(id, (act as { Solve: { correct: boolean } }).Solve.correct),
        );
      } else if (which === 1) {
        const any = live[upTo(live.length)]?.id ?? id;
        act = { Skip: { id: any } };
        game.at(now, hour, dice, () => game.engine.skipMemoryPhase(any));
      } else if (which === 2) {
        act = { Spawn: { now, hour } };
        game.at(now, hour, dice, () => game.spawn());
      } else if (which === 3 && pick() < 0.2) {
        act = { End: { now } };
        game.at(now, hour, dice, () => game.engine.endRun());
      } else {
        now += 1000 + upTo(20000);
        act = { Tick: { now } };
        game.at(now, hour, dice, () => game.tick());
      }
    } else if (live.length && roll < 0.14 + (live.length > 2 ? 0.42 : 0.2)) {
      const puzzle = live[upTo(live.length)]!;
      if (puzzle.category === 'memory' && puzzle.memoryPhase === 'show' && pick() < 0.5) {
        act = { Skip: { id: puzzle.id } };
        game.at(now, hour, dice, () => game.engine.skipMemoryPhase(puzzle.id));
      } else {
        const correct = pick() < care;
        act = { Solve: { id: puzzle.id, correct, now } };
        game.at(now, hour, dice, () => game.engine.solvePuzzle(puzzle.id, correct));
      }
    } else if (now >= due) {
      due = Infinity;
      act = { Spawn: { now, hour } };
      game.at(now, hour, dice, () => game.spawn());
    } else {
      now += 100 + upTo(care > 0.9 ? 1500 : 500);
      act = { Tick: { now } };
      game.at(now, hour, dice, () => game.tick());
    }

    const wait = game.delay();
    if (wait !== null) due = now + wait;
    yield [act, view(dealt, wait)];
  }
}
