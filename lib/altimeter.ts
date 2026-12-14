/**
 * The altimeter's arithmetic (components/shell/Altimeter.tsx): where each section of a page sits along its scroll,
 * which section a scroll position is in, and the scroll offset a point on the ruler names. Pure, so it is tested
 * without a browser.
 */

export interface AltimeterMark {
  /** Where the section starts, 0 (top of the page) to 1 (fully scrolled). */
  at: number;
  /** The section's heading, trimmed to fit beside the ruler. */
  label: string;
}

/** The longest label drawn beside the ruler; longer headings end in an ellipsis. */
export const LABEL_MAX = 32;
/** Two marks closer than this (a fraction of the ruler) would draw on each other: the later one is dropped. */
export const MARK_GAP = 0.05;
/** A page this many windows tall or more gets an altimeter. */
export const MIN_SCREENS = 2.2;

export function trimLabel(text: string): string {
  const flat = text.replace(/\s+/g, ' ').trim();
  return flat.length > LABEL_MAX ? `${flat.slice(0, LABEL_MAX - 1).trimEnd()}…` : flat;
}

/**
 * The marks for a page: one per heading, at the scroll offset that brings it to `lead` px below the window's top,
 * as a fraction of the page's scroll range. Headings past the end of the range sit at 1; marks that would crowd the
 * previous one are dropped.
 */
export function marksFor(
  headings: readonly { top: number; text: string }[],
  scrollRange: number,
  lead = 96,
): AltimeterMark[] {
  if (scrollRange <= 0) return [];
  const marks: AltimeterMark[] = [];
  for (const h of headings) {
    const label = trimLabel(h.text);
    if (!label) continue;
    const at = Math.min(1, Math.max(0, (h.top - lead) / scrollRange));
    const prev = marks[marks.length - 1];
    if (prev && at - prev.at < MARK_GAP) continue;
    marks.push({ at, label });
  }
  return marks;
}

/** The index of the section `p` (0 to 1) is in: the last mark at or before it, or -1 above the first. */
export function sectionAt(marks: readonly AltimeterMark[], p: number): number {
  let found = -1;
  for (let i = 0; i < marks.length; i++) {
    if (marks[i]!.at <= p + 0.0005) found = i;
    else break;
  }
  return found;
}

/** The fraction a pointer at `y` names on a ruler from `top` that is `height` tall, clamped to the ruler. */
export function fractionAt(y: number, top: number, height: number): number {
  if (height <= 0) return 0;
  return Math.min(1, Math.max(0, (y - top) / height));
}
