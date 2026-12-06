/**
 * RMHbox — Cursor Curling rules: who throws when, how an end is scored, and the awards.
 *
 * Pure. The hub feeds it positions it simulated itself; nothing here reads a client's number.
 */

import type { Award } from '../types';
import { ranksWithTies } from '../ranking-file/scoring';
import {
  CU_BULLSEYE_RADIUS,
  CU_HOUSE_RADIUS,
  CU_INNER_RADIUS,
  CU_OUTER_RADIUS,
  distanceToButton,
  type Stone,
} from './physics';
import { CC_LONG_TABLE, CC_LONG_TABLE_ENDS } from './settings';

// ─── Points (docs/rmhbox/design-spec/minigames-3.md §3.3.6) ───

export const CU_BULLSEYE_POINTS = 100;
export const CU_INNER_POINTS = 60;
export const CU_OUTER_POINTS = 30;
export const CU_HOUSE_POINTS = 10;
export const CU_CLOSEST_BONUS = 50;

export type Zone = 'button' | 'inner' | 'outer' | 'house' | 'out';

/** The ring a distance from the button falls in (a stone on a ring's edge counts for that ring). */
export function zoneOf(distance: number): Zone {
  if (distance <= CU_BULLSEYE_RADIUS) return 'button';
  if (distance <= CU_INNER_RADIUS) return 'inner';
  if (distance <= CU_OUTER_RADIUS) return 'outer';
  if (distance <= CU_HOUSE_RADIUS) return 'house';
  return 'out';
}

export function pointsOf(zone: Zone): number {
  switch (zone) {
    case 'button':
      return CU_BULLSEYE_POINTS;
    case 'inner':
      return CU_INNER_POINTS;
    case 'outer':
      return CU_OUTER_POINTS;
    case 'house':
      return CU_HOUSE_POINTS;
    case 'out':
      return 0;
  }
}

/** The ring a stone ended in: out of play is out whatever its position. */
export function stoneZone(stone: Pick<Stone, 'x' | 'y' | 'inPlay'>): Zone {
  return stone.inPlay ? zoneOf(distanceToButton(stone.x, stone.y)) : 'out';
}

// ─── Order ───

/**
 * Seat order, reversed on every other end so nobody always throws last. `seats` is the order players sat down in.
 */
export function throwOrder(seats: readonly string[], endIndex: number): string[] {
  const order = [...seats];
  return endIndex % 2 === 1 ? order.reverse() : order;
}

/** Ends to play: the host's number, or two with seven or more players. */
export function endsToPlay(playerCount: number, chosen: number): number {
  return playerCount >= CC_LONG_TABLE ? Math.min(chosen, CC_LONG_TABLE_ENDS) : chosen;
}

// ─── Scoring an end ───

export interface EndStoneInput {
  userId: string;
  x: number;
  y: number;
  inPlay: boolean;
}

export interface EndStoneScore extends EndStoneInput {
  /** Distance from the button, whether or not the stone is in play. */
  distance: number;
  zone: Zone;
  /** The ring's points. */
  ringPoints: number;
  /** The closest stone to the button in the house (every one of an exact tie) gets the bonus. */
  closest: boolean;
  /** Ring points plus the closest bonus. */
  points: number;
}

/** Score an end's stones: ring points for each, plus 50 for the stone closest to the button (it must be in the house). */
export function scoreEnd(stones: readonly EndStoneInput[]): EndStoneScore[] {
  const scored = stones.map((s) => {
    const distance = distanceToButton(s.x, s.y);
    const zone = s.inPlay ? zoneOf(distance) : 'out';
    return { ...s, distance, zone, ringPoints: pointsOf(zone), closest: false, points: pointsOf(zone) };
  });
  const inHouse = scored.filter((s) => s.zone !== 'out');
  if (inHouse.length > 0) {
    const best = Math.min(...inHouse.map((s) => s.distance));
    for (const s of inHouse) {
      if (s.distance - best < 1e-9) {
        s.closest = true;
        s.points = s.ringPoints + CU_CLOSEST_BONUS;
      }
    }
  }
  return scored;
}

/** Placings from totals: equal totals share a place and the next place is skipped. */
export function placeScores<T extends { score: number }>(entries: readonly T[]): Array<T & { rank: number }> {
  return ranksWithTies([...entries].sort((a, b) => b.score - a.score));
}

// ─── Takeouts and brooms ───

/**
 * Opponents' stones a throw knocked out of the house: in the house before it (in play, within 100 px of the button),
 * not after (out of play or beyond the house). `owners[i]` owns `before[i]`; the thrower's own stones do not count.
 */
export function countTakeouts(
  before: readonly Stone[],
  after: readonly Stone[],
  owners: readonly string[],
  thrower: string,
): number {
  let count = 0;
  for (let i = 0; i < before.length; i++) {
    const was = before[i]!;
    const now = after[i];
    if (!now || owners[i] === thrower) continue;
    if (stoneZone(was) === 'out') continue;
    if (stoneZone(now) === 'out') count += 1;
  }
  return count;
}

/**
 * Sweep strokes that changed a ring: if the thrown stone ended in a different ring than it would have unswept, each
 * sweeper is credited with the strokes they landed in that throw. Otherwise nobody is.
 */
export function broomCredit(
  swept: Zone,
  unswept: Zone,
  strokesBySweeper: Readonly<Record<string, number>>,
): Record<string, number> {
  if (swept === unswept) return {};
  const credit: Record<string, number> = {};
  for (const [id, strokes] of Object.entries(strokesBySweeper)) if (strokes > 0) credit[id] = strokes;
  return credit;
}

// ─── Awards ───

export interface AwardStats {
  /** Ends in which the player's stone was the closest to the button. */
  buttons: number;
  /** Sweep strokes that changed a ring. */
  broomStrokes: number;
  /** Opponents' stones knocked out of the house. */
  takeouts: number;
}

export function emptyStats(): AwardStats {
  return { buttons: 0, broomStrokes: 0, takeouts: 0 };
}

/** The most of each stat (above zero) takes its award; a tie shares it. */
export function computeAwards(stats: ReadonlyMap<string, AwardStats>): Award[] {
  const awards: Award[] = [];
  const ids = [...stats.keys()];
  const top = (pick: (s: AwardStats) => number) => {
    const best = Math.max(0, ...ids.map((id) => pick(stats.get(id)!)));
    return { best, winners: best > 0 ? ids.filter((id) => pick(stats.get(id)!) === best) : [] };
  };

  const button = top((s) => s.buttons);
  for (const userId of button.winners) {
    awards.push({
      userId,
      title: 'Button',
      description:
        button.best === 1 ? 'Closest to the button in an end' : `Closest to the button in ${button.best} ends`,
      icon: 'target',
    });
  }
  const broom = top((s) => s.broomStrokes);
  for (const userId of broom.winners) {
    awards.push({
      userId,
      title: 'Broom',
      description: `${broom.best} sweep strokes that changed a ring`,
      icon: 'waves',
    });
  }
  const takeout = top((s) => s.takeouts);
  for (const userId of takeout.winners) {
    awards.push({
      userId,
      title: 'Takeout',
      description:
        takeout.best === 1
          ? "Knocked an opponent's stone out of the house"
          : `Knocked ${takeout.best} stones out of the house`,
      icon: 'zap',
    });
  }
  return awards;
}
