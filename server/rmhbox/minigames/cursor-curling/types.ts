/**
 * RMHbox — Cursor Curling Minigame Types
 */

import type { Slide, Stone } from '@/lib/rmhbox/cursor-curling/physics';
import type { AwardStats, EndStoneScore } from '@/lib/rmhbox/cursor-curling/rules';

export type CCPhase = 'END_START' | 'AIM' | 'SLIDE' | 'SETTLE' | 'END_SUMMARY';

/** One stone's line in a finished end. */
export interface CCEndStone extends EndStoneScore {
  userName: string;
}

/** A finished end, sent when it is scored and kept for history. */
export interface CCEndResult {
  endNumber: number;
  throwOrder: string[];
  stones: CCEndStone[];
  closestUserIds: string[];
  /** Points each player took this end (rings and the closest bonus). */
  endPoints: Record<string, number>;
  /** Running totals after this end. */
  totals: Record<string, number>;
}

export interface CursorCurlingState {
  /** Everyone in the match, in the order they sat down. */
  seats: string[];
  participants: Set<string>;
  totalEnds: number;
  aimSeconds: number;
  /** 0-based; -1 before the first end. */
  endIndex: number;
  phase: CCPhase;
  /** This end's throwing order and how far through it we are. */
  order: string[];
  throwIndex: number;
  /** The end's stones in throw order, at rest (the thrown one is in `slide` while it moves). */
  rink: Stone[];
  /** `owners[i]` threw `rink[i]`. */
  owners: string[];
  /** The throw being simulated, or null. */
  slide: Slide | null;
  /** Each sweeper's recent counted strokes, in simulation milliseconds. */
  strokes: Map<string, number[]>;
  /** The tick of each sweeper's last counted stroke (one a tick). */
  lastStrokeTick: Map<string, number>;
  /** Strokes counted this throw, per sweeper. */
  throwStrokes: Map<string, number>;
  /** Sweepers whose strokes are keeping the stone swept right now. */
  sweepers: Set<string>;
  /** Ticks at which the thrown stone was swept this throw, as inclusive runs. */
  sweepRuns: Array<[number, number]>;
  scores: Map<string, number>;
  stats: Map<string, AwardStats>;
  results: CCEndResult[];
  phaseStartedAt: number;
  phaseEndsAt: number;
  aimEndsAt: number;
}

export interface GameLogAction {
  seq: number;
  type: string;
  payload: Record<string, unknown>;
  timestamp: number;
}
