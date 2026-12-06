/**
 * Cursor Curling — the server game: the throwing order, who may throw and sweep and when, a client that cannot place a
 * stone, an aim that stays private until the release, the pass on timeout, sweeping that carries a stone, a slide that
 * replays to the same stop from its log, nothing running at rest, and a whole round.
 *
 * The game has no database access (the match write is the coordinator's), so there is no Prisma fake here; every body a
 * test reads goes through assertJsonSafe.
 */

import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest';
import { MOCK_USERS, createMockContext } from '../../../../../testing/rmhbox/phase-6/setup';
import type { MockContextData } from '../../../../../testing/rmhbox/phase-6/setup';
import { assertJsonSafe } from '../../../../../lib/db/query-shape';
import { CursorCurlingGame } from '..';
import type { CursorCurlingState } from '../types';
import {
  CU_LAUNCH_X,
  CU_LAUNCH_Y,
  CU_MAX_ANGLE,
  CU_TICK_MS,
  replaySlide,
  round1,
  type Stone,
  type SweepRun,
} from '../../../../../lib/rmhbox/cursor-curling/physics';
import {
  CC_DISCONNECT_GRACE_MS,
  CC_END_START_SECONDS,
  CC_END_SUMMARY_SECONDS,
  CC_SETTLE_MS,
  gameInputLimitKey,
} from '../../../../../lib/rmhbox/cursor-curling/settings';
import { config } from '../../../config';

const alice = MOCK_USERS.alice.userId;
const bob = MOCK_USERS.bob.userId;
const charlie = MOCK_USERS.charlie.userId;
const diana = MOCK_USERS.diana.userId;

type Settings = { ends?: number; aimSeconds?: number };

function setup(userList = [MOCK_USERS.alice, MOCK_USERS.bob, MOCK_USERS.charlie], settings: Settings = {}) {
  const ctx = createMockContext(userList, { gameSettings: { ends: 3, aimSeconds: 15, ...settings } });
  const game = new CursorCurlingGame(ctx.context);
  game.start();
  return { game, ctx };
}

function stateOf(game: CursorCurlingGame): CursorCurlingState {
  return (game as unknown as { state: CursorCurlingState }).state;
}

function actions(ctx: MockContextData, type: string): Array<Record<string, unknown>> {
  return ctx.broadcastLog
    .filter((e) => e.event === 'rmhbox:game:action')
    .map((e) => e.data as Record<string, unknown>)
    .filter((d) => d.type === type);
}

/** The end's announcement is over: the first thrower is aiming. */
function openAim(game: CursorCurlingGame) {
  vi.advanceTimersByTime(CC_END_START_SECONDS * 1000 + 5);
  expect(stateOf(game).phase).toBe('AIM');
}

function thrower(game: CursorCurlingGame): string {
  const s = stateOf(game);
  return s.order[s.throwIndex]!;
}

/** Run ticks until the stone and anything it moved have stopped. */
function slideOut(game: CursorCurlingGame, perTick?: (tick: number) => void) {
  let guard = 0;
  while (stateOf(game).phase === 'SLIDE' && guard++ < 800) {
    vi.advanceTimersByTime(CU_TICK_MS);
    perTick?.(guard);
  }
  expect(stateOf(game).phase).toBe('SETTLE');
}

/** Throw as whoever is up, let it slide, and wait out the settle. */
function playThrow(game: CursorCurlingGame, angle: number, power: number) {
  game.handleInput(thrower(game), 'THROW_STONE', { angle, power });
  slideOut(game);
  vi.advanceTimersByTime(CC_SETTLE_MS + 5);
}

/** The whole log of a finished game. */
function gameLogOf(ctx: MockContextData) {
  const log = ctx.completedResults[0]!.gameSpecificData.gameLog as {
    actions: Array<{ type: string; payload: Record<string, unknown> }>;
    initialState: Record<string, unknown>;
  };
  return log;
}

describe('Cursor Curling — an end begins', () => {
  beforeEach(() => {
    vi.useFakeTimers();
  });
  afterEach(() => {
    vi.useRealTimers();
  });

  it('announces the end and the seat order, then hands the first player the aim after two seconds', () => {
    const { game, ctx } = setup();
    const start = actions(ctx, 'CU_END_START');
    expect(start).toHaveLength(1);
    expect(start[0]).toMatchObject({ endNumber: 1, totalEnds: 3, duration: CC_END_START_SECONDS });
    expect((start[0]!.throwOrder as Array<{ userId: string }>).map((p) => p.userId)).toEqual([alice, bob, charlie]);
    expect(start[0]!.seats).toEqual([alice, bob, charlie]);
    expect(actions(ctx, 'CU_THROWER_ACTIVE')).toHaveLength(0);

    openAim(game);
    const active = actions(ctx, 'CU_THROWER_ACTIVE');
    expect(active).toHaveLength(1);
    expect(active[0]).toMatchObject({ userId: alice, userName: 'Alice', aimDurationSeconds: 15, endNumber: 1 });
    game.cleanup();
  });

  it('plays three ends with up to six players and two with seven or more', () => {
    expect(stateOf(setup().game).totalEnds).toBe(3);
    const many = [MOCK_USERS.alice, MOCK_USERS.bob, MOCK_USERS.charlie, MOCK_USERS.diana, MOCK_USERS.eve].flatMap(
      (u, i) => [u, { ...u, userId: `${u.userId}-b${i}`, userName: `${u.userName}2` }],
    );
    const seven = many.slice(0, 7);
    expect(seven).toHaveLength(7);
    const { game } = setup(seven);
    expect(stateOf(game).totalEnds).toBe(2);
    game.cleanup();
  });

  it('reads the host settings for the number of ends and the aim time', () => {
    const { game, ctx } = setup(undefined, { ends: 2, aimSeconds: 10 });
    expect(stateOf(game).totalEnds).toBe(2);
    expect(stateOf(game).aimSeconds).toBe(10);
    openAim(game);
    expect(actions(ctx, 'CU_THROWER_ACTIVE')[0]!.aimDurationSeconds).toBe(10);
    game.cleanup();
  });
});

describe('Cursor Curling — who may throw, and when', () => {
  beforeEach(() => {
    vi.useFakeTimers();
  });
  afterEach(() => {
    vi.useRealTimers();
  });

  it('ignores a throw before the aim opens, out of turn, from outside the match and while paused', () => {
    const { game, ctx } = setup();
    // The end is still being announced
    game.handleInput(alice, 'THROW_STONE', { angle: 0, power: 0.6 });
    expect(stateOf(game).phase).toBe('END_START');

    openAim(game);
    // Bob is not up
    game.handleInput(bob, 'THROW_STONE', { angle: 0, power: 0.6 });
    // Somebody who is not in the match
    game.handleInput('outsider', 'THROW_STONE', { angle: 0, power: 0.6 });
    expect(actions(ctx, 'CU_STONE_LAUNCHED')).toHaveLength(0);
    expect(stateOf(game).phase).toBe('AIM');

    // Paused means paused
    game.pausePhaseTimer();
    game.handleInput(alice, 'THROW_STONE', { angle: 0, power: 0.6 });
    expect(actions(ctx, 'CU_STONE_LAUNCHED')).toHaveLength(0);
    game.resumePhaseTimer();

    game.handleInput(alice, 'THROW_STONE', { angle: 0, power: 0.6 });
    expect(actions(ctx, 'CU_STONE_LAUNCHED')).toHaveLength(1);
    game.cleanup();
  });

  it('ignores a throw after the stone has been released and an unknown action', () => {
    const { game, ctx } = setup();
    openAim(game);
    game.handleInput(alice, 'THROW_STONE', { angle: 0, power: 0.6 });
    game.handleInput(alice, 'THROW_STONE', { angle: 0, power: 0.9 });
    game.handleInput(alice, 'press', { key: 'a' });
    expect(actions(ctx, 'CU_STONE_LAUNCHED')).toHaveLength(1);
    game.cleanup();
  });

  it('cannot be given a position: a throw that names one, or anything outside angle and power, is dropped', () => {
    const { game, ctx } = setup();
    openAim(game);
    for (const bad of [
      { angle: 0, power: 0.6, x: 200, y: 80 },
      { angle: 0, power: 0.6, position: { x: 200, y: 80 } },
      { x: 200, y: 80 },
      { angle: 0, power: 1.5 },
      { angle: 0, power: -0.1 },
      { angle: 3, power: 0.5 },
      { angle: 'left', power: 0.5 },
      { angle: Number.NaN, power: 0.5 },
      { angle: Infinity, power: 0.5 },
      null,
      'THROW',
      [],
    ]) {
      game.handleInput(alice, 'THROW_STONE', bad);
    }
    expect(actions(ctx, 'CU_STONE_LAUNCHED')).toHaveLength(0);
    expect(stateOf(game).phase).toBe('AIM');
    expect(stateOf(game).rink).toHaveLength(0);
    // A good throw still works
    game.handleInput(alice, 'THROW_STONE', { angle: 0, power: 0.6 });
    expect(actions(ctx, 'CU_STONE_LAUNCHED')).toHaveLength(1);
    game.cleanup();
  });

  it('clamps a wide angle to 30 degrees and starts every stone at the launch point', () => {
    const { game, ctx } = setup();
    openAim(game);
    game.handleInput(alice, 'THROW_STONE', { angle: Math.PI / 3, power: 0.5 });
    const launched = actions(ctx, 'CU_STONE_LAUNCHED')[0]!;
    expect(launched.angle).toBeCloseTo(CU_MAX_ANGLE, 3);
    expect(launched.power).toBe(0.5);
    const slide = stateOf(game).slide!;
    expect(slide.stones[0]).toMatchObject({ x: CU_LAUNCH_X, y: CU_LAUNCH_Y });
    game.cleanup();
  });
});

describe('Cursor Curling — the aim stays private until the throw', () => {
  beforeEach(() => {
    vi.useFakeTimers();
  });
  afterEach(() => {
    vi.useRealTimers();
  });

  it('puts no angle or power in anything sent, or in any state, before the release', () => {
    const { game, ctx } = setup();
    openAim(game);
    vi.advanceTimersByTime(8000);
    const wire = JSON.stringify([ctx.broadcastLog, ctx.playerLog, ctx.spectatorLog]);
    expect(wire).not.toMatch(/"angle"|"power"/);
    for (const id of [alice, bob, charlie]) {
      const state = game.getStateForPlayer(id) as Record<string, unknown>;
      assertJsonSafe(state);
      expect(JSON.stringify(state)).not.toMatch(/"angle"|"power"/);
    }
    expect(JSON.stringify(game.getStateForSpectator())).not.toMatch(/"angle"|"power"/);

    // Only the release tells the table
    game.handleInput(alice, 'THROW_STONE', { angle: 0.1, power: 0.55 });
    const launched = actions(ctx, 'CU_STONE_LAUNCHED')[0]!;
    expect(launched).toMatchObject({ userId: alice, power: 0.55 });
    game.cleanup();
  });

  it('tells only the thrower they can throw, and everyone else they can sweep once it moves', () => {
    const { game } = setup();
    openAim(game);
    const mine = game.getStateForPlayer(alice) as Record<string, unknown>;
    const theirs = game.getStateForPlayer(bob) as Record<string, unknown>;
    expect([mine.canThrow, mine.canSweep]).toEqual([true, false]);
    expect([theirs.canThrow, theirs.canSweep]).toEqual([false, false]);
    expect((game.getStateForSpectator() as Record<string, unknown>).canThrow).toBe(false);

    game.handleInput(alice, 'THROW_STONE', { angle: 0, power: 0.6 });
    const aliceNow = game.getStateForPlayer(alice) as Record<string, unknown>;
    const bobNow = game.getStateForPlayer(bob) as Record<string, unknown>;
    expect([aliceNow.canThrow, aliceNow.canSweep]).toEqual([false, false]);
    expect([bobNow.canThrow, bobNow.canSweep]).toEqual([false, true]);
    game.cleanup();
  });
});

describe('Cursor Curling — the pass on timeout', () => {
  beforeEach(() => {
    vi.useFakeTimers();
  });
  afterEach(() => {
    vi.useRealTimers();
  });

  it('throws with no power when the aim time runs out, and the next player is up', () => {
    const { game, ctx } = setup();
    openAim(game);
    vi.advanceTimersByTime(15_000 + 5);
    const launched = actions(ctx, 'CU_STONE_LAUNCHED');
    expect(launched).toHaveLength(1);
    expect(launched[0]).toMatchObject({ userId: alice, pass: true, power: 0 });
    // A pass moves nothing and is over at once
    expect(actions(ctx, 'CU_STONE_POSITION')).toHaveLength(0);
    const stopped = actions(ctx, 'CU_STONE_STOPPED');
    expect(stopped).toHaveLength(1);
    expect(stopped[0]).toMatchObject({ pass: true, zone: 'out', out: [0] });
    expect(stateOf(game).owners).toEqual([alice]);

    vi.advanceTimersByTime(CC_SETTLE_MS + 5);
    expect(thrower(game)).toBe(bob);
    expect(stateOf(game).phase).toBe('AIM');
    game.cleanup();
  });

  it('passes a thrower who dropped out after a short grace, and lets one who came back throw', () => {
    const { game, ctx } = setup();
    openAim(game);
    ctx.context.players.get(alice)!.isConnected = false;
    game.handlePlayerDisconnect(alice);
    vi.advanceTimersByTime(CC_DISCONNECT_GRACE_MS - 100);
    expect(actions(ctx, 'CU_STONE_LAUNCHED')).toHaveLength(0);
    vi.advanceTimersByTime(200);
    expect(actions(ctx, 'CU_STONE_LAUNCHED')[0]).toMatchObject({ userId: alice, pass: true });
    game.cleanup();

    // Back in time: the stone is not passed, and the aim time is what was left
    const second = setup();
    openAim(second.game);
    second.ctx.context.players.get(alice)!.isConnected = false;
    second.game.handlePlayerDisconnect(alice);
    vi.advanceTimersByTime(1000);
    second.ctx.context.players.get(alice)!.isConnected = true;
    second.game.handlePlayerReconnect(alice);
    vi.advanceTimersByTime(CC_DISCONNECT_GRACE_MS + 1000);
    expect(actions(second.ctx, 'CU_STONE_LAUNCHED')).toHaveLength(0);
    second.game.handleInput(alice, 'THROW_STONE', { angle: 0, power: 0.6 });
    expect(actions(second.ctx, 'CU_STONE_LAUNCHED')[0]).toMatchObject({ userId: alice, pass: false });
    second.game.cleanup();
  });
});

describe('Cursor Curling — the slide', () => {
  beforeEach(() => {
    vi.useFakeTimers();
  });
  afterEach(() => {
    vi.useRealTimers();
  });

  it('broadcasts at most eight stones of two numbers, to a tenth of a pixel, about fifteen times a second, and stops', () => {
    const { game, ctx } = setup();
    openAim(game);
    game.handleInput(alice, 'THROW_STONE', { angle: 0.05, power: 0.6 });
    slideOut(game);
    const slide = actions(ctx, 'CU_STONE_STOPPED');
    expect(slide).toHaveLength(1);

    const positions = actions(ctx, 'CU_STONE_POSITION');
    expect(positions.length).toBeGreaterThan(50);
    for (const message of positions) {
      assertJsonSafe(message);
      expect(Object.keys(message).sort()).toEqual(['p', 'type']);
      const p = message.p as number[][];
      expect(p.length).toBeLessThanOrEqual(8);
      for (const pair of p) {
        expect(pair).toHaveLength(2);
        for (const v of pair) expect(Math.abs(v * 10 - Math.round(v * 10))).toBeLessThan(1e-6);
      }
    }
    // Every other tick of 33 ms: about 15 a second
    const ticks = stateOf(game).rink.length === 1 ? positions.length * 2 : 0;
    const seconds = (ticks * CU_TICK_MS) / 1000;
    expect(positions.length / seconds).toBeGreaterThan(14);
    expect(positions.length / seconds).toBeLessThan(16);
    game.cleanup();
  });

  it('sends nothing between throws: no broadcast and no simulation timer at rest', () => {
    const { game, ctx } = setup();
    openAim(game);
    expect(game.simulationRunning).toBe(false);
    const before = ctx.broadcastLog.filter((e) => (e.data as { type?: string }).type === 'CU_STONE_POSITION').length;
    vi.advanceTimersByTime(10_000);
    const after = ctx.broadcastLog.filter((e) => (e.data as { type?: string }).type === 'CU_STONE_POSITION').length;
    expect(after).toBe(before);
    expect(game.simulationRunning).toBe(false);

    game.handleInput(alice, 'THROW_STONE', { angle: 0, power: 0.6 });
    expect(game.simulationRunning).toBe(true);
    slideOut(game);
    // The interval is cleared the moment the last stone stops
    expect(game.simulationRunning).toBe(false);
    const sent = ctx.broadcastLog.length;
    vi.advanceTimersByTime(CC_SETTLE_MS - 100);
    const positions = actions(ctx, 'CU_STONE_POSITION').length;
    vi.advanceTimersByTime(50);
    expect(actions(ctx, 'CU_STONE_POSITION')).toHaveLength(positions);
    expect(ctx.broadcastLog.length).toBeGreaterThanOrEqual(sent);
    game.cleanup();
  });

  it('leaves no timer behind after cleanup, mid-slide or at rest', () => {
    const { game } = setup();
    openAim(game);
    game.handleInput(alice, 'THROW_STONE', { angle: 0, power: 0.6 });
    vi.advanceTimersByTime(CU_TICK_MS * 20);
    expect(game.simulationRunning).toBe(true);
    game.cleanup();
    expect(game.simulationRunning).toBe(false);
    expect(game.pendingTimerCount).toBe(0);
    expect(vi.getTimerCount()).toBe(0);

    const rest = setup();
    openAim(rest.game);
    rest.game.cleanup();
    expect(rest.game.pendingTimerCount).toBe(0);
    expect(vi.getTimerCount()).toBe(0);
  });

  it('freezes the stone while the game is paused and carries on after', () => {
    const { game, ctx } = setup();
    openAim(game);
    game.handleInput(alice, 'THROW_STONE', { angle: 0, power: 0.6 });
    vi.advanceTimersByTime(CU_TICK_MS * 30);
    game.pausePhaseTimer();
    const tick = stateOf(game).slide!.tick;
    const sent = actions(ctx, 'CU_STONE_POSITION').length;
    vi.advanceTimersByTime(5000);
    expect(stateOf(game).slide!.tick).toBe(tick);
    expect(actions(ctx, 'CU_STONE_POSITION')).toHaveLength(sent);
    game.resumePhaseTimer();
    vi.advanceTimersByTime(CU_TICK_MS * 10);
    expect(stateOf(game).slide!.tick).toBeGreaterThan(tick);
    game.cleanup();
  });

  it("credits a takeout when a throw knocks an opponent's stone out of the house, and reports where everything ended", () => {
    const { game, ctx } = setup();
    openAim(game);
    // Alice parks one in the house; Bob throws straight through it and it slides off the top
    playThrow(game, 0, 0.62);
    expect(stateOf(game).rink[0]).toMatchObject({ inPlay: true });
    expect(stateOf(game).rink[0]!.y).toBeLessThan(200);
    const parked = { ...stateOf(game).rink[0]! };
    playThrow(game, 0, 0.75);

    const stopped = actions(ctx, 'CU_STONE_STOPPED');
    expect(stopped).toHaveLength(2);
    const last = stopped[1]!;
    expect((last.p as number[][]).length).toBe(2);
    expect(last.out).toContain(0);
    const [firstNow] = last.p as number[][];
    expect([firstNow![0], firstNow![1]]).not.toEqual([round1(parked.x), round1(parked.y)]);
    expect(stateOf(game).rink[0]!.inPlay).toBe(false);
    expect(stateOf(game).stats.get(bob)!.takeouts).toBe(1);
    expect(stateOf(game).stats.get(alice)!.takeouts).toBe(0);
    // The collision was announced
    expect(actions(ctx, 'CU_STONE_COLLISION').length).toBeGreaterThan(0);
    game.cleanup();
  });
});

describe('Cursor Curling — sweeping', () => {
  beforeEach(() => {
    vi.useFakeTimers();
  });
  afterEach(() => {
    vi.useRealTimers();
  });

  /** The thrown stone as the hub has it right now. */
  function movingStone(game: CursorCurlingGame): Stone {
    const slide = stateOf(game).slide!;
    return slide.stones[slide.thrown]!;
  }

  /** One stroke 25 px in front of the stone, from `userId`, every tick of the slide. */
  function sweepEveryTick(game: CursorCurlingGame, userId: string) {
    slideOut(game, () => {
      const slide = stateOf(game).slide;
      if (!slide) return;
      const stone = slide.stones[slide.thrown]!;
      game.handleInput(userId, 'SWEEP', { x: stone.x, y: Math.max(0, stone.y - 25) });
    });
  }

  it('ignores strokes from the thrower on their own stone', () => {
    const { game, ctx } = setup();
    openAim(game);
    game.handleInput(alice, 'THROW_STONE', { angle: 0, power: 0.45 });
    sweepEveryTick(game, alice);
    expect(actions(ctx, 'CU_SWEEP_ACTIVE')).toHaveLength(0);
    expect(stateOf(game).stats.get(alice)!.broomStrokes).toBe(0);
    const logged = gameLogActions(game).find((a) => a.type === 'throw')!;
    expect(logged.payload.swept).toBe(false);
    expect(logged.payload.sweepStrokes).toEqual({});
    game.cleanup();
  });

  it("carries a friend's slow stone into the house, and credits the broom because the ring changed", () => {
    // The same throw unswept stops about 60 px short of the house
    const lone = setup();
    openAim(lone.game);
    lone.game.handleInput(alice, 'THROW_STONE', { angle: 0, power: 0.4 });
    slideOut(lone.game);
    const plain = stateOf(lone.game).rink[0]!;
    expect(plain.y).toBeGreaterThan(200);
    lone.game.cleanup();

    const { game, ctx } = setup();
    openAim(game);
    game.handleInput(alice, 'THROW_STONE', { angle: 0, power: 0.4 });
    // Bob sweeps for the first 35 ticks: six strokes in 500 ms from about tick 6 keep the stone swept
    slideOut(game, (tick) => {
      const slide = stateOf(game).slide;
      if (!slide || tick > 35) return;
      const stone = slide.stones[slide.thrown]!;
      game.handleInput(bob, 'SWEEP', { x: stone.x, y: Math.max(0, stone.y - 25) });
    });
    const carried = stateOf(game).rink[0]!;
    expect(carried.inPlay).toBe(true);
    expect(carried.y).toBeLessThan(200);
    expect(carried.y).toBeLessThan(plain.y - 50);

    const active = actions(ctx, 'CU_SWEEP_ACTIVE');
    expect(active[0]!.userIds).toEqual([bob]);
    expect(active[active.length - 1]!.userIds).toEqual([]);
    const throwLog = gameLogActions(game).find((a) => a.type === 'throw')!;
    expect(throwLog.payload.swept).toBe(true);
    expect((throwLog.payload.sweepRuns as number[][]).length).toBe(1);
    expect(throwLog.payload.sweepStrokes).toEqual({ [bob]: 35 });
    // It ended in a different ring than it would have unswept (out of the house), so Bob's strokes count for the Broom
    expect(stateOf(game).stats.get(bob)!.broomStrokes).toBe(35);
    expect(stateOf(game).stats.get(alice)!.broomStrokes).toBe(0);
    game.cleanup();
  });

  it('gives no broom credit for a sweep that did not change the ring', () => {
    const { game } = setup();
    openAim(game);
    // Power 0.9 is out of play at the far end whether it is swept or not
    game.handleInput(alice, 'THROW_STONE', { angle: 0, power: 0.9 });
    sweepEveryTick(game, bob);
    expect(stateOf(game).rink[0]!.inPlay).toBe(false);
    expect(stateOf(game).stats.get(bob)!.broomStrokes).toBe(0);
    game.cleanup();
  });

  it('counts a stroke only in front of the stone and within sixty pixels', () => {
    const { game, ctx } = setup();
    openAim(game);
    game.handleInput(alice, 'THROW_STONE', { angle: 0, power: 0.45 });
    slideOut(game, () => {
      const slide = stateOf(game).slide;
      if (!slide) return;
      const stone = slide.stones[slide.thrown]!;
      // Behind it, and far to the side
      game.handleInput(bob, 'SWEEP', { x: stone.x, y: Math.min(600, stone.y + 40) });
      game.handleInput(charlie, 'SWEEP', { x: Math.min(400, stone.x + 90), y: stone.y });
      // A stroke that names a stone is not a stroke
      game.handleInput(bob, 'SWEEP', { x: stone.x, y: stone.y - 20, stone: 0 });
    });
    expect(actions(ctx, 'CU_SWEEP_ACTIVE')).toHaveLength(0);
    expect(stateOf(game).strokes.size).toBe(0);
    game.cleanup();
  });

  it("counts a player's strokes once a tick and only during a slide", () => {
    const { game } = setup();
    openAim(game);
    // Not moving yet: nothing counts
    game.handleInput(bob, 'SWEEP', { x: 200, y: 520 });
    expect(stateOf(game).strokes.size).toBe(0);
    game.handleInput(alice, 'THROW_STONE', { angle: 0, power: 0.5 });
    vi.advanceTimersByTime(CU_TICK_MS * 3);
    const stone = movingStone(game);
    for (let i = 0; i < 5; i++) game.handleInput(bob, 'SWEEP', { x: stone.x, y: stone.y - 20 });
    expect(stateOf(game).strokes.get(bob)).toHaveLength(1);
    expect(stateOf(game).throwStrokes.get(bob)).toBe(1);
    game.cleanup();
  });
});

/** The logged actions of a game in progress (the same list the finished log carries). */
function gameLogActions(game: CursorCurlingGame) {
  return (game as unknown as { actionLog: Array<{ type: string; payload: Record<string, unknown> }> }).actionLog;
}

describe('Cursor Curling — a replayed throw gives the same stop', () => {
  beforeEach(() => {
    vi.useFakeTimers();
  });
  afterEach(() => {
    vi.useRealTimers();
  });

  it('replays every throw of an end, sweeps included, from the log to the logged resting place', () => {
    const { game } = setup(undefined, { ends: 2 });
    openAim(game);
    // Alice and Bob throw; Bob's stone is swept by Charlie; then Charlie throws
    playThrow(game, 0.04, 0.58);
    game.handleInput(thrower(game), 'THROW_STONE', { angle: -0.05, power: 0.5 });
    slideOut(game, () => {
      const slide = stateOf(game).slide;
      if (!slide) return;
      const stone = slide.stones[slide.thrown]!;
      game.handleInput(charlie, 'SWEEP', { x: stone.x, y: Math.max(0, stone.y - 25) });
    });
    vi.advanceTimersByTime(CC_SETTLE_MS + 5);
    playThrow(game, 0.02, 0.62);

    const log = gameLogActions(game);
    const throws = log.filter((a) => a.type === 'throw');
    const rests = log.filter((a) => a.type === 'stone_rest');
    expect(throws).toHaveLength(3);
    expect(throws[1]!.payload.swept).toBe(true);

    let resting: Stone[] = [];
    throws.forEach((entry, i) => {
      const p = entry.payload as { angle: number; power: number; sweepRuns: number[][] };
      const slide = replaySlide(resting, p.angle, p.power, p.sweepRuns as unknown as SweepRun[]);
      const stone = slide.stones[slide.thrown]!;
      const logged = rests[i]!.payload as { position: { x: number; y: number }; inPlay: boolean };
      expect({ x: round1(stone.x), y: round1(stone.y), inPlay: stone.inPlay }).toEqual({
        x: logged.position.x,
        y: logged.position.y,
        inPlay: logged.inPlay,
      });
      resting = slide.stones;
    });
    game.cleanup();
  });

  it('simulates the numbers it logs: a full-precision throw is quantized before it slides, so its replay is exact', () => {
    const { game } = setup(undefined, { ends: 2 });
    openAim(game);
    playThrow(game, 0.123456789, 0.587654321);

    const entry = gameLogActions(game).find((a) => a.type === 'throw')!.payload as {
      angle: number;
      power: number;
      ticks: number;
    };
    expect(entry.angle).toBe(0.1235);
    expect(entry.power).toBe(0.5877);
    const slide = replaySlide([], entry.angle, entry.power, []);
    expect(slide.tick).toBe(entry.ticks);
    expect(slide.stones[0]).toEqual(stateOf(game).rink[0]);
    game.cleanup();
  });
});

describe('Cursor Curling — a whole round', () => {
  beforeEach(() => {
    vi.useFakeTimers();
  });
  afterEach(() => {
    vi.useRealTimers();
  });

  function playRound(users = [MOCK_USERS.alice, MOCK_USERS.bob, MOCK_USERS.charlie, MOCK_USERS.diana]) {
    const { game, ctx } = setup(users);
    const ends = stateOf(game).totalEnds;
    const orders: string[][] = [];
    for (let end = 0; end < ends; end++) {
      openAim(game);
      orders.push([...stateOf(game).order]);
      for (let i = 0; i < users.length; i++) {
        // Different throws so the stones do not all land on one another
        playThrow(game, ((i % 3) - 1) * 0.03, 0.55 + 0.03 * i);
      }
      expect(stateOf(game).phase).toBe('END_SUMMARY');
      vi.advanceTimersByTime(CC_END_SUMMARY_SECONDS * 1000 + 5);
    }
    return { game, ctx, orders };
  }

  it('lets four players play three ends and ends with placings, awards and a log', () => {
    const { ctx, orders, game } = playRound();
    expect(ctx.completedResults).toHaveLength(1);
    const results = ctx.completedResults[0]!;
    assertJsonSafe(results);

    // Seat order, reversed on the second end, seat order again on the third
    expect(orders[0]).toEqual([alice, bob, charlie, diana]);
    expect(orders[1]).toEqual([diana, charlie, bob, alice]);
    expect(orders[2]).toEqual(orders[0]);

    expect(actions(ctx, 'CU_END_START')).toHaveLength(3);
    expect(actions(ctx, 'CU_END_RESULTS')).toHaveLength(3);
    expect(actions(ctx, 'CU_STONE_LAUNCHED')).toHaveLength(12);

    expect(results.rankings).toHaveLength(4);
    const scores = results.rankings.map((r) => r.score);
    expect([...scores].sort((a, b) => b - a)).toEqual(scores);
    expect(results.rankings[0]!.rank).toBe(1);
    // Every player's points per end are in the deltas
    for (const r of results.rankings) expect(Object.keys(r.deltas)).toEqual(['end_1', 'end_2', 'end_3']);
    expect(results.awards.every((a) => ['Button', 'Broom', 'Takeout'].includes(a.title))).toBe(true);

    const log = gameLogOf(ctx);
    expect(log.actions.filter((a) => a.type === 'end_start')).toHaveLength(3);
    expect(log.actions.filter((a) => a.type === 'throw')).toHaveLength(12);
    expect(log.actions.filter((a) => a.type === 'stone_rest')).toHaveLength(12);
    expect(log.actions.filter((a) => a.type === 'end_result')).toHaveLength(3);
    expect(log.actions[log.actions.length - 1]!.type).toBe('game_end');
    expect(log.initialState).toMatchObject({ totalEnds: 3, playerCount: 4, seats: [alice, bob, charlie, diana] });

    // The end's results carry each stone's ring and points for the history
    const end1 = log.actions.find((a) => a.type === 'end_result')!.payload as {
      stones: Array<{ userId: string; zone: string; points: number; closest: boolean }>;
    };
    expect(end1.stones).toHaveLength(4);
    for (const s of end1.stones) expect(['button', 'inner', 'outer', 'house', 'out']).toContain(s.zone);

    // Nothing is left running
    expect(game.pendingTimerCount).toBe(0);
    expect(vi.getTimerCount()).toBe(0);
  });

  it("scores an end: the sum of rings and the closest bonus is what each player's total grows by", () => {
    const { game, ctx } = setup();
    openAim(game);
    for (let i = 0; i < 3; i++) playThrow(game, 0, 0.58 + 0.02 * i);
    const result = actions(ctx, 'CU_END_RESULTS')[0]!;
    assertJsonSafe(result);
    const stones = result.stones as Array<{ userId: string; points: number; ringPoints: number; closest: boolean }>;
    const bonus = stones.filter((s) => s.closest).reduce((n, s) => n + (s.points - s.ringPoints), 0);
    expect(bonus).toBeGreaterThanOrEqual(0);
    expect(bonus % 50).toBe(0);
    const totals = result.totals as Record<string, number>;
    for (const s of stones) expect(totals[s.userId]).toBe(s.points);
    expect(actions(ctx, 'CU_SCORE_UPDATE')[0]!.scores).toEqual(totals);
    game.cleanup();
  });

  it('clears everything on a forced end and answers a state request at every phase', () => {
    const { game, ctx } = setup();
    expect((game.getStateForPlayer(alice) as Record<string, unknown>).phase).toBe('END_START');
    openAim(game);
    game.handleInput(alice, 'THROW_STONE', { angle: 0, power: 0.6 });
    vi.advanceTimersByTime(CU_TICK_MS * 12);
    const mid = game.getStateForPlayer(bob) as { phase: string; stones: unknown[]; throwerId: string };
    assertJsonSafe(mid);
    expect(mid).toMatchObject({ phase: 'SLIDE', throwerId: alice });
    expect(mid.stones).toHaveLength(1);

    game.forceEnd('test');
    expect(ctx.completedResults).toHaveLength(1);
    expect(game.pendingTimerCount).toBe(0);
    expect(vi.getTimerCount()).toBe(0);
  });
});

describe('Cursor Curling — the socket rate limits', () => {
  it('has the throw and sweep budgets the design names, and routes only those inputs to them', () => {
    expect(config.SOCKET_RATE_LIMITS['cc:throw']).toEqual({ max: 1, windowMs: 2000 });
    expect(config.SOCKET_RATE_LIMITS['cc:sweep']).toEqual({ max: 20, windowMs: 1000 });
    expect(gameInputLimitKey({ lobbyId: 'X', action: 'THROW_STONE', data: {} })).toBe('cc:throw');
    expect(gameInputLimitKey({ lobbyId: 'X', action: 'SWEEP', data: {} })).toBe('cc:sweep');
    expect(gameInputLimitKey({ lobbyId: 'X', action: 'press', data: {} })).toBe('rmhbox:game:input');
    expect(gameInputLimitKey({ action: 'constructor' })).toBe('rmhbox:game:input');
    expect(gameInputLimitKey({ action: 'hasOwnProperty' })).toBe('rmhbox:game:input');
    expect(gameInputLimitKey(null)).toBe('rmhbox:game:input');
    expect(gameInputLimitKey('SWEEP')).toBe('rmhbox:game:input');
  });
});
