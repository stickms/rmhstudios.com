/**
 * The band source of the inbox and collection surfaces (Sprint 16, 24). Notifications, conversations, saves, history,
 * drafts and a list's posts use 06's time bands. The question-of-the-day archive marks its rows' container with
 * `data-fly-bands="month"` and is grouped by calendar month instead; where any plane sits in such a container, only those
 * planes are banded.
 */
import type { Band, Plane } from '../types';
import { monthBands } from './month-bands';
import { timeBands } from './time-bands';

function inMonthGroup(p: Plane): boolean {
  try {
    return typeof p.el.closest === 'function' && p.el.closest('[data-fly-bands="month"]') !== null;
  } catch {
    return false;
  }
}

export function collectionBands(planes: readonly Plane[], now: number, zone: string): Band[] {
  const grouped = planes.filter(inMonthGroup);
  return grouped.length > 0 ? monthBands(grouped) : timeBands(planes, now, zone);
}
