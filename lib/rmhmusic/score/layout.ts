/**
 * Score layout — pure, no DOM, client-safe. Breaks a score's measures into systems for a given width and
 * places every event in a box, so the renderer, the cursor and a tap on the score all agree on where
 * things are. `ScoreRenderer` (components/rmhmusic/score) draws what this decides.
 *
 * - **Line breaking** is greedy on each measure's natural width (a measure grows with its events), then a
 *   system is stretched to the full width. The last system keeps its natural width unless it is nearly full.
 * - **Height** depends on `meta.display`: the staff, the tab (one line per string) or both, one over the other.
 * - **Event boxes** share a measure's content width in proportion to each event's weight (more room for
 *   longer notes), so the cursor moves evenly through time.
 * - `deriveTab` gives a head with no stored fret the lowest playable one, so a staff-only score still
 *   shows tab if the member switches to it.
 */
import { eventBeats, headMidi } from './melody';
import type { NoteHead, ScoreDoc } from './schema';

export const STAFF_LINE_GAP = 10;
/** Room above the staff for high notes, chord symbols and ledger lines. */
export const STAFF_PAD_TOP = 44;
/** Room below the staff for low notes. */
export const STAFF_PAD_BOTTOM = 26;
export const STAFF_BLOCK_H = STAFF_PAD_TOP + 4 * STAFF_LINE_GAP + STAFF_PAD_BOTTOM;
export const TAB_PAD_TOP = 14;
export const TAB_PAD_BOTTOM = 14;
export const BLOCK_GAP = 8;
export const SYSTEM_GAP = 18;
export const SIDE_PAD = 8;

const MIN_WIDTH = 240;
const MIN_MEASURE_W = 70;
const CLEF_W = 44;
const TIME_W = 30;
const KEY_W_PER_ACCIDENTAL = 11;
const EVENT_BASE_W = 28;
const EVENT_W_PER_BEAT = 10;
const CONTENT_PAD = 12;
/** A last system fuller than this is stretched to the full width like the others. */
const STRETCH_LAST_FROM = 0.7;

export interface EventBox {
  measure: number;
  event: number;
  x: number;
  y: number;
  w: number;
  h: number;
  system: number;
}

export interface MeasureLayout {
  index: number;
  x: number;
  width: number;
  /** Width taken by the clef, key and time signature at the start (first measure of a system). */
  prefix: number;
}

export interface SystemLayout {
  index: number;
  y: number;
  height: number;
  /** Top of the staff's five lines, or null when only tab shows. */
  staffTop: number | null;
  /** Top line of the tab, or null when only the staff shows. */
  tabTop: number | null;
  measures: MeasureLayout[];
}

export interface ScoreLayout {
  width: number;
  height: number;
  systems: SystemLayout[];
  eventBoxes: EventBox[];
}

/** Weight of an event's share of a measure: longer events take more room, never less than a base. */
export function eventWeight(e: Parameters<typeof eventBeats>[0]): number {
  return EVENT_BASE_W + EVENT_W_PER_BEAT * Math.min(eventBeats(e), 4);
}

function prefixWidth(doc: ScoreDoc, measureIndex: number, first: boolean): number {
  if (!first) return 0;
  const keys = Math.abs(doc.meta.fifths) * KEY_W_PER_ACCIDENTAL;
  return CLEF_W + keys + (measureIndex === 0 ? TIME_W : 0);
}

function naturalWidth(doc: ScoreDoc, measureIndex: number): number {
  const events = doc.measures[measureIndex]?.events ?? [];
  return Math.max(MIN_MEASURE_W, CONTENT_PAD * 2 + events.reduce((sum, e) => sum + eventWeight(e), 0));
}

function blockHeights(doc: ScoreDoc): { staff: number; tab: number; total: number } {
  const staff = doc.meta.display === 'tab' ? 0 : STAFF_BLOCK_H;
  const tab =
    doc.meta.display === 'staff' ? 0 : TAB_PAD_TOP + (doc.meta.tuning.length - 1) * STAFF_LINE_GAP + TAB_PAD_BOTTOM;
  return { staff, tab, total: staff + tab + (staff && tab ? BLOCK_GAP : 0) };
}

export function layoutScore(doc: ScoreDoc, width: number): ScoreLayout {
  const total = Math.max(MIN_WIDTH, Math.floor(width));
  const usable = total - SIDE_PAD * 2;
  const { staff, tab, total: systemHeight } = blockHeights(doc);

  // Greedy line breaking.
  const lines: number[][] = [];
  let line: number[] = [];
  let used = 0;
  for (let m = 0; m < doc.measures.length; m++) {
    const w = naturalWidth(doc, m) + prefixWidth(doc, m, line.length === 0);
    if (line.length > 0 && used + w > usable) {
      lines.push(line);
      line = [];
      used = 0;
    }
    // A measure that starts a line carries the prefix, so its width changes when it moves there.
    used += naturalWidth(doc, m) + prefixWidth(doc, m, line.length === 0);
    line.push(m);
  }
  if (line.length > 0) lines.push(line);

  const systems: SystemLayout[] = [];
  const boxes: EventBox[] = [];
  let y = 0;
  lines.forEach((ms, s) => {
    const naturals = ms.map((m, i) => naturalWidth(doc, m) + prefixWidth(doc, m, i === 0));
    const natural = naturals.reduce((a, b) => a + b, 0);
    const last = s === lines.length - 1;
    const stretch = last && natural < usable * STRETCH_LAST_FROM ? 1 : usable / natural;
    let x = SIDE_PAD;
    const measures: MeasureLayout[] = ms.map((m, i) => {
      const prefix = prefixWidth(doc, m, i === 0);
      const w = Math.floor(naturals[i]! * stretch);
      const laid = { index: m, x, width: w, prefix };
      x += w;
      return laid;
    });
    systems.push({
      index: s,
      y,
      height: systemHeight,
      staffTop: staff ? y + STAFF_PAD_TOP : null,
      tabTop: tab ? y + (staff ? staff + BLOCK_GAP : 0) + TAB_PAD_TOP : null,
      measures,
    });
    for (const ml of measures) {
      const events = doc.measures[ml.index]?.events ?? [];
      const weights = events.map(eventWeight);
      const sum = weights.reduce((a, b) => a + b, 0) || 1;
      const start = ml.x + ml.prefix + CONTENT_PAD;
      const room = ml.width - ml.prefix - CONTENT_PAD * 2;
      let cx = start;
      events.forEach((_, e) => {
        const w = (weights[e]! / sum) * room;
        boxes.push({ measure: ml.index, event: e, x: cx, y, w, h: systemHeight, system: s });
        cx += w;
      });
    }
    y += systemHeight + SYSTEM_GAP;
  });

  return { width: total, height: Math.max(0, y - SYSTEM_GAP), systems, eventBoxes: boxes };
}

/** Semitones from a head's written pitch to the pitch that sounds: a `treble8` clef (guitar) sounds an octave lower. */
export function soundingShift(clef: ScoreDoc['meta']['clef']): number {
  return clef === 'treble8' ? -12 : 0;
}

/**
 * The lowest fret on any string that sounds the head's pitch, or null when the tuning cannot reach it. `shift` is
 * `soundingShift(clef)`: the head holds the written pitch, the strings are tuned to the sounding one.
 */
export function deriveTab(
  head: NoteHead,
  tuning: readonly number[],
  capo: number,
  shift = 0,
): { string: number; fret: number } | null {
  if (head.tab) return head.tab;
  const midi = headMidi(head) + shift;
  let best: { string: number; fret: number } | null = null;
  tuning.forEach((open, i) => {
    const fret = midi - (open + capo);
    if (fret < 0 || fret > 24) return;
    // String 1 is the highest-sounding string, the last of the (lowest-first) tuning.
    if (!best || fret < best.fret) best = { string: tuning.length - i, fret };
  });
  return best;
}

/** The event whose box holds the point (x, y) in the score's own coordinates, or null. */
export function eventAt(layout: ScoreLayout, x: number, y: number): EventBox | null {
  return layout.eventBoxes.find((b) => x >= b.x && x < b.x + b.w && y >= b.y && y < b.y + b.h) ?? null;
}

export interface CursorRect {
  x: number;
  y: number;
  w: number;
  h: number;
  /** True for the insertion point at a measure's end (a thin caret), false for a selected event. */
  caret: boolean;
}

/**
 * Where to draw the editing cursor: over the selected event's box, or a thin caret at the measure's end
 * (after its last event, or at its start when empty). Null when the measure is not in the layout.
 */
export function cursorRect(
  layout: ScoreLayout,
  doc: ScoreDoc,
  at: { measure: number; event: number },
): CursorRect | null {
  const events = doc.measures[at.measure]?.events.length ?? 0;
  const box = layout.eventBoxes.find((b) => b.measure === at.measure && b.event === at.event);
  if (box && at.event < events) return { x: box.x, y: box.y, w: box.w, h: box.h, caret: false };
  for (const s of layout.systems) {
    const ml = s.measures.find((m) => m.index === at.measure);
    if (!ml) continue;
    const last = layout.eventBoxes.find((b) => b.measure === at.measure && b.event === events - 1);
    const x = last ? last.x + last.w : ml.x + ml.prefix + CONTENT_PAD;
    return { x, y: s.y, w: 2, h: s.height, caret: true };
  }
  return null;
}
