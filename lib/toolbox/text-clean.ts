/** Line-by-line text cleanup: the small chores people open a text editor for. */

export type SortMode = 'none' | 'az' | 'za' | 'natural' | 'length' | 'reverse';

export interface CleanOptions {
  trimLines: boolean;
  collapseSpaces: boolean;
  removeBlank: boolean;
  /** Squeeze runs of blank lines into one (ignored when blank lines are removed). */
  collapseBlank: boolean;
  dedupe: boolean;
  dedupeIgnoreCase: boolean;
  sort: SortMode;
  find: string;
  replace: string;
  findIsRegex: boolean;
  findIgnoreCase: boolean;
  prefix: string;
  suffix: string;
  numberLines: boolean;
}

export const DEFAULT_CLEAN: CleanOptions = {
  trimLines: true,
  collapseSpaces: false,
  removeBlank: false,
  collapseBlank: false,
  dedupe: false,
  dedupeIgnoreCase: false,
  sort: 'none',
  find: '',
  replace: '',
  findIsRegex: false,
  findIgnoreCase: false,
  prefix: '',
  suffix: '',
  numberLines: false,
};

export type CleanResult = { ok: true; text: string; lines: number; removed: number } | { ok: false; reason: 'regex' };

const collator = new Intl.Collator(undefined, { numeric: true, sensitivity: 'base' });

export function cleanText(input: string, o: CleanOptions): CleanResult {
  let lines = input.replace(/\r\n?/g, '\n').split('\n');
  const startCount = lines.length;

  if (o.find !== '') {
    let re: RegExp;
    try {
      re = o.findIsRegex ? new RegExp(o.find, `g${o.findIgnoreCase ? 'i' : ''}`) : new RegExp(o.find.replace(/[.*+?^${}()|[\]\\]/g, '\\$&'), `g${o.findIgnoreCase ? 'i' : ''}`);
    } catch {
      return { ok: false, reason: 'regex' };
    }
    // Replace per line so `^` and `$` mean the line, as they do in an editor.
    const replacement = o.replace;
    lines = o.findIsRegex ? lines.map((line) => line.replace(re, replacement)) : lines.map((line) => line.replace(re, () => replacement));
  }
  if (o.trimLines) lines = lines.map((l) => l.trim());
  if (o.collapseSpaces) lines = lines.map((l) => l.replace(/[ \t]{2,}/g, ' '));
  if (o.removeBlank) lines = lines.filter((l) => l.trim() !== '');
  else if (o.collapseBlank) lines = lines.filter((l, i) => !(l.trim() === '' && i > 0 && (lines[i - 1] as string).trim() === ''));
  if (o.dedupe) {
    const seen = new Set<string>();
    lines = lines.filter((l) => {
      const key = o.dedupeIgnoreCase ? l.toLowerCase() : l;
      if (seen.has(key)) return false;
      seen.add(key);
      return true;
    });
  }
  switch (o.sort) {
    case 'az':
      lines = [...lines].sort((a, b) => collator.compare(a, b));
      break;
    case 'za':
      lines = [...lines].sort((a, b) => collator.compare(b, a));
      break;
    case 'natural':
      lines = [...lines].sort((a, b) => (Number.parseFloat(a) || 0) - (Number.parseFloat(b) || 0) || collator.compare(a, b));
      break;
    case 'length':
      lines = [...lines].sort((a, b) => a.length - b.length || collator.compare(a, b));
      break;
    case 'reverse':
      lines = [...lines].reverse();
      break;
    case 'none':
      break;
  }
  const width = String(lines.length).length;
  lines = lines.map((l, i) => `${o.numberLines ? `${String(i + 1).padStart(width, ' ')}. ` : ''}${o.prefix}${l}${o.suffix}`);
  return { ok: true, text: lines.join('\n'), lines: lines.length, removed: Math.max(0, startCount - lines.length) };
}
