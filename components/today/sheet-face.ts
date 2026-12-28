/**
 * One sheet of the check-in pad, as numbers: where the month, the numeral and the weekday sit. The page draws it as SVG
 * (Sheet.tsx) and the tear draws it on a canvas (tear.ts) from the same table, so the sheet a reader sees and the sheet
 * that bends are the same drawing.
 */
import { NUMERALS } from './numerals.gen';

export const SHEET = { w: 320, h: 340, inset: 22, month: 48, base: 238, weekday: 312, size: 218, label: 23 } as const;

/** Em thousandths taken out between two numerals. */
const TIGHT = 34;

/** A sheet's outline: square but for the top, where it comes off the pad along a row of small teeth. */
export const SHEET_OUTLINE = (() => {
  const step = 8;
  let d = 'M0 5';
  for (let x = 0; x < SHEET.w; x += step) d += `L${x + step / 2} 1L${x + step} 5`;
  return `${d}V${SHEET.h}H0Z`;
})();

export interface PlacedNumeral {
  d: string;
  /** Left edge in sheet units. */
  x: number;
}

/**
 * The day's numerals placed on the sheet, from its start edge, or null when the language writes other digits (Arabic),
 * which are then set as text in the site's face.
 */
export function placeNumerals(text: string, rtl: boolean): PlacedNumeral[] | null {
  if (!/^\d+$/.test(text)) return null;
  const unit = SHEET.size / 1000;
  const glyphs = [...text].map((c) => NUMERALS[Number(c)]!);
  const width = glyphs.reduce((sum, g) => sum + g.w, 0) - TIGHT * (glyphs.length - 1);
  // The outlines carry a side bearing; 5 units of it are taken back so the numeral lines up with the words.
  let x = rtl ? SHEET.w - SHEET.inset - width * unit + 5 : SHEET.inset - 5;
  return glyphs.map((g) => {
    const at = x;
    x += (g.w - TIGHT) * unit;
    return { d: g.d, x: at };
  });
}

/** What one sheet prints. */
export interface SheetFace {
  day: string;
  month: string;
  weekday: string;
  /** Sundays are printed in the signal colour, as on a wall calendar. */
  sunday: boolean;
}

/** `date` is any instant in the UTC day the sheet stands for. */
export function sheetFace(
  date: Date,
  format: (v: Date, opts: Intl.DateTimeFormatOptions) => string,
  number: (n: number) => string,
): SheetFace {
  return {
    day: number(date.getUTCDate()),
    month: format(date, { month: 'long', timeZone: 'UTC' }),
    weekday: format(date, { weekday: 'long', timeZone: 'UTC' }),
    sunday: date.getUTCDay() === 0,
  };
}

/** Noon UTC of a "YYYY-MM-DD" key, `add` days later. */
export function dayDate(key: string, add = 0): Date {
  return new Date(Date.parse(`${key}T12:00:00Z`) + add * 86_400_000);
}
