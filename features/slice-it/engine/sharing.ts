/**
 * Slice It — what is worth sharing, and what a flag is worth (`X5`, `R7`,
 * `X4`, `H10`).
 *
 * Three policies that all answer the same shape of question — *is this run
 * special enough to do something about* — and all three get it wrong in the
 * same way if written casually: by firing on something that happens every
 * session.
 *
 * Pure and browser-safe, so the results screen and the score route agree about
 * whether a run was noteworthy without asking each other.
 */

/* ─── X5 — posting a run to the feed ─────────────────────────────────────── */

/* ─── H10 — the shareable card ───────────────────────────────────────────── */

/* ─── X4 — battle pass XP ────────────────────────────────────────────────── */

/* ─── R7 — escalating a pattern, never a run ─────────────────────────────── */

/**
 * Suspicion above which a run enters the review queue.
 *
 * `integrity.ts` is explicit that its statistical layer flags and never
 * rejects, because "a false positive on a legitimate record run is worse than a
 * false negative on one cheated score". This threshold inherits that: it decides
 * what a moderator LOOKS at, and nothing here decides an outcome.
 */
export const REVIEW_SUSPICION = 0.8;

/**
 * Flagged runs in the window before a player is escalated.
 *
 * **A pattern, never one run.** A single tight-timing run is a player having a
 * very good night; five in a week is a program. This number is the whole
 * difference between a review queue and an accusation machine, and it is set
 * high deliberately — the cost of missing a cheater for another week is far
 * below the cost of accusing somebody who is simply good.
 */
const ESCALATE_AFTER = 5;
export const ESCALATE_WINDOW_DAYS = 7;

export function shouldEscalate(recentFlagged: number): boolean {
  return recentFlagged >= ESCALATE_AFTER;
}
