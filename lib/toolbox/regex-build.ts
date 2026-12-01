/**
 * The pieces behind the regex builder: building blocks to insert, ready-made recipes, a pattern
 * suggested from examples, and a pattern exported for other languages. All pure.
 */

import { REGEX_FLAGS } from '@/lib/toolbox/regex';

/** A building block: the text it inserts and how far back from its end the cursor lands. */
export interface RegexBlock {
  id:
    | 'digit'
    | 'letter'
    | 'word'
    | 'space'
    | 'any'
    | 'start'
    | 'end'
    | 'word-boundary'
    | 'set'
    | 'group'
    | 'named-group'
    | 'or'
    | 'optional'
    | 'one-or-more'
    | 'zero-or-more';
  snippet: string;
  cursorBack: number;
}

export const BLOCKS: readonly RegexBlock[] = [
  { id: 'digit', snippet: '\\d', cursorBack: 0 },
  { id: 'letter', snippet: '[A-Za-z]', cursorBack: 0 },
  { id: 'word', snippet: '\\w', cursorBack: 0 },
  { id: 'space', snippet: '\\s', cursorBack: 0 },
  { id: 'any', snippet: '.', cursorBack: 0 },
  { id: 'start', snippet: '^', cursorBack: 0 },
  { id: 'end', snippet: '$', cursorBack: 0 },
  { id: 'word-boundary', snippet: '\\b', cursorBack: 0 },
  { id: 'set', snippet: '[]', cursorBack: 1 },
  { id: 'group', snippet: '()', cursorBack: 1 },
  { id: 'named-group', snippet: '(?<name>)', cursorBack: 1 },
  { id: 'or', snippet: '|', cursorBack: 0 },
  { id: 'optional', snippet: '?', cursorBack: 0 },
  { id: 'one-or-more', snippet: '+', cursorBack: 0 },
  { id: 'zero-or-more', snippet: '*', cursorBack: 0 },
];

/** Insert `snippet` into `text` replacing the selection; returns the new text and cursor position. */
export function insertAt(
  text: string,
  selectionStart: number,
  selectionEnd: number,
  snippet: string,
  cursorBack = 0,
): { text: string; cursor: number } {
  const start = Math.max(0, Math.min(selectionStart, text.length));
  const end = Math.max(start, Math.min(selectionEnd, text.length));
  return {
    text: text.slice(0, start) + snippet + text.slice(end),
    cursor: start + snippet.length - cursorBack,
  };
}

export interface RegexRecipe {
  id:
    | 'email'
    | 'url'
    | 'ipv4'
    | 'date'
    | 'time'
    | 'hex-color'
    | 'phone'
    | 'uuid'
    | 'hashtag'
    | 'number'
    | 'duplicate-words'
    | 'trim';
  pattern: string;
  flags: string;
  sample: string;
}

export const RECIPES: readonly RegexRecipe[] = [
  {
    id: 'email',
    pattern: '[\\w.+-]+@[\\w-]+(?:\\.[\\w-]+)+',
    flags: 'gi',
    sample: 'Write to ada@example.com or grace.hopper@navy.mil for details.',
  },
  {
    id: 'url',
    pattern: 'https?:\\/\\/[^\\s/$.?#].[^\\s]*',
    flags: 'gi',
    sample: 'Docs at https://example.com/guide?x=1 and http://localhost:7005/tools.',
  },
  {
    id: 'ipv4',
    pattern: '\\b(?:(?:25[0-5]|2[0-4]\\d|1?\\d?\\d)\\.){3}(?:25[0-5]|2[0-4]\\d|1?\\d?\\d)\\b',
    flags: 'g',
    sample: 'Servers: 192.168.0.1, 10.0.0.255 and 999.1.1.1 (not valid).',
  },
  {
    id: 'date',
    pattern: '(?<year>\\d{4})-(?<month>0[1-9]|1[0-2])-(?<day>0[1-9]|[12]\\d|3[01])',
    flags: 'g',
    sample: 'Released 2026-11-20, patched 2026-12-01, not 2026-13-45.',
  },
  {
    id: 'time',
    pattern: '\\b(?:[01]\\d|2[0-3]):[0-5]\\d(?::[0-5]\\d)?\\b',
    flags: 'g',
    sample: 'Doors 18:30, show 20:00:15, never 25:61.',
  },
  {
    id: 'hex-color',
    pattern: '#(?:[0-9a-f]{3}){1,2}\\b',
    flags: 'gi',
    sample: 'Use #fff, #0B0D10 and #2563eb, not #12345.',
  },
  {
    id: 'phone',
    pattern: '\\+?\\d[\\d\\s().-]{7,}\\d',
    flags: 'g',
    sample: 'Call +1 (555) 010-9999 or 020 7946 0958 today.',
  },
  {
    id: 'uuid',
    pattern: '\\b[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}\\b',
    flags: 'gi',
    sample: 'id=123e4567-e89b-12d3-a456-426614174000 and 550e8400-e29b-41d4-a716-446655440000',
  },
  {
    id: 'hashtag',
    pattern: '(?<![\\w&])#([A-Za-z]\\w*)',
    flags: 'g',
    sample: 'Loving #steel and #design, but not a#b or #1.',
  },
  {
    id: 'number',
    pattern: '-?\\d+(?:\\.\\d+)?',
    flags: 'g',
    sample: 'Temps were -3.5, 0 and 12 degrees; the total was 1204.',
  },
  {
    id: 'duplicate-words',
    pattern: '\\b(\\w+)\\s+\\1\\b',
    flags: 'gi',
    sample: 'This sentence has has a repeated word, and the the other one.',
  },
  {
    id: 'trim',
    pattern: '^\\s+|\\s+$',
    flags: 'gm',
    sample: '   padded line   \nclean line\n\ttabbed',
  },
];

/* -------------------------------------------------------------------------- */
/* A pattern from examples                                                     */
/* -------------------------------------------------------------------------- */

type RunKind = 'digit' | 'letter' | 'space' | 'char';
interface Run {
  kind: RunKind;
  /** The literal character, for `char` runs. */
  char: string;
  text: string;
}

// `-` is left alone: it needs no escape outside a set, and `\-` is a syntax error under the `u` flag.
const SPECIAL = /[.*+?^${}()|[\]\\/]/g;
const escapeChar = (c: string) => c.replace(SPECIAL, '\\$&');

function runsOf(sample: string): Run[] {
  const runs: Run[] = [];
  for (const ch of sample) {
    const kind: RunKind = /\d/.test(ch) ? 'digit' : /\p{L}/u.test(ch) ? 'letter' : /\s/.test(ch) ? 'space' : 'char';
    const last = runs[runs.length - 1];
    if (last && last.kind === kind && (kind !== 'char' || last.char === ch)) last.text += ch;
    else runs.push({ kind, char: ch, text: ch });
  }
  return runs;
}

function quantify(unit: string, min: number, max: number): string {
  if (min === max) return min === 1 ? unit : `${unit}{${min}}`;
  return `${unit}{${min},${max}}`;
}

/**
 * Generalise examples into one anchored pattern: runs of digits, letters and spaces become a class
 * with a count (or a range of counts); any other character stays literal. Returns null when the
 * examples do not share one shape, which is the cue to describe the text to the AI instead.
 */
export function suggestFromExamples(input: string): string | null {
  const samples = input
    .split(/\r?\n/)
    .map((line) => line.trim())
    .filter(Boolean)
    .slice(0, 100);
  if (samples.length === 0) return null;
  const all = samples.map(runsOf);
  const first = all[0] as Run[];
  for (const runs of all) {
    if (runs.length !== first.length) return null;
    for (let i = 0; i < runs.length; i++) {
      const a = runs[i] as Run;
      const b = first[i] as Run;
      if (a.kind !== b.kind || (a.kind === 'char' && a.char !== b.char)) return null;
    }
  }
  let out = '^';
  first.forEach((run, i) => {
    const column = all.map((runs) => (runs[i] as Run).text);
    const lengths = column.map((t) => [...t].length);
    const min = Math.min(...lengths);
    const max = Math.max(...lengths);
    switch (run.kind) {
      case 'digit':
        out += quantify('\\d', min, max);
        break;
      case 'space':
        out += quantify('\\s', min, max);
        break;
      case 'char':
        out += quantify(escapeChar(run.char), min, max);
        break;
      case 'letter': {
        const joined = column.join('');
        const set = /^[a-z]+$/.test(joined) ? '[a-z]' : /^[A-Z]+$/.test(joined) ? '[A-Z]' : /^[A-Za-z]+$/.test(joined) ? '[A-Za-z]' : '\\p{L}';
        out += quantify(set, min, max);
        break;
      }
    }
  });
  return `${out}$`;
}

/** Whether a suggested pattern needs the `u` flag (it uses `\p{L}`). */
export function needsUnicodeFlag(pattern: string): boolean {
  return pattern.includes('\\p{');
}

/* -------------------------------------------------------------------------- */
/* Export                                                                      */
/* -------------------------------------------------------------------------- */

export type ExportLanguage = 'js-literal' | 'js-constructor' | 'python';

/** The chosen flags in canonical order, without duplicates or unknown letters. */
export function normalizeFlags(flags: string): string {
  return REGEX_FLAGS.filter((f) => flags.includes(f)).join('');
}

export function exportPattern(source: string, flags: string, language: ExportLanguage): string {
  const f = normalizeFlags(flags);
  switch (language) {
    case 'js-literal': {
      // A `/` outside a character class must be escaped in a literal.
      let out = '';
      let inSet = false;
      for (let i = 0; i < source.length; i++) {
        const c = source[i] as string;
        if (c === '\\') {
          out += c + (source[i + 1] ?? '');
          i++;
          continue;
        }
        if (c === '[') inSet = true;
        else if (c === ']') inSet = false;
        out += c === '/' && !inSet ? '\\/' : c;
      }
      return `/${out || '(?:)'}/${f}`;
    }
    case 'js-constructor':
      return `new RegExp(${JSON.stringify(source)}${f ? `, ${JSON.stringify(f)}` : ''})`;
    case 'python': {
      const body = source.replace(/\(\?<([A-Za-z_]\w*)>/g, '(?P<$1>').replace(/\\k<([A-Za-z_]\w*)>/g, '(?P=$1)');
      const names: string[] = [];
      if (f.includes('i')) names.push('re.IGNORECASE');
      if (f.includes('m')) names.push('re.MULTILINE');
      if (f.includes('s')) names.push('re.DOTALL');
      const literal = body.includes('"')
        ? body.includes("'")
          ? JSON.stringify(body)
          : `r'${body}'`
        : `r"${body}"`;
      return `re.compile(${literal}${names.length ? `, ${names.join(' | ')}` : ''})`;
    }
  }
}
