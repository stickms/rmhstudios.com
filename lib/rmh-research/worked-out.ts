/**
 * "Worked out by RMH": what the data says about itself, computed and never written by hand (FINAL.md section 8.3).
 * Pure: counts in, findings out. A finding states a number the sources do not state. Citing works dated before the
 * paper existed, references dated after it, and the spread between the witnesses to its citation count.
 */
export interface YearCountLike {
  year: number;
  count: number;
}

export interface WitnessReading {
  siglum: string;
  value: number | null;
}

export interface WorkedOutInput {
  /** The year the paper was published. Nothing about time is worked out without it. */
  year: number | null;
  /** Works citing the paper, per publication year (null: not counted). */
  citing: readonly YearCountLike[] | null;
  /** Works the paper cites, per publication year (null: not counted). */
  references: readonly YearCountLike[] | null;
  /** The witnesses to the citation count, in order. */
  witnesses: readonly WitnessReading[];
}

export type Finding =
  | { kind: 'citing-before'; count: number; from: number; to: number; year: number }
  | { kind: 'references-after'; count: number; total: number; latest: number; year: number }
  | { kind: 'spread'; spread: number; high: string; low: string };

const sum = (rows: readonly YearCountLike[]) => rows.reduce((n, r) => n + r.count, 0);

/** The findings, in the order the page lists them. An empty list says nothing is worked out. */
export function workedOut(input: WorkedOutInput): Finding[] {
  const out: Finding[] = [];
  const { year } = input;
  if (year != null && input.citing) {
    const before = input.citing.filter((r) => r.year < year && r.count > 0);
    if (before.length) {
      out.push({
        kind: 'citing-before',
        count: sum(before),
        from: Math.min(...before.map((r) => r.year)),
        to: Math.max(...before.map((r) => r.year)),
        year,
      });
    }
  }
  if (year != null && input.references) {
    const after = input.references.filter((r) => r.year > year && r.count > 0);
    if (after.length) {
      out.push({
        kind: 'references-after',
        count: sum(after),
        total: sum(input.references),
        latest: Math.max(...after.map((r) => r.year)),
        year,
      });
    }
  }
  const read = input.witnesses.filter((w): w is { siglum: string; value: number } => w.value !== null);
  if (read.length > 1) {
    const high = read.reduce((a, b) => (b.value > a.value ? b : a));
    const low = read.reduce((a, b) => (b.value < a.value ? b : a));
    if (high.value > low.value) out.push({ kind: 'spread', spread: high.value - low.value, high: high.siglum, low: low.siglum });
  }
  return out;
}

/** A year row of the time figure: the paper's references and citing works for that year, and which side of the paper it falls. */
export interface TimeRow {
  year: number;
  references: number;
  citing: number;
}

/** The two per-year lists merged into one table, oldest first. */
export function timeRows(citing: readonly YearCountLike[], references: readonly YearCountLike[]): TimeRow[] {
  const by = new Map<number, TimeRow>();
  for (const r of references) by.set(r.year, { year: r.year, references: r.count, citing: 0 });
  for (const c of citing) {
    const row = by.get(c.year);
    if (row) row.citing = c.count;
    else by.set(c.year, { year: c.year, references: 0, citing: c.count });
  }
  return [...by.values()].sort((a, b) => a.year - b.year);
}
