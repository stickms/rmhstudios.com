/**
 * Reads and writes the `CREDITS.md` record that sits beside a folder of pictures, in the repo's form:
 * `| File | Source | Author | Licence | Link | Taken | Changes |` (docs/design-sources.md, "Taking an asset").
 */

import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

export type CreditRow = {
  /** The first cell exactly as written: backticked names, e.g. "`plate-*.{avif,webp,jpg}`". */
  file: string;
  source: string;
  author: string;
  licence: string;
  link: string;
  taken: string;
  changes: string;
};

export const HEADER = '| File | Source | Author | Licence | Link | Taken | Changes |';
const RULE = '| ---- | ------ | ------ | ------- | ---- | ----- | ------- |';

const cell = (text: string) => text.replace(/\|/g, '\\|').replace(/\s*\n\s*/g, ' ').trim();

export const formatRow = (r: CreditRow): string =>
  `| ${[r.file, r.source, r.author, r.licence, r.link, r.taken, r.changes].map(cell).join(' | ')} |`;

/** A table line split on unescaped pipes. */
export function splitRow(line: string): string[] {
  return line
    .trim()
    .replace(/^\|/, '')
    .replace(/\|$/, '')
    .split(/(?<!\\)\|/)
    .map((c) => c.replace(/\\\|/g, '|').trim());
}

/** The name in a File cell without its backticks and any trailing note. */
export const fileKey = (fileCell: string): string => fileCell.replace(/`/g, '').replace(/\s*\(source, not committed\)\s*$/, '').trim();

export function readRows(dir: string): CreditRow[] {
  const path = join(dir, 'CREDITS.md');
  if (!existsSync(path)) return [];
  const rows: CreditRow[] = [];
  for (const line of readFileSync(path, 'utf8').split('\n')) {
    if (!line.trimStart().startsWith('|')) continue;
    const c = splitRow(line);
    if (c.length < 7 || /^-+$/.test(c[0] ?? '') || c[0] === 'File') continue;
    rows.push({ file: c[0] as string, source: c[1] as string, author: c[2] as string, licence: c[3] as string, link: c[4] as string, taken: c[5] as string, changes: c.slice(6).join(' | ') });
  }
  return rows;
}

/**
 * Write `row` into `dir/CREDITS.md`: replaces the row with the same File key, otherwise appends it. A new file gets a
 * short heading and the table header. `drop` removes rows (the placeholder `shelf:fetch` leaves for an uncommitted source).
 */
export function upsertRow(dir: string, row: CreditRow, drop: string[] = []): void {
  const path = join(dir, 'CREDITS.md');
  const key = fileKey(row.file);
  mkdirSync(dir, { recursive: true });
  const lines = existsSync(path)
    ? readFileSync(path, 'utf8').split('\n')
    : ['# Credits', '', 'Every picture here was found on the web, licence-checked and treated by `pnpm shelf:build`.', '', HEADER, RULE, ''];
  const keep: string[] = [];
  let at = -1;
  for (const line of lines) {
    if (line.trimStart().startsWith('|')) {
      const k = fileKey(splitRow(line)[0] ?? '');
      if (drop.includes(k) && k !== key) continue;
      if (k === key) {
        if (at === -1) {
          at = keep.length;
          keep.push(formatRow(row));
        }
        continue;
      }
    }
    keep.push(line);
  }
  if (at === -1) {
    let last = -1;
    keep.forEach((l, i) => {
      if (l.trimStart().startsWith('|')) last = i;
    });
    if (last === -1) keep.push(HEADER, RULE, formatRow(row));
    else keep.splice(last + 1, 0, formatRow(row));
  }
  let text = keep.join('\n');
  if (!text.endsWith('\n')) text += '\n';
  writeFileSync(path, text);
}
