/**
 * Slice It — the multiplayer modes, as pure policy.
 *
 * `N3` (co-op), `N4` (attack), `N5` (elimination), `N6` (matchmaking), `N8`
 * (queue and host rotation) and `N10` (ghost races). Every one of these is a
 * rule the SERVER has to apply, and every one of them is currently a rule
 * nowhere.
 *
 * Deliberately free of socket.io, the database and the lobby type: the handler is
 * 1900 lines and untestable, and a policy that lives inside it cannot be
 * exercised without standing up a hub. These are functions over values.
 */

/* ─── N3 — co-op ─────────────────────────────────────────────────────────── */

export type CoopMode = 'lane' | 'section';

/* ─── N4 — attack mode ───────────────────────────────────────────────────── */

export type AttackKind = 'laneCover' | 'blackout' | 'shake';

/**
 * The attack catalogue.
 *
 * **All strictly cosmetic, all time-boxed.** An attack that changed the target's
 * chart would make their score incomparable, which defeats the leaderboard the
 * match writes to — so nothing here touches note data, timing windows or
 * anything a score is derived from. They make the playfield harder to READ for
 * a few seconds, which is a skill test, not a different chart.
 */
const ATTACKS = {
  laneCover: {
    durationMs: 4000,
    cost: 1,
  },
  /** Judgement popups hidden — the feedback channel, not the notes. */
  blackout: {
    durationMs: 2000,
    cost: 2,
  },
  shake: {
    durationMs: 3000,
    cost: 1,
  },
} as const satisfies Record<
  AttackKind,
  {
    durationMs: number;
    cost: number;
  }
>;

/** Combo milestones that grant a charge. */
const ATTACK_CHARGE_AT = [50, 100, 200, 350, 500, 750, 1000];
/** Most charges one player may hold. */
export const MAX_ATTACK_CHARGES = 3;

/** Charges earned by reaching a combo, given the highest milestone already paid. */
export function chargesEarned(combo: number, lastPaidMilestone: number): number {
  let earned = 0;
  for (const milestone of ATTACK_CHARGE_AT) {
    if (milestone > lastPaidMilestone && combo >= milestone) earned++;
  }
  return earned;
}

export interface AttackResult {
  ok: boolean;
  /** The attack actually delivered — may differ from the one requested. */
  kind: AttackKind;
  chargesLeft: number;
  untilMs: number;
  reason?: 'no-charges' | 'self' | 'unknown-target';
}

/**
 * Resolve an attack server-side.
 *
 * The charge count comes from the server's own tally; a client that says it has
 * five is not asked. The signature takes it explicitly for that reason — there
 * is no path here that reads a number off the wire.
 *
 * **Accessibility overrides the mechanic.** A player with reduced-flash on
 * (`A2`) receives a lane cover instead of a blackout: the attacker still pays,
 * the target is still inconvenienced, and nobody's photosensitivity setting is
 * overridden by another player's item. An attack that can defeat an
 * accessibility setting is a hazard, not a mechanic.
 */
export function resolveAttack(input: {
  kind: AttackKind;
  charges: number;
  now: number;
  attackerId: string;
  targetId: string;
  targetReducedFlash: boolean;
}): AttackResult {
  const spec = ATTACKS[input.kind];
  if (input.attackerId === input.targetId) {
    return {
      ok: false,
      kind: input.kind,
      chargesLeft: input.charges,
      untilMs: 0,
      reason: 'self',
    };
  }
  if (input.charges < spec.cost) {
    return {
      ok: false,
      kind: input.kind,
      chargesLeft: input.charges,
      untilMs: 0,
      reason: 'no-charges',
    };
  }

  const kind: AttackKind = input.targetReducedFlash && input.kind === 'blackout' ? 'laneCover' : input.kind;
  return {
    ok: true,
    kind,
    chargesLeft: input.charges - spec.cost,
    // The DELIVERED attack's duration, not the requested one's — a substituted
    // lane cover lasts as long as a lane cover.
    untilMs: input.now + ATTACKS[kind].durationMs,
  };
}

/* ─── N5 — elimination ───────────────────────────────────────────────────── */

/** Fractions of the song at which the last-placed player is knocked out. */
const ELIMINATION_CHECKPOINTS = [0.25, 0.5, 0.75];

export interface EliminationSeat {
  id: string;
  score: number;
  eliminated: boolean;
}

/**
 * Who, if anyone, is out at this moment.
 *
 * `elapsedFraction` must come from the SERVER's clock. Evaluating it on
 * client-reported progress would let a client claim to be at 74% forever and
 * never face a checkpoint.
 *
 * Never eliminates below two players: a mode that knocks out the second-to-last
 * player leaves one person playing alone against nobody, which is not the end
 * of a match, it is a bug that looks like one.
 */
export function elimination(
  seats: readonly EliminationSeat[],
  checkpointsPassed: number,
  elapsedFraction: number,
): {
  eliminate: string | null;
  checkpointsPassed: number;
} {
  const next = ELIMINATION_CHECKPOINTS[checkpointsPassed];
  if (next === undefined || elapsedFraction < next) {
    return {
      eliminate: null,
      checkpointsPassed,
    };
  }

  const alive = seats.filter((seat) => !seat.eliminated);
  // The checkpoint is CONSUMED either way. Leaving it unconsumed when there are
  // too few players would re-evaluate it on every tick for the rest of the song.
  if (alive.length <= 2)
    return {
      eliminate: null,
      checkpointsPassed: checkpointsPassed + 1,
    };

  // Lowest score. Ties broken by seat order rather than randomly, so the
  // outcome is explicable — "you were behind and joined later" beats "the
  // server rolled a die".
  let worst = alive[0];
  for (const seat of alive) {
    if (seat.score < worst.score) worst = seat;
  }
  return {
    eliminate: worst.id,
    checkpointsPassed: checkpointsPassed + 1,
  };
}

/* ─── N6 — skill-based matchmaking ───────────────────────────────────────── */

/* ─── N8 — lobby queue and host rotation ─────────────────────────────────── */

/** How many tracks a lobby queue holds. */
const MAX_QUEUE_LENGTH = 20;

/**
 * Advance the picker to the next seat.
 *
 * Rotation is by SEAT INDEX, not by socket id. A reconnect mints a new socket
 * id, so rotating on that would hand the pick to whoever last had a wifi blip —
 * and would silently skip anyone who never dropped.
 *
 * Wraps, and survives a shrinking lobby: when the picker leaves, the index that
 * was theirs now belongs to whoever moved into that slot, which is the least
 * surprising behaviour available.
 */
export function nextPicker(current: number, seatCount: number): number {
  if (seatCount <= 0) return 0;
  return (current + 1) % seatCount;
}

/** Push a chart onto a lobby queue, bounded and without duplicates. */
export function enqueueChart(queue: readonly string[], chartId: string): string[] {
  if (queue.includes(chartId)) return [...queue];
  if (queue.length >= MAX_QUEUE_LENGTH) return [...queue];
  return [...queue, chartId];
}

/** Pop the next chart. Returns the rest so the caller never mutates in place. */
export function dequeueChart(queue: readonly string[]): {
  next: string | null;
  rest: string[];
} {
  if (queue.length === 0)
    return {
      next: null,
      rest: [],
    };
  return {
    next: queue[0],
    rest: queue.slice(1),
  };
}

/* ─── N10 — async ghost races ────────────────────────────────────────────── */

/* ─── N12 — rejoining a match in progress ────────────────────────────────── */

/**
 * How far into a song a returning player may still take a competing seat.
 *
 * 20%. Past that, the remainder is a different chart from the one everyone else
 * played and a "partial credit" score would be a number on the same board that
 * means something else. They watch instead, which is `N1`'s spectator seat and
 * costs nothing.
 */
const REJOIN_COMPETE_FRACTION = 0.2;

export type RejoinOutcome =
  | {
      kind: 'compete';
      seekTo: number;
      fromSeconds: number;
    }
  | {
      kind: 'spectate';
      reason: 'too-late';
    }
  | {
      kind: 'refused';
      reason: 'no-seat' | 'not-playing';
    };

/**
 * What a returning player gets.
 *
 * Nothing about the other seats changes, which is what keeps the room's timing
 * guarantees intact: the returning player is a NEW participant in an existing
 * match, not a rewind of it. A rejoin that paused or restarted the room would
 * punish six people for one person's wifi.
 */
export function resolveRejoin(input: {
  hadSeat: boolean;
  state: string;
  elapsedSeconds: number;
  songDuration: number;
}): RejoinOutcome {
  if (!input.hadSeat)
    return {
      kind: 'refused',
      reason: 'no-seat',
    };
  if (input.state !== 'playing')
    return {
      kind: 'refused',
      reason: 'not-playing',
    };

  const duration = input.songDuration > 0 ? input.songDuration : 1;
  const fraction = input.elapsedSeconds / duration;
  if (fraction > REJOIN_COMPETE_FRACTION)
    return {
      kind: 'spectate',
      reason: 'too-late',
    };

  return {
    kind: 'compete',
    // Seek to where everyone else is, not to zero. A player who rejoins to the
    // start of the song is playing a different song from the room.
    seekTo: Math.max(0, input.elapsedSeconds),
    fromSeconds: Math.max(0, input.elapsedSeconds),
  };
}
