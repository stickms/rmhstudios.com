/** Relative advance widths for the wordmark glyphs (a wide display face); a space is a gap. */
const ADVANCE: Record<string, number> = { R: 0.78, M: 1.05, H: 0.82, P: 0.74, C: 0.76, ' ': 0.4 };

export interface WordmarkGlyph {
  char: string;
  x: number;
  width: number;
  /** Index among drawn glyphs (spaces skipped), in reading order. */
  index: number;
}

/** Lays the characters edge to edge across `total` units; the first glyph starts at 0 and the last ends at `total`. */
export function wordmarkLayout(text: string, total: number): WordmarkGlyph[] {
  const chars = Array.from(text);
  const sum = chars.reduce((s, c) => s + (ADVANCE[c] ?? 0.8), 0);
  let x = 0;
  let index = 0;
  const out: WordmarkGlyph[] = [];
  for (const char of chars) {
    const width = ((ADVANCE[char] ?? 0.8) / sum) * total;
    if (char !== ' ') out.push({ char, x, width, index: index++ });
    x += width;
  }
  return out;
}

/** Timeline start offset for a glyph so they arrive in reading order (mirrored in RTL). */
export function glyphOffset(index: number, count: number, rtl: boolean, step = 0.12): number {
  return (rtl ? count - 1 - index : index) * step;
}
