/**
 * TF2's holidays by date (game/shared/econ/econ_holidays.cpp), which the main menu dresses up for: its
 * background's `if_halloween_3` / `if_christmas_0` blocks, and which characters may stand on it
 * (scripts/characterbackgrounds.txt). Pure; the caller passes the date and the dice.
 */

import { parseCached } from '@/lib/tf2-hud/scene/build';
import type { Screen } from '@/lib/tf2-hud/layout/geometry';

const DAY = 86_400_000;
const md = (d: Date) => (d.getUTCMonth() + 1) * 100 + d.getUTCDate();
/** Inclusive month-day range, over the new year when `from` is after `to`. */
const between = (d: Date, from: number, to: number) => {
  const n = md(d);
  return from <= to ? n >= from && n <= to : n >= from || n <= to;
};

/** `CCyclicalHoliday g_Holiday_FullMoon`: every 29.53 days from a known one, a day either side. */
const FULL_MOON = Date.UTC(2026, 10, 24);
const MOON_DAYS = 29.53;
function fullMoon(d: Date): boolean {
  const days = (d.getTime() - FULL_MOON) / DAY;
  const phase = ((days % MOON_DAYS) + MOON_DAYS) % MOON_DAYS;
  return Math.min(phase, MOON_DAYS - phase) <= 1;
}

const SUMMER = [Date.UTC(2026, 5, 16), Date.UTC(2026, 8, 16)] as const;

/** `s_HolidayChecks`, in its order: the first that holds names the menu's condition. */
const CHECKS: readonly (readonly [string, (d: Date) => boolean])[] = [
  ['birthday', (d) => between(d, 823, 825)],
  ['halloween', (d) => between(d, 1001, 1108)],
  ['christmas', (d) => between(d, 1201, 108)],
  ['valentines', (d) => between(d, 213, 215)],
  ['fullmoon', fullMoon],
  ['april_fools', (d) => between(d, 331, 402)],
  ['soldier', (d) => between(d, 412, 414)],
  ['summer', (d) => d.getTime() >= SUMMER[0] && d.getTime() <= SUMMER[1]],
];

/** Every holiday on that day (a full moon can fall in December). */
export const holidaysOn = (d: Date): string[] => CHECKS.filter(([, on]) => on(d)).map(([name]) => name);

const restrictionHolds = (restriction: string, on: readonly string[]) =>
  restriction.split('_or_').some((name) => on.includes(name));

export interface MenuLook {
  /** The `if_*` blocks of mainmenuoverride.res that apply, but for the screen's shape. */
  conditions: readonly string[];
  /** The character's image, or null when this background has its own figures. */
  character: string | null;
}

/**
 * What `CHudMainMenuOverride` picks once when the menu loads: the holiday's background, and a character by
 * weight. `roll(n)` is a random integer below `n`.
 */
export function menuLook(characters: string | undefined, date: Date, roll: (n: number) => number): MenuLook {
  const on = holidaysOn(date);
  const first = on[0];
  const conditions: string[] = first ? [`if_${first}`] : [];
  let figures = true;
  if (first === 'halloween') {
    const n = roll(6);
    conditions.push(`if_halloween_${n}`);
    figures = n !== 3 && n !== 4;
  } else if (first === 'christmas') conditions.push(`if_christmas_${roll(2)}`);
  if (!figures) return { conditions, character: null };

  const seasonal = on.some((h) => h === 'summer' || h === 'halloween' || h === 'fullmoon' || h === 'christmas');
  const pool: string[] = [];
  const top = characters ? parseCached(characters).roots.find((n) => n.children) : undefined;
  for (const c of top?.children ?? []) {
    if (!c.children) continue;
    const get = (key: string) => c.children?.find((x) => x.key.text.toLowerCase() === key)?.value?.text;
    const image = get('image');
    // A war's or an operation's characters come out only while it runs.
    if (!image || !/^[\w./]+$/.test(image) || get('war_restriction')) continue;
    const restriction = get('holiday_restriction');
    let weight = Number(get('weight') ?? 1) || 0;
    if (restriction) weight = restrictionHolds(restriction, on) ? Math.max(weight, 6) : 0;
    else if (seasonal) weight = 0;
    for (let i = 0; i < Math.min(weight, 100); i++) pool.push(image);
  }
  return { conditions, character: pool.length ? (pool[roll(pool.length)] ?? pool[0]) : null };
}

/** The shape condition of `LoadControlSettings`. */
export const shapeCondition = (screen: Screen): string => (screen.w / Math.max(1, screen.h) >= 1.6 ? 'if_wider' : 'if_taller');
