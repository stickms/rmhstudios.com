/**
 * RMHbox — Cursor Curling Minigame Server Handler
 *
 * Players take turns sliding one stone at a house; everyone else may sweep a moving stone to carry it further.
 * The hub is the only authority on where a stone is:
 *
 *   THROW_STONE { angle, power }  the thrower's, once, in their aim time (a late one is a pass: power 0)
 *   SWEEP { x, y }                a pointer movement over the ice, from anyone but the thrower
 *
 * The client never sends a position; a payload that names one is refused. The slide is the pure fixed-step simulation in
 * `lib/rmhbox/cursor-curling/physics.ts`, run here at 33 ms a tick. A sweeper whose strokes (counted here, in the
 * simulation's own clock) reach six in 500 ms keeps the stone at friction 0.995 for that tick.
 *
 * Phases per end: END_START (2 s) -> AIM -> SLIDE -> SETTLE per player -> END_SUMMARY (5 s) -> next end or the end.
 *
 * Nothing runs at rest: the simulation interval exists only between a launch and the moment the last stone stops, and
 * it is cleared on settle and in `cleanup()`. Position broadcasts (about 15 a second, at most 8 stones of two numbers
 * each) go out only while it runs. The thrower's aim and power reach nobody before the throw: the hub does not even
 * receive them until the release.
 *
 * Every timeout is a BaseMinigame tracked timer, so a pause suspends them; the simulation counts ticks, not time, so a
 * pause freezes it where it is.
 *
 * Join-in-progress policy: spectate_only.
 */

import { BaseMinigame } from '../base-minigame';
import { clamp } from '@/lib/core/math';
import type { MinigameResults } from '../base-minigame';
import type { PlayerRanking, Award } from '@/lib/rmhbox/types';
import {
  CU_BROADCAST_EVERY_TICKS,
  CU_MAX_ANGLE,
  CU_TICK_MS,
  advanceSlide,
  distanceToButton,
  inSweepZone,
  isSweeping,
  pruneStrokes,
  replaySlide,
  round1,
  startSlide,
  type Point,
  type Stone,
} from '@/lib/rmhbox/cursor-curling/physics';
import {
  broomCredit,
  computeAwards,
  countTakeouts,
  emptyStats,
  endsToPlay,
  placeScores,
  scoreEnd,
  stoneZone,
  throwOrder,
  type AwardStats,
} from '@/lib/rmhbox/cursor-curling/rules';
import {
  CC_ACTION_SWEEP,
  CC_ACTION_THROW,
  CC_DEFAULT_AIM_SECONDS,
  CC_DEFAULT_ENDS,
  CC_DISCONNECT_GRACE_MS,
  CC_END_START_SECONDS,
  CC_END_SUMMARY_SECONDS,
  CC_SETTLE_MS,
} from '@/lib/rmhbox/cursor-curling/settings';
import { SweepSchema, ThrowStoneSchema } from '@/lib/rmhbox/cursor-curling/schemas';
import { logger } from '../../logger';
import type { CCEndResult, CCEndStone, CursorCurlingState, GameLogAction } from './types';

/** Shape version of the stored game log (see GameLog in the history registry). */
const GAME_LOG_VERSION = 1;
const EVENT = 'rmhbox:game:action';

export class CursorCurlingGame extends BaseMinigame {
  private state!: CursorCurlingState;
  private startedAt = 0;
  private actionLog: GameLogAction[] = [];
  private phaseHandle: NodeJS.Timeout | null = null;
  private aimHandle: NodeJS.Timeout | null = null;
  private simHandle: NodeJS.Timeout | null = null;
  /** The throw being simulated (the hub's copy; sent to everyone only once it has launched). */
  private currentThrow: { angle: number; power: number; pass: boolean } | null = null;
  private pausedAt = 0;

  /** Everyone sees the same rink: a spectator watches the table. */
  get spectatorMode(): 'shared-privileged' {
    return 'shared-privileged';
  }

  /** Whether the slide's interval is alive (for tests: it must not be, at rest). */
  get simulationRunning(): boolean {
    return this.simHandle !== null;
  }

  // ─── Lifecycle ───────────────────────────────────────────────

  start(): void {
    this.isRunning = true;
    this.startedAt = Date.now();

    const players = Array.from(this.context.players.values())
      .map((p, order) => ({ id: p.userId, joinedAt: p.joinedAt, order }))
      .sort((a, b) => a.joinedAt - b.joinedAt || a.order - b.order);
    const seats = players.map((p) => p.id);
    const chosenEnds = this.getSetting('ends', CC_DEFAULT_ENDS);
    const aimSeconds = this.getSetting('aimSeconds', CC_DEFAULT_AIM_SECONDS);

    const scores = new Map<string, number>();
    const stats = new Map<string, AwardStats>();
    for (const id of seats) {
      scores.set(id, 0);
      stats.set(id, emptyStats());
    }

    this.state = {
      seats,
      participants: new Set(seats),
      totalEnds: endsToPlay(seats.length, chosenEnds),
      aimSeconds,
      endIndex: -1,
      phase: 'END_START',
      order: [],
      throwIndex: 0,
      rink: [],
      owners: [],
      slide: null,
      strokes: new Map(),
      lastStrokeTick: new Map(),
      throwStrokes: new Map(),
      sweepers: new Set(),
      sweepRuns: [],
      scores,
      stats,
      results: [],
      phaseStartedAt: Date.now(),
      phaseEndsAt: 0,
      aimEndsAt: 0,
    };

    logger.info({
      event: 'cursor_curling:start',
      lobbyId: this.context.lobbyId,
      totalEnds: this.state.totalEnds,
      playerCount: seats.length,
    });

    this.startEnd();
  }

  /** Every tracked timer, the simulation and the phase clock go. */
  override cleanup(): void {
    if (this.simHandle) clearInterval(this.simHandle);
    this.simHandle = null;
    this.phaseHandle = null;
    this.aimHandle = null;
    super.cleanup();
  }

  // ─── Timers ──────────────────────────────────────────────────

  private schedulePhase(callback: () => void, delayMs: number): void {
    this.clearTrackedTimeout(this.phaseHandle);
    this.phaseHandle = this.setTimeout(callback, delayMs);
  }

  private clearAimTimer(): void {
    this.clearTrackedTimeout(this.aimHandle);
    this.aimHandle = null;
  }

  private stopSimulation(): void {
    if (this.simHandle) {
      clearInterval(this.simHandle);
      this.intervals = this.intervals.filter((i) => i !== this.simHandle);
    }
    this.simHandle = null;
  }

  // ─── End Flow ────────────────────────────────────────────────

  private startEnd(): void {
    if (!this.isRunning) return;
    this.state.endIndex++;
    if (this.state.endIndex >= this.state.totalEnds) {
      this.endGame();
      return;
    }
    const s = this.state;
    s.order = throwOrder(s.seats, s.endIndex);
    s.throwIndex = 0;
    s.rink = [];
    s.owners = [];
    s.slide = null;
    this.resetSweeping();
    s.phase = 'END_START';
    const now = Date.now();
    s.phaseStartedAt = now;
    s.phaseEndsAt = now + CC_END_START_SECONDS * 1000;
    s.aimEndsAt = 0;

    this.broadcastRound(s.endIndex + 1, s.totalEnds);
    this.logAction('end_start', { end: s.endIndex + 1, throwOrder: [...s.order] });
    this.broadcastGameAction({
      type: 'CU_END_START',
      endNumber: s.endIndex + 1,
      totalEnds: s.totalEnds,
      seats: [...s.seats],
      throwOrder: s.order.map((id) => ({ userId: id, userName: this.nameOf(id) })),
      duration: CC_END_START_SECONDS,
    });
    this.startPhaseTimer(CC_END_START_SECONDS);
    this.schedulePhase(() => this.beginAim(), CC_END_START_SECONDS * 1000);
  }

  private beginAim(): void {
    if (!this.isRunning) return;
    const s = this.state;
    if (s.throwIndex >= s.order.length) {
      this.scoreCurrentEnd();
      return;
    }
    const thrower = s.order[s.throwIndex]!;
    const now = Date.now();
    s.phase = 'AIM';
    s.phaseStartedAt = now;
    s.aimEndsAt = now + s.aimSeconds * 1000;
    s.phaseEndsAt = s.aimEndsAt;
    this.currentThrow = null;

    this.broadcastGameAction({
      type: 'CU_THROWER_ACTIVE',
      endNumber: s.endIndex + 1,
      userId: thrower,
      userName: this.nameOf(thrower),
      throwIndex: s.throwIndex,
      throwsInEnd: s.order.length,
      aimDurationSeconds: s.aimSeconds,
    });
    this.startPhaseTimer(s.aimSeconds);
    // A thrower who has already dropped out is passed for after a short grace instead of the whole aim time
    const wait = this.isConnected(thrower)
      ? s.aimSeconds * 1000
      : Math.min(s.aimSeconds * 1000, CC_DISCONNECT_GRACE_MS);
    this.clearAimTimer();
    this.aimHandle = this.setTimeout(() => this.pass(), wait);
  }

  /** The aim time ran out: the stone is thrown with no power, and stays in the launch zone. */
  private pass(): void {
    if (!this.isRunning || this.state.phase !== 'AIM') return;
    this.launch(this.state.order[this.state.throwIndex]!, 0, 0, true);
  }

  // ─── Input ───────────────────────────────────────────────────

  /**
   * `THROW_STONE` ({ angle, power }) from the thrower during AIM, and `SWEEP` ({ x, y }) from anyone else during SLIDE.
   * Anything else (out of turn, outside its phase, while paused, from a spectator, with an extra field) is ignored.
   */
  handleInput(userId: string, action: string, data: unknown): void {
    if (!this.isRunning || !this.state) return;
    if (this.isPhaseTimerPaused || !this.state.participants.has(userId)) return;
    if (action === CC_ACTION_THROW) this.handleThrow(userId, data);
    else if (action === CC_ACTION_SWEEP) this.handleSweep(userId, data);
  }

  private handleThrow(userId: string, data: unknown): void {
    const s = this.state;
    if (s.phase !== 'AIM' || s.order[s.throwIndex] !== userId) return;
    const parsed = ThrowStoneSchema.safeParse(data);
    if (!parsed.success) return;
    this.launch(userId, parsed.data.angle, parsed.data.power, false);
  }

  /** One pointer movement. It counts when it is in front of the moving stone, within 60 px, and from someone else. */
  private handleSweep(userId: string, data: unknown): void {
    const s = this.state;
    const slide = s.slide;
    if (s.phase !== 'SLIDE' || !slide || slide.done) return;
    // Sweeping your own stone does nothing
    if (s.order[s.throwIndex] === userId) return;
    const parsed = SweepSchema.safeParse(data);
    if (!parsed.success) return;
    const stone = slide.stones[slide.thrown]!;
    if (!stone.moving || !inSweepZone(stone, parsed.data.x, parsed.data.y)) return;
    // One stroke a tick at most
    if (s.lastStrokeTick.get(userId) === slide.tick) return;
    s.lastStrokeTick.set(userId, slide.tick);
    const nowMs = slide.tick * CU_TICK_MS;
    const strokes = pruneStrokes(s.strokes.get(userId) ?? [], nowMs);
    strokes.push(nowMs);
    s.strokes.set(userId, strokes);
    s.throwStrokes.set(userId, (s.throwStrokes.get(userId) ?? 0) + 1);
  }

  // ─── The throw ───────────────────────────────────────────────

  private launch(userId: string, angle: number, power: number, pass: boolean): void {
    const s = this.state;
    // Quantized before the simulation: the log stores these exact numbers, so replaying it reproduces the throw
    const thrown = round4(clamp(angle, -CU_MAX_ANGLE, CU_MAX_ANGLE));
    const force = round4(power);
    this.clearAimTimer();
    this.clearPhaseTimer();
    this.resetSweeping();
    this.currentThrow = { angle: thrown, power: force, pass };
    s.slide = startSlide(s.rink, thrown, force);
    s.phase = 'SLIDE';
    s.phaseStartedAt = Date.now();
    s.aimEndsAt = 0;

    this.broadcastGameAction({
      type: 'CU_STONE_LAUNCHED',
      endNumber: s.endIndex + 1,
      userId,
      userName: this.nameOf(userId),
      stoneIndex: s.slide.thrown,
      angle: thrown,
      power: force,
      pass,
    });

    if (s.slide.done) {
      this.finishThrow();
      return;
    }
    this.stopSimulation();
    this.simHandle = this.setInterval(() => this.simTick(), CU_TICK_MS);
  }

  private resetSweeping(): void {
    const s = this.state;
    s.strokes = new Map();
    s.lastStrokeTick = new Map();
    s.throwStrokes = new Map();
    s.sweepers = new Set();
    s.sweepRuns = [];
  }

  /** One 33 ms tick of the slide. Frozen while the game is paused. */
  private simTick(): void {
    const s = this.state;
    const slide = s.slide;
    if (!this.isRunning || s.phase !== 'SLIDE' || !slide || slide.done) {
      this.stopSimulation();
      return;
    }
    if (this.isPhaseTimerPaused) return;

    const tick = slide.tick + 1;
    const nowMs = tick * CU_TICK_MS;
    const thrown = slide.stones[slide.thrown]!;

    // Who is keeping the stone swept this tick
    const active = new Set<string>();
    for (const [id, strokes] of s.strokes) {
      const recent = pruneStrokes(strokes, nowMs);
      s.strokes.set(id, recent);
      if (thrown.moving && thrown.inPlay && isSweeping(recent, nowMs)) active.add(id);
    }
    if (!sameSet(active, s.sweepers)) {
      s.sweepers = active;
      this.broadcastGameAction({ type: 'CU_SWEEP_ACTIVE', userIds: [...active].sort() });
    }
    const swept = active.size > 0;
    if (swept) {
      const last = s.sweepRuns[s.sweepRuns.length - 1];
      if (last && last[1] === tick - 1) last[1] = tick;
      else s.sweepRuns.push([tick, tick]);
    }

    const step = advanceSlide(slide, swept);
    for (const [a, b] of step.collisions) this.broadcastGameAction({ type: 'CU_STONE_COLLISION', a, b });

    if (slide.done) {
      this.finishThrow();
    } else if (tick % CU_BROADCAST_EVERY_TICKS === 0) {
      this.broadcastGameAction({ type: 'CU_STONE_POSITION', p: positions(slide.stones) });
    }
  }

  /** Everything has stopped: score the throw's side effects, tell the table where the stones are, and wait a moment. */
  private finishThrow(): void {
    const s = this.state;
    const slide = s.slide;
    const thrower = s.order[s.throwIndex]!;
    const launched = this.currentThrow;
    if (!slide || !launched) return;
    this.stopSimulation();

    const before = s.rink;
    const after = slide.stones;
    const stone = after[slide.thrown]!;
    const zone = stoneZone(stone);

    // Opponents' stones knocked out of the house
    const takeouts = countTakeouts(before, after, s.owners, thrower);
    if (takeouts > 0) s.stats.get(thrower)!.takeouts += takeouts;

    // Sweep strokes that changed a ring: replay the throw unswept and compare where the stone ended
    const strokesBySweeper: Record<string, number> = Object.fromEntries(s.throwStrokes);
    if (Object.keys(strokesBySweeper).length > 0) {
      const alone = replaySlide(before, launched.angle, launched.power, []);
      const credit = broomCredit(zone, stoneZone(alone.stones[slide.thrown]!), strokesBySweeper);
      for (const [id, strokes] of Object.entries(credit)) {
        const stats = s.stats.get(id);
        if (stats) stats.broomStrokes += strokes;
      }
    }

    s.rink = after;
    s.owners.push(thrower);
    s.slide = null;
    const swept = s.sweepRuns.length > 0;
    if (s.sweepers.size > 0) {
      s.sweepers = new Set();
      this.broadcastGameAction({ type: 'CU_SWEEP_ACTIVE', userIds: [] });
    }

    this.logAction('throw', {
      end: s.endIndex + 1,
      userId: thrower,
      angle: round4(launched.angle),
      power: round4(launched.power),
      pass: launched.pass,
      swept,
      sweepRuns: s.sweepRuns.map(([from, to]) => [from, to]),
      sweepStrokes: strokesBySweeper,
      ticks: slide.tick,
    });
    this.logAction('stone_rest', {
      end: s.endIndex + 1,
      userId: thrower,
      position: { x: round1(stone.x), y: round1(stone.y) },
      inPlay: stone.inPlay,
      zone,
      distanceToBullseye: round1(distanceToButton(stone.x, stone.y)),
    });

    this.broadcastGameAction({
      type: 'CU_STONE_STOPPED',
      stoneIndex: after.length - 1,
      userId: thrower,
      userName: this.nameOf(thrower),
      p: positions(after),
      out: after.flatMap((st, i) => (st.inPlay ? [] : [i])),
      zone,
      swept,
      pass: launched.pass,
    });

    s.phase = 'SETTLE';
    s.phaseStartedAt = Date.now();
    s.phaseEndsAt = s.phaseStartedAt + CC_SETTLE_MS;
    this.currentThrow = null;
    this.schedulePhase(() => this.afterSettle(), CC_SETTLE_MS);
  }

  private afterSettle(): void {
    if (!this.isRunning || this.state.phase !== 'SETTLE') return;
    this.state.throwIndex++;
    if (this.state.throwIndex >= this.state.order.length) this.scoreCurrentEnd();
    else this.beginAim();
  }

  // ─── Scoring an end ──────────────────────────────────────────

  private scoreCurrentEnd(): void {
    if (!this.isRunning) return;
    const s = this.state;
    const scored = scoreEnd(s.rink.map((st, i) => ({ userId: s.owners[i]!, x: st.x, y: st.y, inPlay: st.inPlay })));
    const endPoints: Record<string, number> = {};
    const stones: CCEndStone[] = scored.map((st) => ({
      ...st,
      x: round1(st.x),
      y: round1(st.y),
      distance: round1(st.distance),
      userName: this.nameOf(st.userId),
    }));
    for (const st of scored) {
      endPoints[st.userId] = (endPoints[st.userId] ?? 0) + st.points;
      s.scores.set(st.userId, (s.scores.get(st.userId) ?? 0) + st.points);
      if (st.closest) s.stats.get(st.userId)!.buttons += 1;
    }
    const totals = this.scoresRecord();
    const result: CCEndResult = {
      endNumber: s.endIndex + 1,
      throwOrder: [...s.order],
      stones,
      closestUserIds: scored.filter((st) => st.closest).map((st) => st.userId),
      endPoints,
      totals,
    };
    s.results.push(result);

    s.phase = 'END_SUMMARY';
    const now = Date.now();
    s.phaseStartedAt = now;
    s.phaseEndsAt = now + CC_END_SUMMARY_SECONDS * 1000;

    this.logAction('end_result', {
      end: result.endNumber,
      scores: endPoints,
      closestUserId: result.closestUserIds[0] ?? null,
      stonePositions: stones.map((st) => ({ userId: st.userId, x: st.x, y: st.y })),
      stones: stones.map((st) => ({
        userId: st.userId,
        x: st.x,
        y: st.y,
        inPlay: st.inPlay,
        zone: st.zone,
        distance: st.distance,
        points: st.points,
        closest: st.closest,
      })),
      totals,
    });
    logger.info({ event: 'cursor_curling:end_result', lobbyId: this.context.lobbyId, end: result.endNumber });

    this.broadcastGameAction({ type: 'CU_END_RESULTS', ...result, duration: CC_END_SUMMARY_SECONDS });
    this.broadcastGameAction({ type: 'CU_SCORE_UPDATE', scores: totals });

    const last = s.endIndex + 1 >= s.totalEnds;
    this.startPhaseTimer(CC_END_SUMMARY_SECONDS);
    this.schedulePhase(() => (last ? this.endGame() : this.startEnd()), CC_END_SUMMARY_SECONDS * 1000);
  }

  // ─── State Masking ───────────────────────────────────────────

  /** What every viewer may see. The throw's aim and power are never in it. */
  private baseState(): Record<string, unknown> {
    const s = this.state;
    const timer = this.getPhaseTimerSnapshot();
    const fallback = Math.max(0, Math.ceil((s.phaseEndsAt - Date.now()) / 1000));
    const lastResult = s.results[s.results.length - 1] ?? null;
    const thrower = s.order[s.throwIndex] ?? null;
    const live: readonly Stone[] = s.slide ? s.slide.stones : s.rink;
    const owners = s.slide ? [...s.owners, thrower ?? ''] : s.owners;

    return {
      phase: s.phase,
      endNumber: s.endIndex + 1,
      totalEnds: s.totalEnds,
      seats: [...s.seats],
      throwOrder: s.order.map((id) => ({ userId: id, userName: this.nameOf(id) })),
      throwIndex: s.throwIndex,
      throwerId: s.phase === 'AIM' || s.phase === 'SLIDE' || s.phase === 'SETTLE' ? thrower : null,
      stones: live.map((st, i) => ({
        userId: owners[i] ?? '',
        x: round1(st.x),
        y: round1(st.y),
        inPlay: st.inPlay,
      })),
      sweepers: [...s.sweepers].sort(),
      scores: this.scoresRecord(),
      aimSeconds: s.aimSeconds,
      phaseStartedAt: s.phaseStartedAt,
      phaseEndsAt: s.phaseEndsAt,
      timeRemaining: timer && !timer.infinite ? timer.remaining : fallback,
      paused: this.isPhaseTimerPaused,
      // Present only once an end has been scored and while it is on screen
      result: s.phase === 'END_SUMMARY' ? lastResult : null,
    };
  }

  getStateForPlayer(userId: string): unknown {
    if (!this.state) return {};
    const s = this.state;
    const imIn = s.participants.has(userId);
    const thrower = s.order[s.throwIndex];
    return {
      ...this.baseState(),
      imIn,
      canThrow: imIn && s.phase === 'AIM' && thrower === userId,
      canSweep: imIn && s.phase === 'SLIDE' && thrower !== userId,
    };
  }

  getStateForSpectator(): unknown {
    if (!this.state) return {};
    return { ...this.baseState(), imIn: false, canThrow: false, canSweep: false };
  }

  // ─── Pause ───────────────────────────────────────────────────

  pausePhaseTimer(): void {
    if (!this.isPhaseTimerPaused) this.pausedAt = Date.now();
    super.pausePhaseTimer();
  }

  /** Time spent paused is not the thrower's: the aim deadline and the phase end move with it. */
  resumePhaseTimer(): void {
    if (this.isPhaseTimerPaused && this.pausedAt > 0 && this.state) {
      const paused = Date.now() - this.pausedAt;
      this.state.phaseEndsAt += paused;
      if (this.state.aimEndsAt > 0) this.state.aimEndsAt += paused;
    }
    this.pausedAt = 0;
    super.resumePhaseTimer();
  }

  // ─── Reconnection / Disconnect ───────────────────────────────

  /** The thrower dropped during AIM: the stone is passed after a short grace instead of the whole aim time. */
  handlePlayerDisconnect(userId: string): void {
    if (!this.isRunning || !this.state) return;
    const s = this.state;
    if (s.phase !== 'AIM' || s.order[s.throwIndex] !== userId) return;
    const remaining = Math.max(0, s.aimEndsAt - Date.now());
    this.clearAimTimer();
    this.aimHandle = this.setTimeout(() => this.pass(), Math.min(remaining, CC_DISCONNECT_GRACE_MS));
  }

  /** Back before the pass: they have the rest of their aim time. After it, their stone was already passed. */
  handlePlayerReconnect(userId: string): void {
    if (!this.isRunning || !this.state) return;
    const s = this.state;
    if (s.phase !== 'AIM' || s.order[s.throwIndex] !== userId) return;
    this.clearAimTimer();
    this.aimHandle = this.setTimeout(() => this.pass(), Math.max(0, s.aimEndsAt - Date.now()));
  }

  // ─── Results & Awards ────────────────────────────────────────

  computeResults(): MinigameResults {
    // Ended before the first end began: nobody played, so nobody placed.
    if (!this.state) return { rankings: [], awards: [], gameSpecificData: {}, duration: Date.now() - this.startedAt };
    return {
      rankings: this.computeRankings(),
      awards: this.computeAwards(),
      gameSpecificData: {
        totalEnds: this.state.totalEnds,
        endHistory: this.state.results,
        gameLog: this.buildGameLog(),
      },
      duration: Date.now() - this.startedAt,
    };
  }

  private computeRankings(): PlayerRanking[] {
    const entries = Array.from(this.context.players.entries()).map(([userId, player]) => {
      const deltas: Record<string, number> = {};
      for (const result of this.state.results) deltas[`end_${result.endNumber}`] = result.endPoints[userId] ?? 0;
      return { userId, userName: player.userName, score: this.state.scores.get(userId) ?? 0, deltas };
    });
    return placeScores(entries);
  }

  private computeAwards(): Award[] {
    return computeAwards(this.state.stats);
  }

  // ─── Game Log ────────────────────────────────────────────────

  private logAction(type: string, payload: Record<string, unknown>): void {
    this.actionLog.push({ seq: this.actionLog.length + 1, type, payload, timestamp: Date.now() });
  }

  private buildGameLog(): Record<string, unknown> {
    const ranked = this.computeRankings();
    return {
      minigameId: 'cursor-curling',
      version: GAME_LOG_VERSION,
      lobbyId: this.context.lobbyId,
      startedAt: this.startedAt,
      endedAt: Date.now(),
      players: Array.from(this.context.players.entries()).map(([userId, p]) => ({
        userId,
        userName: p.userName,
      })),
      initialState: {
        totalEnds: this.state.totalEnds,
        aimSeconds: this.state.aimSeconds,
        playerCount: this.state.seats.length,
        seats: [...this.state.seats],
      },
      actions: this.actionLog,
      finalResults: ranked.map((r) => ({ userId: r.userId, userName: r.userName, score: r.score, rank: r.rank })),
    };
  }

  // ─── End Game ────────────────────────────────────────────────

  private endGame(): void {
    if (!this.isRunning) return;
    logger.info({
      event: 'cursor_curling:game_end',
      lobbyId: this.context.lobbyId,
      endsPlayed: this.state.results.length,
    });
    this.logAction('game_end', {
      finalScores: this.scoresRecord(),
      placements: this.computeRankings().map((r) => ({ userId: r.userId, placement: r.rank, score: r.score })),
    });
    this.cleanup();
    this.context.onComplete(this.computeResults());
  }

  // ─── Helpers ─────────────────────────────────────────────────

  private nameOf(userId: string): string {
    return this.context.players.get(userId)?.userName ?? 'Unknown';
  }

  private isConnected(userId: string): boolean {
    return this.context.players.get(userId)?.isConnected !== false;
  }

  private scoresRecord(): Record<string, number> {
    const scores: Record<string, number> = {};
    for (const [uid, score] of this.state.scores) scores[uid] = score;
    return scores;
  }
}

// ─── Pure helpers ────────────────────────────────────────────────

/** Every stone's position, to a tenth of a pixel: two numbers a stone, the whole of a position broadcast. */
function positions(stones: readonly Stone[]): Point[] {
  return stones.map((st) => [round1(st.x), round1(st.y)] as const);
}

function round4(value: number): number {
  return Math.round(value * 10_000) / 10_000;
}

function sameSet(a: ReadonlySet<string>, b: ReadonlySet<string>): boolean {
  if (a.size !== b.size) return false;
  for (const v of a) if (!b.has(v)) return false;
  return true;
}
