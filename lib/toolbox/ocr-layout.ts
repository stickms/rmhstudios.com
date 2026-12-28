/** Puts the lines read from a picture in reading order: rows, columns, paragraphs. */
import type { TextBox } from './ocr-boxes';

export interface ReadLine {
  box: TextBox;
  text: string;
}

/** Hebrew and Arabic letters, their extensions and presentation forms. */
const RIGHT_TO_LEFT = /[\u0590-\u08ff\ufb1d-\ufdff\ufe70-\ufeff]/g;
const isRightToLeft = (text: string) => (text.match(RIGHT_TO_LEFT)?.length ?? 0) * 2 > text.replace(/[^\p{L}]/gu, '').length;

const middle = (values: readonly number[]): number => [...values].sort((a, b) => a - b)[(values.length - 1) >> 1] ?? 0;

/** A line with the page turned level. */
interface Placed {
  text: string;
  left: number;
  right: number;
  y: number;
  height: number;
}
type Row = Placed[];

/** Lines side by side, each row ordered from the left. */
function rowsOf(lines: readonly Placed[]): Row[] {
  const rows: Row[] = [];
  for (const line of [...lines].sort((a, b) => a.y - b.y)) {
    const row = rows.findLast((r) => {
      const near = r.reduce((best, l) => (Math.abs(l.left - line.left) < Math.abs(best.left - line.left) ? l : best));
      return Math.abs(near.y - line.y) < 0.5 * Math.min(near.height, line.height) && r.every((l) => line.left >= l.right - l.height || line.right <= l.left + l.height);
    });
    if (row) row.push(line);
    else rows.push([line]);
  }
  for (const row of rows) row.sort((a, b) => a.left - b.left);
  return rows;
}

/** A column of prose has this many lines, most of them this many times as long as they are high. */
const COLUMN_LINES = 4;
const COLUMN_WIDTH = 8;

/** Where a run of rows starting at `from` splits into two columns of prose. A table or a receipt does not. */
function columnsFrom(rows: readonly Row[], from: number): { to: number; at: number } | null {
  let found: { to: number; at: number } | null = null;
  const boxes: Placed[] = [];
  for (let to = from; to < rows.length; to++) {
    boxes.push(...rows[to]!);
    const height = middle(boxes.map((b) => b.height));
    let reach = -Infinity;
    let gap: { at: number; size: number } | null = null;
    for (const b of [...boxes].sort((a, z) => a.left - z.left)) {
      const size = b.left - reach;
      if (Number.isFinite(size) && size > height * 0.5 && size > (gap?.size ?? 0)) gap = { at: b.left - size / 2, size };
      reach = Math.max(reach, b.right);
    }
    if (!gap) {
      // One column's first line may come before the other's.
      if (to > from) break;
      continue;
    }
    const { at } = gap;
    const isColumn = (side: Placed[]) => side.length >= COLUMN_LINES && middle(side.map((b) => (b.right - b.left) / b.height)) >= COLUMN_WIDTH;
    if (isColumn(boxes.filter((b) => b.left < at)) && isColumn(boxes.filter((b) => b.left > at))) found = { to: to + 1, at };
  }
  return found;
}

/** The text of `rows`, with an empty line where the space between two says a new paragraph starts. */
function paragraphs(rows: readonly Row[]): string {
  const y = rows.map((r) => r.reduce((sum, l) => sum + l.y, 0) / r.length);
  const height = rows.map((r) => Math.max(...r.map((l) => l.height)));
  const steps = rows.slice(1).map((_, i) => y[i + 1]! - y[i]!);
  const usual = middle(steps);
  return rows
    .map((row, i) => {
      const cells = row.map((l) => l.text);
      const text = (isRightToLeft(cells.join(' ')) ? cells.reverse() : cells).join(' ');
      if (i === 0) return text;
      const step = steps[i - 1]!;
      const apart = step > usual * 1.35 || step > 2.2 * Math.max(height[i - 1]!, height[i]!);
      return (apart ? '\n\n' : '\n') + text;
    })
    .join('');
}

function read(lines: readonly Placed[]): string[] {
  const rows = rowsOf(lines);
  const blocks: string[] = [];
  let start = 0;
  for (let i = 0; i < rows.length; i++) {
    const columns = columnsFrom(rows, i);
    if (!columns) continue;
    if (i > start) blocks.push(paragraphs(rows.slice(start, i)));
    const both = rows.slice(i, columns.to).flat();
    const sides = [both.filter((l) => l.left < columns.at), both.filter((l) => l.left > columns.at)];
    if (isRightToLeft(both.map((l) => l.text).join(' '))) sides.reverse();
    for (const side of sides) blocks.push(...read(side));
    start = columns.to;
    i = start - 1;
  }
  if (start < rows.length) blocks.push(paragraphs(rows.slice(start)));
  return blocks;
}

export function layOut(lines: readonly ReadLine[]): string {
  // The page's tilt is that of its longer lines: a short word's is chance.
  const tilt = middle(lines.flatMap(({ box }) => Array<number>(Math.min(20, Math.max(1, Math.round(box.width / box.height)))).fill(box.angle)));
  const cos = Math.cos(tilt);
  const sin = Math.sin(tilt);
  return read(
    lines.map(({ box, text }) => {
      const x = box.x * cos + box.y * sin;
      return { text, left: x - box.width / 2, right: x + box.width / 2, y: box.y * cos - box.x * sin, height: box.height };
    }),
  ).join('\n\n');
}
