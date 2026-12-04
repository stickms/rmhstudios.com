/**
 * The reading surfaces' section bands (Sprint 16, 26): an article's chapters, the news front's sections, the library's
 * shelves. Pure: planes in, `Band[]` out, no DOM and no state beyond the label table.
 *
 * A page that already has stations (an article's `h2` is a `spine-station`; so is a month on the site's history) gets
 * its bands from the engine's own station rule, so this source adds only the opening: the prose above the first station
 * is its own band ("Introduction"), which ends where the first station's band begins, so no span is counted twice. A page
 * without stations (the news front, the library, "my reading") is divided at its `h2` headings: a band runs from one
 * `h2` to the next and the last to the foot of the last plane. Content above the first `h2` is not in a band.
 *
 * Only an `h2` makes a section; an `h3` is a heading inside one. The page's `h1` is the `title` plane, never a section. An `h2` with no text is skipped.
 */
import type { Band, Plane } from '../types';

/** The fewest section headings a page needs before its sections are bands: one heading is a title, not a division. */
export const MIN_SECTIONS = 2;

const DEFAULT_INTRO = 'Introduction';
let intro = DEFAULT_INTRO;

/** The translated name of the opening band (`reading-band-intro`, from `labels-reading.ts`); a missing key keeps English. */
export function setSectionBandLabels(source: Readonly<Record<string, string>>): void {
  const value = source['reading-band-intro'];
  intro = typeof value === 'string' && value !== '' ? value : DEFAULT_INTRO;
}

/** A heading's own words, one line (the plane's `meta.label` looks only inside the element, so a bare `h2` has none). */
function textOf(p: Plane): string {
  return (p.el.textContent ?? p.meta.label ?? '').trim().replace(/\s+/g, ' ').slice(0, 80);
}

function isSection(p: Plane): boolean {
  return p.kind === 'heading' && p.el.tagName === 'H2' && textOf(p) !== '';
}

/**
 * The opening of a page whose sections are stations: the running prose above the first one, when there is any. Only
 * prose inside the surface that holds the first station counts: the page header's own blocks (an article's contents
 * list is a `details`, so a `prose` plane) are above every station but are not the article's opening.
 */
function openingBand(planes: readonly Plane[]): Band[] {
  const stations = planes.filter((p) => p.kind === 'station').sort((a, b) => a.rect.y - b.rect.y);
  const first = stations[0];
  if (!first) return [];
  const root = typeof first.el.closest === 'function' ? first.el.closest('[data-flyover-surface]') : null;
  const prose = planes.filter(
    (p) => p.kind === 'prose' && p.rect.y + p.rect.h <= first.rect.y && (root === null || root.contains(p.el)),
  );
  const lead = prose[0];
  if (!lead) return [];
  return [{ id: 'section-intro', start: lead.rect.y, end: first.rect.y, label: intro, tone: 1 }];
}

export function sectionBands(planes: readonly Plane[]): Band[] {
  if (planes.some((p) => p.kind === 'station')) return openingBand(planes);
  const heads = planes.filter(isSection).sort((a, b) => a.rect.y - b.rect.y);
  if (heads.length < MIN_SECTIONS) return [];
  let foot = 0;
  for (const p of planes) foot = Math.max(foot, p.rect.y + p.rect.h);
  return heads.map((head, i) => {
    const next = heads[i + 1];
    return {
      id: `section-${i}`,
      start: head.rect.y,
      end: next ? next.rect.y : foot,
      label: textOf(head),
      tone: (i % 2) as 0 | 1,
    };
  });
}
