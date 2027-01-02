/** The histogram of playing time that a step of the guide keeps, and what is read back from it. Client-safe. */

/** Upper bounds in seconds, from 5 minutes to a day. One more bucket holds all beyond. */
export const PLAY_TIME_EDGES = [
  300, 600, 900, 1_800, 2_700, 3_600, 5_400, 7_200, 10_800, 14_400, 21_600, 28_800, 43_200, 86_400,
];

export function bucketOf(seconds: number): number {
  const at = PLAY_TIME_EDGES.findIndex((edge) => seconds < edge);
  return at < 0 ? PLAY_TIME_EDGES.length : at;
}

/** The median playing time, taken as even within its bucket; in the open bucket, its lower edge. */
export function medianSeconds(counts: ReadonlyMap<number, number>): number {
  const total = [...counts.values()].reduce((sum, n) => sum + n, 0);
  let before = 0;
  for (let bucket = 0; bucket <= PLAY_TIME_EDGES.length; bucket++) {
    const here = counts.get(bucket) ?? 0;
    if (here > 0 && before + here >= total / 2) {
      const from = bucket === 0 ? 0 : PLAY_TIME_EDGES[bucket - 1]!;
      const to = PLAY_TIME_EDGES[bucket] ?? from;
      return Math.round(from + ((total / 2 - before) / here) * (to - from));
    }
    before += here;
  }
  return 0;
}
