/** Sorts `x.y.z` versions, the newest first. Client-safe. */
export function compareVersions(a: string, b: string): number {
  const [x, y] = [a, b].map((v) => v.split('.').map(Number));
  for (let i = 0; i < 3; i++) {
    const difference = (y![i] ?? 0) - (x![i] ?? 0);
    if (difference) return difference;
  }
  return 0;
}
