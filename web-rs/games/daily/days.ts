/** The days a daily puzzle's traces are played on (`web-rs/games/daily-<mode>/trace.ts`): the same seed, the same days. */
export function days(seed: number, count: number): string[] {
  // Four in five games walk from the launch week on; the rest are anywhere in twenty years.
  const start =
    seed % 5 === 0
      ? new Date(
          2018 + ((seed * 7) % 20),
          (seed * 5) % 12,
          ((seed * 11) % 28) + 1,
        )
      : new Date(2026, 3, 1 + (seed - 1) * count);
  return Array.from({ length: count }, (_, i) => {
    const d = new Date(
      start.getFullYear(),
      start.getMonth(),
      start.getDate() + i,
    );
    return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
  });
}

export function dateOf(key: string): Date {
  const [y, m, d] = key.split("-").map(Number);
  return new Date(y!, m! - 1, d!);
}
