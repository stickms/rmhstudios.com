/** Dice that fall the same every time. */
export function dice(seed: number) {
  let s = seed | 0;
  const next = () => {
    s = (s + 0x6d2b79f5) | 0;
    let t = s;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
  const upTo = (n: number) => Math.floor(next() * n);
  return {
    next,
    upTo,
    pick: <T>(list: readonly T[]): T => list[upTo(list.length)]!,
    chance: (p: number) => next() < p,
  };
}
export type Dice = ReturnType<typeof dice>;

/** To where two libraries' `pow` agree. */
export const near = (n: number): number => Math.round(n * 1e7) / 1e7;
