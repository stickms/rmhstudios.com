/** What the week's strip and the year's paper are cut from: how much happened, and when. Pure and client-safe. */

/** The things a week and a year are made of, lowest note first. */
export const MARK_KINDS = ['checkIns', 'posts', 'likes', 'comments', 'followers', 'achievements'] as const;
export type MarkKind = (typeof MARK_KINDS)[number];

/** `[slot, count]` pairs of each kind, in order; a slot nothing happened in is left out. */
export type Marks = Record<MarkKind, Array<[slot: number, count: number]>>;

export const DAY_MS = 86_400_000;
/** A strip is seven UTC days of twelve two-hour slots. */
export const SLOT_HOURS = 2;
export const SLOTS_A_DAY = 24 / SLOT_HOURS;
export const WEEK_DAYS = 7;

export const emptyMarks = (): Marks => ({
  checkIns: [],
  posts: [],
  likes: [],
  comments: [],
  followers: [],
  achievements: [],
});

/** Rows as they leave the database, sorted into kinds. Slots before 0 are the days before, and are only summed. */
export function sortMarks(rows: ReadonlyArray<{ kind: string; slot: number; n: number }>): {
  marks: Marks;
  before: Record<MarkKind, number>;
} {
  const marks = emptyMarks();
  const before = Object.fromEntries(MARK_KINDS.map((k) => [k, 0])) as Record<MarkKind, number>;
  for (const { kind, slot, n } of rows) {
    if (!(kind in marks)) continue;
    if (slot < 0) before[kind as MarkKind] += n;
    else marks[kind as MarkKind].push([slot, n]);
  }
  for (const list of Object.values(marks)) list.sort((a, b) => a[0] - b[0]);
  return { marks, before };
}

export const totalOf = (marks: Marks, kind: MarkKind): number => marks[kind].reduce((sum, [, n]) => sum + n, 0);
