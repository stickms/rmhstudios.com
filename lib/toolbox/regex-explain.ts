/**
 * A plain-English outline of a JavaScript regular expression: one row per piece, in order, indented
 * by group depth. The rows carry a `kind` and its arguments rather than prose, so the component
 * writes each sentence through `t()` with a literal key.
 *
 * It reads the pattern's syntax directly and never runs it, so a pattern that would not compile
 * still gets an outline up to the point it makes sense.
 */

export type ExplainKind =
  | 'literal'
  | 'any'
  | 'digit'
  | 'not-digit'
  | 'word'
  | 'not-word'
  | 'space'
  | 'not-space'
  | 'word-boundary'
  | 'not-word-boundary'
  | 'start'
  | 'end'
  | 'tab'
  | 'newline'
  | 'return'
  | 'escaped'
  | 'unicode-property'
  | 'char-code'
  | 'backreference'
  | 'set'
  | 'not-set'
  | 'group'
  | 'named-group'
  | 'non-capturing'
  | 'lookahead'
  | 'not-lookahead'
  | 'lookbehind'
  | 'not-lookbehind'
  | 'or'
  | 'zero-or-more'
  | 'one-or-more'
  | 'optional'
  | 'exactly'
  | 'at-least'
  | 'between';

export interface ExplainRow {
  kind: ExplainKind;
  /** The piece of the pattern this row describes, as written. */
  token: string;
  /** Group nesting, 0 at the top. */
  depth: number;
  /** The text for `literal`, `escaped` and `set`; the group number or name for groups and backreferences. */
  arg?: string;
  /** Repeat counts for the quantifier kinds. */
  min?: number;
  max?: number;
  /** A quantifier followed by `?`: it takes as little as it can. */
  lazy?: boolean;
  /** `\\P{...}`: the property must not hold. */
  negated?: boolean;
  /** For a group, its number among the capturing groups. */
  index?: number;
}

const SIMPLE_ESCAPES: Record<string, ExplainKind> = {
  d: 'digit',
  D: 'not-digit',
  w: 'word',
  W: 'not-word',
  s: 'space',
  S: 'not-space',
  b: 'word-boundary',
  B: 'not-word-boundary',
  t: 'tab',
  n: 'newline',
  r: 'return',
};

const QUANTIFIER = /^\{(\d+)(?:(,)(\d*))?\}/;

export function explainRegex(source: string): ExplainRow[] {
  const rows: ExplainRow[] = [];
  let depth = 0;
  let groupCount = 0;
  let literal = '';
  let i = 0;

  const flush = (keepLast = false) => {
    if (!literal) return;
    const last = keepLast ? literal.slice(-1) : '';
    const head = keepLast ? literal.slice(0, -1) : literal;
    if (head) rows.push({ kind: 'literal', token: head, arg: head, depth });
    literal = last;
  };
  const pushLiteralChar = () => {
    if (literal) rows.push({ kind: 'literal', token: literal, arg: literal, depth });
    literal = '';
  };

  while (i < source.length) {
    const c = source[i] as string;

    if (c === '\\') {
      flush();
      const next = source[i + 1];
      if (next === undefined) {
        rows.push({ kind: 'escaped', token: '\\', arg: '\\', depth });
        i++;
        continue;
      }
      const simple = SIMPLE_ESCAPES[next];
      if (simple) {
        rows.push({ kind: simple, token: `\\${next}`, depth });
        i += 2;
      } else if ((next === 'p' || next === 'P') && source[i + 2] === '{') {
        const end = source.indexOf('}', i + 3);
        const stop = end < 0 ? source.length : end + 1;
        rows.push({
          kind: 'unicode-property',
          token: source.slice(i, stop),
          arg: source.slice(i + 3, end < 0 ? source.length : end),
          depth,
          negated: next === 'P',
        });
        i = stop;
      } else if (next === 'k' && source[i + 2] === '<') {
        const end = source.indexOf('>', i + 3);
        const stop = end < 0 ? source.length : end + 1;
        rows.push({
          kind: 'backreference',
          token: source.slice(i, stop),
          arg: source.slice(i + 3, end < 0 ? source.length : end),
          depth,
        });
        i = stop;
      } else if (/[1-9]/.test(next)) {
        let end = i + 2;
        while (/\d/.test(source[end] ?? '')) end++;
        rows.push({ kind: 'backreference', token: source.slice(i, end), arg: source.slice(i + 1, end), depth });
        i = end;
      } else if (next === 'x' && /^[0-9a-f]{2}/i.test(source.slice(i + 2, i + 4))) {
        rows.push({ kind: 'char-code', token: source.slice(i, i + 4), arg: source.slice(i + 2, i + 4), depth });
        i += 4;
      } else if (next === 'u' && /^[0-9a-f]{4}/i.test(source.slice(i + 2, i + 6))) {
        rows.push({ kind: 'char-code', token: source.slice(i, i + 6), arg: source.slice(i + 2, i + 6), depth });
        i += 6;
      } else {
        rows.push({ kind: 'escaped', token: `\\${next}`, arg: next, depth });
        i += 2;
      }
      continue;
    }

    if (c === '[') {
      flush();
      let end = i + 1;
      const negated = source[end] === '^';
      if (negated) end++;
      const setStart = end;
      while (end < source.length && source[end] !== ']') end += source[end] === '\\' ? 2 : 1;
      const stop = Math.min(end + 1, source.length);
      rows.push({
        kind: negated ? 'not-set' : 'set',
        token: source.slice(i, stop),
        arg: source.slice(setStart, Math.min(end, source.length)),
        depth,
      });
      i = stop;
      continue;
    }

    if (c === '(') {
      flush();
      const rest = source.slice(i);
      const named = /^\(\?<([A-Za-z_$][\w$]*)>/.exec(rest);
      let kind: ExplainKind = 'group';
      let length = 1;
      let arg: string | undefined;
      let index: number | undefined;
      if (rest.startsWith('(?:')) {
        kind = 'non-capturing';
        length = 3;
      } else if (rest.startsWith('(?=')) {
        kind = 'lookahead';
        length = 3;
      } else if (rest.startsWith('(?!')) {
        kind = 'not-lookahead';
        length = 3;
      } else if (rest.startsWith('(?<=')) {
        kind = 'lookbehind';
        length = 4;
      } else if (rest.startsWith('(?<!')) {
        kind = 'not-lookbehind';
        length = 4;
      } else if (named) {
        kind = 'named-group';
        length = named[0].length;
        arg = named[1];
        index = ++groupCount;
      } else {
        index = ++groupCount;
      }
      rows.push({ kind, token: source.slice(i, i + length), depth, ...(arg ? { arg } : {}), ...(index ? { index } : {}) });
      depth++;
      i += length;
      continue;
    }

    if (c === ')') {
      flush();
      depth = Math.max(0, depth - 1);
      i++;
      continue;
    }

    if (c === '|') {
      flush();
      rows.push({ kind: 'or', token: '|', depth });
      i++;
      continue;
    }

    if (c === '.' || c === '^' || c === '$') {
      flush();
      rows.push({ kind: c === '.' ? 'any' : c === '^' ? 'start' : 'end', token: c, depth });
      i++;
      continue;
    }

    if (c === '*' || c === '+' || c === '?' || c === '{') {
      const brace = c === '{' ? QUANTIFIER.exec(source.slice(i)) : null;
      if (c === '{' && !brace) {
        literal += c;
        i++;
        continue;
      }
      // The quantifier belongs to the character before it, not to the whole literal run.
      flush(true);
      pushLiteralChar();
      let length = 1;
      let kind: ExplainKind = c === '*' ? 'zero-or-more' : c === '+' ? 'one-or-more' : 'optional';
      let min: number | undefined;
      let max: number | undefined;
      if (brace) {
        length = brace[0].length;
        min = Number(brace[1]);
        if (!brace[2]) kind = 'exactly';
        else if (brace[3] === '') kind = 'at-least';
        else {
          kind = 'between';
          max = Number(brace[3]);
        }
      }
      const lazy = source[i + length] === '?';
      rows.push({
        kind,
        token: source.slice(i, i + length + (lazy ? 1 : 0)),
        depth,
        ...(min === undefined ? {} : { min }),
        ...(max === undefined ? {} : { max }),
        ...(lazy ? { lazy: true } : {}),
      });
      i += length + (lazy ? 1 : 0);
      continue;
    }

    literal += c;
    i++;
  }
  flush();
  return rows;
}
