/**
 * The bands of the people and discovery surfaces (Sprint 16, 21). Pure: planes, a clock and a zone in, `Band[]` out.
 *
 * - `discovery` (Explore, a tag, a community and its read view): 06's time bands for lists of posts. Where the page
 *   already stands its own stations (Explore's result groups, a series of parts), the stations are the bands and nothing
 *   is derived, so the two never overlap.
 * - `profile` (a profile and `/follows`): the profile's stations (its periods) are the bands and are drawn by the engine
 *   itself, so there is nothing to derive; the follow manager, sorted by name, marks each row with its letter
 *   (`data-fly-letter`) and one band is a run of rows under the same letter.
 */
import type { Band, Plane } from '../types';
import { timeBands } from './time-bands';

const LETTER_LABEL = 'people-band-letter';
let letterTemplate = '{{letter}}';

/** The translated letter band template (`people-band-letter` from `labels-people.ts`); a missing key keeps `{{letter}}`. */
export function setPeopleBandLabels(source: Readonly<Record<string, string>>): void {
  const value = source[LETTER_LABEL];
  letterTemplate = typeof value === 'string' && value.includes('{{letter}}') ? value : '{{letter}}';
}

const letterLabel = (letter: string): string => letterTemplate.replace('{{letter}}', letter);

/** The letter a row was marked with, or null. */
function letterOf(plane: Plane): string | null {
  const value = plane.el.getAttribute?.('data-fly-letter');
  return typeof value === 'string' && value !== '' ? value : null;
}

export function discoveryBands(planes: readonly Plane[], now: number, zone: string): Band[] {
  return planes.some((p) => p.kind === 'station') ? [] : timeBands(planes, now, zone);
}

export function profileBands(planes: readonly Plane[]): Band[] {
  const lettered = planes.filter((p) => letterOf(p) !== null).sort((a, b) => a.rect.y - b.rect.y);
  const runs: Array<{ letter: string; start: number; bottom: number }> = [];
  for (const p of lettered) {
    const letter = letterOf(p) as string;
    const bottom = p.rect.y + p.rect.h;
    const last = runs[runs.length - 1];
    if (last && last.letter === letter) last.bottom = Math.max(last.bottom, bottom);
    else runs.push({ letter, start: p.rect.y, bottom });
  }
  return runs.map((run, i) => {
    const next = runs[i + 1];
    return {
      id: `letter-${run.letter}`,
      start: run.start,
      end: next ? next.start : run.bottom,
      label: letterLabel(run.letter),
      tone: (i % 2) as 0 | 1,
    };
  });
}
