/**
 * When things happened, for the panels the game animates by its own clock: a captured point's flash, the
 * portraits of the match bar dropping, the seconds added to a timer, the notices that stay for fifteen.
 *
 * The HUD state says what is; `HudMoments` watches it go by and keeps when it changed. Times are the
 * state's own clock (`HudState.now`).
 */

import { TF_TEAM_BLUE, TF_TEAM_RED } from '../../core/constants';
import type { HudScoreRow, HudState, HudTimer } from '../hud-state';

/** `delta_lifetime` of the timers (hudobjectivetimepanel.res). */
export const TIME_ADDED_SECONDS = 1.5;

export interface PlayerMoments {
  dead: boolean;
  /** When he last died or came back, null before either was seen. */
  changedAt: number | null;
  /** The class he died as; what a dead enemy's portrait shows (0 when his death was not seen). */
  diedAs: number;
}

export interface PointMoments {
  /** When the running capture began, and by which team. */
  cappingSince: number | null;
  /** The last completed capture. */
  capturedAt: number | null;
  capturedBy: number;
}

export interface TimeAdded {
  at: number;
  seconds: number;
}

export type ClockName = 'main' | 'red' | 'blue';

/** To every HUD but his own, a Spy who feigns is dead. */
export const looksDead = (r: HudScoreRow): boolean => r.dead || !!r.feigning;

const CREDIT_TICK = 0.05;

export class HudMoments {
  readonly players = new Map<number, PlayerMoments>();
  readonly points = new Map<number, PointMoments>();
  /** Payload carts, in the state's order: when each last started to move. */
  readonly carts: (number | null)[] = [];
  readonly timeAdded: Record<ClockName, TimeAdded[]> = { main: [], red: [], blue: [] };
  /** The team goal's notice came up in this round. */
  goalAt: number | null = null;
  stalemateAt: number | null = null;
  /** King of the Hill: when the clock that runs last changed. */
  clockChangedAt: number | null = null;
  /** Mann vs. Machine: the credits on the counter, which runs after the real number. */
  credits = 0;
  private creditsTick = 0;
  private prev: HudState | null = null;

  /** The next state. Call once per state, before the panels are built from it. */
  observe(state: HudState): void {
    const prev = this.prev;
    if (prev && (state.now < prev.now || state.match.map !== prev.match.map)) this.reset();
    const before = this.prev;
    if (before === state) return;
    this.prev = state;
    this.observePlayers(state);
    this.observePoints(before, state);
    this.observeCarts(before, state);
    this.observeClocks(before, state);
    this.observeRound(before, state);
    this.observeCredits(before, state);
  }

  reset(): void {
    this.prev = null;
    this.players.clear();
    this.points.clear();
    this.carts.length = 0;
    for (const list of Object.values(this.timeAdded)) list.length = 0;
    this.goalAt = null;
    this.stalemateAt = null;
    this.clockChangedAt = null;
    this.credits = 0;
  }

  private observePlayers(state: HudState): void {
    const here = new Set<number>();
    for (const r of state.scoreboard) {
      here.add(r.id);
      const dead = looksDead(r);
      const was = this.players.get(r.id);
      if (!was) this.players.set(r.id, { dead, changedAt: null, diedAs: 0 });
      else if (was.dead !== dead) {
        was.dead = dead;
        was.changedAt = state.now;
        if (dead) was.diedAs = r.cls;
      }
    }
    for (const id of this.players.keys()) if (!here.has(id)) this.players.delete(id);
  }

  private observePoints(before: HudState | null, state: HudState): void {
    for (const p of state.match.controlPoints) {
      const was = before?.match.controlPoints.find((q) => q.index === p.index);
      let m = this.points.get(p.index);
      if (!m) this.points.set(p.index, (m = { cappingSince: null, capturedAt: null, capturedBy: 0 }));
      if (!p.cappingTeam) m.cappingSince = null;
      else if (p.cappingTeam !== was?.cappingTeam) m.cappingSince = state.now;
      if (was && was.owner !== p.owner) {
        // A new round hands the points back: only a capture in play is one.
        const taken = p.owner && state.match.roundState !== 'preround' && was.cappingTeam === p.owner;
        m.capturedAt = taken ? state.now : null;
        m.capturedBy = taken ? p.owner : 0;
      }
    }
  }

  private observeCarts(before: HudState | null, state: HudState): void {
    const carts = state.match.payloads;
    this.carts.length = carts.length;
    carts.forEach((c, i) => {
      const was = before?.match.payloads[i];
      const moving = (c.speedLevel ?? 0) > 0;
      if (was && moving && !was.speedLevel) this.carts[i] = state.now;
      else this.carts[i] ??= null;
    });
  }

  private observeClocks(before: HudState | null, state: HudState): void {
    const running = before?.match.roundState === 'running' && state.match.roundState === 'running';
    const passed = before ? state.now - before.now : 0;
    const added = (name: ClockName, from: number | undefined, to: number | undefined) => {
      const list = this.timeAdded[name];
      while (list.length && state.now - list[0].at > TIME_ADDED_SECONDS) list.shift();
      if (!running || from === undefined || to === undefined) return;
      const jump = to - from;
      // Time runs down between two states, or stands still while the clock is paused.
      const seconds = Math.round(jump > 0 ? jump + (from > 0 ? passed : 0) : Math.min(0, jump + passed));
      if (seconds >= 1 || seconds <= -2) list.push({ at: state.now, seconds });
    };
    const same = (a?: HudTimer | null, b?: HudTimer | null) => !!a && !!b && a.id === b.id && a.setup === b.setup;
    const a = before?.match;
    const b = state.match;
    if (a?.koth && b.koth && a.koth.active !== b.koth.active) this.clockChangedAt = state.now;
    added('main', same(a?.timer, b.timer) ? a?.timer?.remaining : undefined, b.timer?.remaining);
    added('red', a?.koth?.red, b.koth?.red);
    added('blue', a?.koth?.blue, b.koth?.blue);
  }

  /** `CCurrencyStatusPanel::UpdateHUD`: every 50 ms a hundred, ten or one nearer. */
  private observeCredits(before: HudState | null, state: HudState): void {
    const goal = state.mvm?.credits;
    if (goal === undefined || !before?.mvm || state.freezecam) this.creditsTick = state.now;
    if (goal === undefined || state.freezecam) return;
    for (; state.now - this.creditsTick >= CREDIT_TICK && this.credits !== goal; this.creditsTick += CREDIT_TICK) {
      const left = Math.abs(goal - this.credits);
      this.credits += Math.sign(goal - this.credits) * (left > 100 ? 100 : left > 10 ? 10 : 1);
    }
    if (this.credits === goal) this.creditsTick = state.now;
  }

  private observeRound(before: HudState | null, state: HudState): void {
    const { match: m, local } = state;
    if (m.roundState === 'stalemate' && m.mode !== 'arena') {
      if (before && before.match.roundState !== 'stalemate') this.stalemateAt = state.now;
    } else this.stalemateAt = null;
    // CHudTeamGoal: once a round, from when the player stands in it.
    const team = local?.team;
    const goal = team === TF_TEAM_RED ? m.goals?.red : team === TF_TEAM_BLUE ? m.goals?.blue : '';
    if (m.roundState !== 'preround' && m.roundState !== 'running') this.goalAt = null;
    else if (this.goalAt === null && goal && local?.alive) this.goalAt = state.now;
  }
}
