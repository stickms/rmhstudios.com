/**
 * How often the game's APIs (worlds, harbours, cloud saves) turn players away, and why: the names those counters have,
 * and their sum over the processes for the admin performance page. Client-safe. `refusals.server.ts` counts.
 */

export const REFUSAL_PREFIX = 'refused|';

export interface RefusalRow {
  api: string;
  code: string;
  version: string;
  count: number;
}

/**
 * The game's version from its User-Agent, which anybody can write: only this form is taken. A release before 0.6.3
 * sends Godot's own ('older'). A browser is the site, whatever else asks is 'other'.
 */
export function gameVersion(userAgent: string | null): string {
  const named = /^IndustrialMessiah\/(\d{1,3}\.\d{1,3}\.\d{1,3})\b/.exec(userAgent ?? '');
  if (named) return named[1]!;
  if (userAgent?.startsWith('GodotEngine/')) return 'older';
  if (userAgent?.startsWith('Mozilla/')) return 'site';
  return 'other';
}

/** The refusals among the counters of several processes, added up, most first. */
export function sumRefusals(counters: Array<Record<string, number>>): RefusalRow[] {
  const sums = new Map<string, number>();
  for (const process of counters) {
    for (const [name, n] of Object.entries(process)) {
      if (name.startsWith(REFUSAL_PREFIX)) sums.set(name, (sums.get(name) ?? 0) + n);
    }
  }
  return [...sums]
    .sort(([a, x], [b, y]) => y - x || (a < b ? -1 : a > b ? 1 : 0))
    .map(([name, count]) => {
      const [, api = '', code = '', version = ''] = name.split('|');
      return { api, code, version, count };
    });
}
