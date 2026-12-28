/**
 * The check-ins as piles of sheets: one sheet a day, one pile a run. A missed day starts the next pile.
 */
import type { StreakDay } from '@/lib/streak.contract';
import { daysBetween } from '@/lib/streaks/kinds';

export interface PileOfDays {
  days: StreakDay[];
  /** The run still going. */
  current: boolean;
}

/**
 * Group the days into runs, oldest first. The server's count is the truth for the run still going: a streak freeze
 * bridges a missed day, so its last `current` sheets are one pile even where the dates skip one.
 */
export function pilesOf(days: readonly StreakDay[], current: number): PileOfDays[] {
  const live = Math.min(current, days.length);
  const past = days.slice(0, days.length - live);
  const piles: PileOfDays[] = [];
  for (const day of past) {
    const last = piles.at(-1);
    if (last && daysBetween(last.days.at(-1)!.day, day.day) === 1) last.days.push(day);
    else piles.push({ days: [day], current: false });
  }
  if (live > 0) piles.push({ days: days.slice(days.length - live), current: true });
  return piles;
}

/** The first of 7, 30 and 100 days (the achievements' marks), then every hundred, that is still ahead. */
export function nextMark(current: number): number {
  return [7, 30, 100].find((m) => m > current) ?? (Math.floor(current / 100) + 1) * 100;
}

/** A small, steady number in -1..1 for a key, so a sheet lies the same way every time it is drawn. */
function lean(key: string, salt: number): number {
  let h = 2166136261 ^ salt;
  for (let i = 0; i < key.length; i++) h = Math.imul(h ^ key.charCodeAt(i), 16777619);
  h ^= h >>> 13;
  h = Math.imul(h, 0x5bd1e995);
  return ((h ^ (h >>> 15)) >>> 0) / 2147483648 - 1;
}

export interface LaidSheet {
  x1: number;
  y1: number;
  x2: number;
  y2: number;
}

/** Where the `i`th sheet (0 at the bottom) of a pile lies, edge on, in a box `width` across whose floor is at y = 0. */
export function laySheet(key: string, i: number, width: number, pitch: number): LaidSheet {
  const slip = lean(key, 1) * Math.min(5, width * 0.035);
  const tip = lean(key, 2) * Math.min(1.3, pitch * 0.32);
  const inset = Math.min(5, width * 0.035);
  const y = -(i + 0.5) * pitch;
  return { x1: inset + slip, y1: y + tip, x2: width - inset + slip, y2: y - tip };
}

export const isSunday = (day: string): boolean => new Date(`${day}T12:00:00Z`).getUTCDay() === 0;

/** The pile as two paths: the weekdays' edges, and the Sundays', which are printed in the signal colour. */
export function pilePaths(days: readonly StreakDay[], width: number, pitch: number, from = 0) {
  let week = '';
  let sunday = '';
  days.forEach(({ day }, i) => {
    const s = laySheet(day, i + from, width, pitch);
    const line = `M${s.x1.toFixed(1)} ${s.y1.toFixed(2)}L${s.x2.toFixed(1)} ${s.y2.toFixed(2)}`;
    if (isSunday(day)) sunday += line;
    else week += line;
  });
  return { week, sunday };
}

/** How thick a sheet is drawn, and how far apart: as much air as `room` allows for `count` sheets, never more than 6. */
export function pitchFor(count: number, room: number): number {
  return Math.min(6, room / Math.max(1, count));
}
export const strokeFor = (pitch: number) => Math.max(0.6, Math.min(2, pitch * 0.42));
