import { describe, it, expect } from 'vitest';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { designUnits } from './design-units';

/**
 * Type ratchet: a design unit sets at most 3 font families and at most 3 distinct widths.
 *
 * RMH Capital once set one variable family at a dozen different `font-stretch` widths, which read as a dozen faces.
 * Nothing mechanical noticed. This gate counts them.
 *
 * The design units are defined in `design-units.ts` (features, components with their own route, and the
 * `ROUTE_UNITS` alias table). A unit's files are its directories and route files; only `.css`, `.tsx` and `.ts` files
 * are read, and `*.test.*` and `__tests__` are skipped. `/* *\/` and `//` comments are stripped before matching, but
 * never inside quoted or template strings (`accept="image/*"` is kept). The
 * cap is per unit, not per page: a unit that spans ten pages shares one budget.
 *
 * Families: a family is the PRIMARY face of a declaration, the first name in the stack that is not generic (serif,
 * sans-serif, monospace, system-ui, ui-*, ...), not -apple-system or BlinkMacSystemFont, not ending in ` Fallback`
 * and not a function. Names may be quoted or bare. Declarations are CSS `font-family`, `fontFamily` literals, the CSS
 * `font:` shorthand and canvas `ctx.font = '...'` strings (the first top-level comma segment, minus the style, variant,
 * weight and `<size>[/<line-height>]` tokens), and custom properties whose name contains `font` and whose value looks
 * like a font stack (a quoted name, a comma, or a trailing generic family; bare keywords are not stacks). Size, weight,
 * stretch and style properties are not families. Later names in a stack are fallbacks and are not counted.
 * A small-caps cut published as its own family (`Marcellus SC`, `Cormorant SC`) is one design with its roman, so a
 * trailing ` SC` is dropped and the cut counts as its family.
 * A primary of `var(--font-<name>[, ...])` counts as the family `var:--font-<name>`, so each site-wide next/font
 * variable counts once. Families reached through any other variable are left to review.
 *
 * Widths are normalised to a number: the keywords map ultra-condensed 50, extra-condensed 62.5, condensed 75,
 * semi-condensed 87.5, semi-expanded 112.5, expanded 125, extra-expanded 150, ultra-expanded 200; numerics are
 * `parseFloat`ed with or without `%`. Sources are CSS `font-stretch`, JSX/TS `fontStretch` and `wdth` values in
 * `font-variation-settings`. `normal`, 100 and the CSS-wide keywords are not counted, nor are `@font-face` ranges
 * such as `75% 125%`. Any non-literal width (`calc()`, `var()`, a template or an identifier) is counted in one
 * "dynamic" bucket that counts as one width. Computed widths are left to review: the gate cannot see their values.
 *
 * Every failure lists the values with the first file that sets each.
 *
 * Units already over a cap are in `type-ratchet-baseline.json` with their counts on 2026-12-08, as
 * `{ families?, widths?, reason? }`; only the dimension over its cap is stored (`{ "widths": 6 }`) and the other is
 * held to the normal cap. A count only goes down. Exception path: a reviewer may add a unit to the baseline
 * with a one-line `reason` field saying why it needs more than the cap. Without a review a unit is never added.
 * How to read a failure:
 *  - "over its cap" for a unit not on the baseline: cut the unit back to 3 families and 3 widths. Pick the few that
 *    carry meaning (body, display, data) and map the rest onto them.
 *  - "more than its baseline": the unit gained a family or a width. Remove the new one.
 *  - "fewer than its baseline": good. Lower the number in the baseline. A stored dimension that is at or under its cap
 *    now says "delete it": remove it (and the unit's line once nothing is left), so the room cannot be refilled.
 */
const root = join(__dirname, '..', '..');
const BASELINE = 'lib/__tests__/type-ratchet-baseline.json';
const MAX_FAMILIES = 3;
const MAX_WIDTHS = 3;

type Counts = { families?: number; widths?: number; reason?: string };
type Measure = { families: Map<string, string>; widths: Map<string, string> };

const GENERIC =
  /^(serif|sans-serif|monospace|cursive|fantasy|system-ui|ui-[a-z-]+|emoji|math|fangsong|inherit|initial|unset|revert|revert-layer|-apple-system|blinkmacsystemfont)$/i;
const IGNORED_WIDTH = /^(normal|100|inherit|initial|unset|revert|revert-layer)$/i;
const KEYWORD_WIDTH: Record<string, number> = {
  'ultra-condensed': 50,
  'extra-condensed': 62.5,
  condensed: 75,
  'semi-condensed': 87.5,
  'semi-expanded': 112.5,
  expanded: 125,
  'extra-expanded': 150,
  'ultra-expanded': 200,
};
const DYNAMIC = 'dynamic';

const norm = (v: string) => v.trim().replace(/\s+/g, ' ');

/** Strip comments, keeping quoted and template strings intact. */
function stripComments(src: string): string {
  return src.replace(
    /("(?:\\[\s\S]|[^"\\\n])*"|'(?:\\[\s\S]|[^'\\\n])*'|`(?:\\[\s\S]|[^`\\])*`)|\/\*[\s\S]*?\*\/|(?<!:)\/\/[^\n]*/g,
    (_m, str?: string) => str ?? '',
  );
}

/** Split a declaration value at top-level commas. */
function splitStack(decl: string): string[] {
  const out: string[] = [];
  let depth = 0;
  let cur = '';
  for (const ch of decl) {
    if (ch === '(') depth++;
    if (ch === ')') depth = Math.max(0, depth - 1);
    if (ch === ',' && depth === 0) {
      out.push(cur);
      cur = '';
    } else cur += ch;
  }
  out.push(cur);
  return out;
}

const VAR_FONT = /^var\(\s*(--font-[\w-]+)/i;
const NOT_FAMILY_VAR = /^--font-(size|weight|stretch|style|variant|feature|variation|width|height)/i;
const STACK_GENERIC =
  /(^|[\s,])(serif|sans-serif|monospace|cursive|fantasy|system-ui|ui-[a-z-]+|emoji|math|fangsong)\s*$/i;

/** The primary face of a font stack, or undefined. */
function primaryFamily(decl: string, local?: ReadonlySet<string>): string | undefined {
  for (const raw of splitStack(decl)) {
    const t = raw.replace(/!important/i, '').trim();
    const name = t.replace(/^(['"`])(.*)\1$/s, '$2').trim();
    const v = VAR_FONT.exec(name);
    if (v) {
      if (NOT_FAMILY_VAR.test(v[1])) continue;
      if (local?.has(v[1].toLowerCase())) return undefined; // defined by this unit with a stack: already counted
      return `var:${v[1]}`;
    }
    if (!name || /[()${}]/.test(name)) continue;
    if (GENERIC.test(name) || / Fallback$/i.test(name)) continue;
    if (!/^[A-Za-z][\w .'-]*$/.test(name)) continue;
    if (/^(bold|bolder|lighter|italic|oblique|normal|small-caps)$/i.test(name)) continue;
    return name.replace(/ SC$/, '');
  }
  return undefined;
}

/** A custom property value counts as a font stack only if it looks like one. */
function looksLikeStack(value: string): boolean {
  const v = value.replace(/!important/i, '').trim();
  return /['"`]/.test(v) || splitStack(v).length > 1 || STACK_GENERIC.test(v);
}

/** Split on whitespace outside quotes and parentheses. */
function tokens(s: string): string[] {
  const out: string[] = [];
  let cur = '';
  let depth = 0;
  let q = '';
  for (const ch of s) {
    if (q) {
      cur += ch;
      if (ch === q) q = '';
    } else if (ch === '"' || ch === "'") {
      q = ch;
      cur += ch;
    } else {
      if (ch === '(') depth++;
      if (ch === ')') depth = Math.max(0, depth - 1);
      if (/\s/.test(ch) && depth === 0) {
        if (cur) out.push(cur);
        cur = '';
      } else cur += ch;
    }
  }
  if (cur) out.push(cur);
  return out;
}

const SHORTHAND_WORD =
  /^(normal|italic|oblique|small-caps|bold|bolder|lighter|[1-9]00|1000|ultra-condensed|extra-condensed|condensed|semi-condensed|semi-expanded|expanded|extra-expanded|ultra-expanded|[\d.]+(deg|grad|rad|turn)|[\d.]+%)$/i;
const SHORTHAND_SIZE =
  /^(([\d.]+(px|em|rem|pt|pc|cm|mm|in|vw|vh|vmin|vmax|ch|ex|cap|lh|rlh|cqw|cqh|cqi|cqb|%)?|(xx|x)?-?small|medium|(x|xx|xxx)-large|large|larger|smaller)(\/\S*)?|\/\S*)$/i;

/** The family stack of a `font:` shorthand (or a canvas font string), as a stack for primaryFamily. */
function shorthandStack(raw: string): string {
  let v = raw
    .replace(/!important/i, '')
    .trim()
    .replace(/;$/, '');
  const whole = /^(['"`])(.*)\1$/s.exec(v);
  if (whole) v = whole[2];
  const first = splitStack(v)[0].replace(/\s*\/\s*/g, '/');
  return tokens(first)
    .filter((t) => !t.includes('${') && !SHORTHAND_WORD.test(t) && !SHORTHAND_SIZE.test(t))
    .join(' ');
}

/** A width as a normalised key, `undefined` for an ignored value. */
function widthKey(raw: string): string | undefined {
  const v = norm(
    raw
      .replace(/!important/i, '')
      .trim()
      .replace(/^(['"`])(.*)\1$/s, '$2'),
  );
  if (!v || IGNORED_WIDTH.test(v)) return undefined;
  if (/^[\d.]+%?\s+[\d.]+%?$/.test(v)) return undefined; // @font-face range
  if (v.toLowerCase() in KEYWORD_WIDTH) return String(KEYWORD_WIDTH[v.toLowerCase()]);
  if (/^[\d.]+%?$/.test(v)) {
    const n = parseFloat(v);
    return n === 100 ? undefined : String(n);
  }
  return DYNAMIC;
}

function measure(files: string[]): Measure {
  const families = new Map<string, string>();
  const widths = new Map<string, string>();
  const addWidth = (raw: string, file: string) => {
    const k = widthKey(raw);
    if (k !== undefined && !widths.has(k)) widths.set(k, file);
  };
  const sources = files.map((file) => [file, stripComments(readFileSync(join(root, file), 'utf8'))] as const);
  const local = new Set<string>();
  for (const [, src] of sources)
    for (const m of src.matchAll(/(?<![\w-])(--font-[\w-]+)\s*:\s*([^;}\n]+)/gi))
      if (!NOT_FAMILY_VAR.test(m[1]) && looksLikeStack(m[2])) local.add(m[1].toLowerCase());
  for (const [file, src] of sources) {
    const isTs = /\.tsx?$/.test(file);
    for (const m of src.matchAll(/(?<![\w-])font-stretch\s*:\s*([^;}\n]+)/g)) addWidth(m[1], file);
    for (const m of src.matchAll(/(?<![\w-])fontStretch\s*:\s*([^,}\n]+)/g)) addWidth(m[1], file);
    for (const m of src.matchAll(/(['"])wdth\1\s*(\$\{[^}]*\}|(?:var|calc)\([^)]*\)|[^\s,;'"}]+)/g))
      addWidth(m[2], file);
    const decls = [
      ...[...src.matchAll(/(?<![\w-])font-family\s*:\s*([^;}\n]+)/g)].map((m) => m[1]),
      ...[...src.matchAll(/(?<![\w-])--[\w-]*font[\w-]*\s*:\s*([^;}\n]+)/gi)]
        .filter((m) => !/^--[\w-]*font-(size|weight|stretch|style|variant|feature|variation|width|height)/i.test(m[0]))
        .filter((m) => looksLikeStack(m[1]))
        .map((m) => m[1]),
      ...[...src.matchAll(/(?<![\w-])fontFamily\s*:\s*(['"`])((?:(?!\1).)*)\1/g)].map((m) => m[2]),
      ...(isTs
        ? [...src.matchAll(/(?<![\w-])font\s*:\s*(['"`])((?:(?!\1).)*)\1/g)].map((m) => shorthandStack(m[2]))
        : [...src.matchAll(/(?<![\w-])font\s*:\s*([^;}\n]+)/g)].map((m) => shorthandStack(m[1]))),
      ...[...src.matchAll(/\.font\s*=\s*(['"`])((?:(?!\1).)*)\1/g)].map((m) => shorthandStack(m[2])),
    ];
    for (const decl of decls) {
      const fam = primaryFamily(decl, local);
      if (fam && !families.has(fam)) families.set(fam, file);
    }
  }
  return { families, widths };
}

const show = (m: Map<string, string>) => [...m].map(([v, f]) => `${v} (${f})`).join(', ') || 'none';
const detail = (m: Measure) => `families: ${show(m.families)}; widths: ${show(m.widths)}`;

const baseline: Record<string, Counts> = JSON.parse(readFileSync(join(root, BASELINE), 'utf8')).units;
const measured = new Map(designUnits(root).map((u) => [u.name, measure(u.files())] as const));

describe('type ratchet: families and widths per design unit', () => {
  it('finds the design units', () => {
    expect(measured.has('rmh-capital')).toBe(true);
    expect(measured.has('elections')).toBe(true);
    expect(measured.size).toBeGreaterThan(15);
  });

  it(`a unit not on the baseline stays within ${MAX_FAMILIES} families and ${MAX_WIDTHS} widths`, () => {
    const over = [...measured]
      .filter(([n, c]) => !(n in baseline) && (c.families.size > MAX_FAMILIES || c.widths.size > MAX_WIDTHS))
      .map(([n, c]) => `${n}: ${c.families.size} families, ${c.widths.size} widths. ${detail(c)}`);
    expect(
      over,
      `These units are over their cap (${MAX_FAMILIES} families, ${MAX_WIDTHS} widths, counted per unit, not per page). ` +
        'Cut the unit back. A reviewer may add it to the baseline with a reason; see the docblock of lib/__tests__/type-ratchet.test.ts.',
    ).toEqual([]);
  });

  it('a unit on the baseline does not gain a family or a width', () => {
    const grown = Object.entries(baseline)
      .filter(([n]) => measured.has(n))
      .flatMap(([n, b]) => {
        const c = measured.get(n)!;
        const rows: string[] = [];
        const famMax = b.families ?? MAX_FAMILIES;
        const widMax = b.widths ?? MAX_WIDTHS;
        if (c.families.size > famMax)
          rows.push(
            `${n}: ${c.families.size} families, more than its ${b.families === undefined ? 'cap' : 'baseline'} ${famMax}. ${detail(c)}`,
          );
        if (c.widths.size > widMax)
          rows.push(
            `${n}: ${c.widths.size} widths, more than its ${b.widths === undefined ? 'cap' : 'baseline'} ${widMax}. ${detail(c)}`,
          );
        return rows;
      });
    expect(grown, 'Remove the family or width you added; the baseline never grows.').toEqual([]);
  });

  it('the baseline only shrinks', () => {
    const stale = Object.entries(baseline).flatMap(([n, b]) => {
      const c = measured.get(n);
      if (!c) return [`${n}: the unit is gone`];
      const rows: string[] = [];
      if (b.families !== undefined && c.families.size <= MAX_FAMILIES)
        rows.push(`${n}: families is ${c.families.size} now, within the cap`);
      if (b.widths !== undefined && c.widths.size <= MAX_WIDTHS)
        rows.push(`${n}: widths is ${c.widths.size} now, within the cap`);
      return rows;
    });
    expect(
      stale,
      `These baseline entries are within the caps now, or the unit is gone: delete them from ${BASELINE}`,
    ).toEqual([]);
    const fewer = Object.entries(baseline)
      .filter(([n]) => measured.has(n))
      .flatMap(([n, b]) => {
        const c = measured.get(n)!;
        const rows: string[] = [];
        if (b.families !== undefined && c.families.size > MAX_FAMILIES && c.families.size < b.families)
          rows.push(`${n}: ${b.families} families on the baseline, ${c.families.size} now. ${detail(c)}`);
        if (b.widths !== undefined && c.widths.size > MAX_WIDTHS && c.widths.size < b.widths)
          rows.push(`${n}: ${b.widths} widths on the baseline, ${c.widths.size} now. ${detail(c)}`);
        return rows;
      });
    expect(fewer, `Lower these numbers in ${BASELINE}`).toEqual([]);
  });
});

describe('type ratchet: measurement helpers', () => {
  it('widthKey trims around quotes', () => {
    expect(widthKey("'125% '")).toBe('125');
    expect(widthKey(" ' 125%' ")).toBe('125');
    expect(widthKey('calc(1% + 2%)')).toBe(DYNAMIC);
  });

  it('counts the font shorthand and canvas font strings', () => {
    expect(primaryFamily(shorthandStack('italic bold 12px/1.5 "Mona Sans", Arial, sans-serif'))).toBe('Mona Sans');
    expect(primaryFamily(shorthandStack('700 1.2rem Inter, serif'))).toBe('Inter');
    expect(primaryFamily(shorthandStack("'16px Fira Code'"))).toBe('Fira Code');
    expect(primaryFamily(shorthandStack('12px / 2 monospace'))).toBeUndefined();
    expect(primaryFamily(shorthandStack('bold 12px var(--font-inter), serif'))).toBe('var:--font-inter');
  });

  it('font: in TypeScript counts only a string literal', () => {
    const fam = (src: string) =>
      [...src.matchAll(/(?<![\w-])font\s*:\s*(['"`])((?:(?!\1).)*)\1/g)].map((m) =>
        primaryFamily(shorthandStack(m[2])),
      );
    expect(fam('{ font: Type, }')).toEqual([]);
    expect(fam('font: number;')).toEqual([]);
    expect(fam('font: k.font')).toEqual([]);
    expect(fam("{ font: '12px Inter, serif' }")).toEqual(['Inter']);
  });

  it('a font variable the unit defines itself counts once', () => {
    const local = new Set(['--font-x']);
    expect(primaryFamily('var(--font-x), sans-serif', local)).toBeUndefined();
    expect(primaryFamily("'Geist Variable', sans-serif", local)).toBe('Geist Variable');
    expect(primaryFamily('var(--font-y), sans-serif', local)).toBe('var:--font-y');
  });

  it('a font custom property counts only when it looks like a font stack', () => {
    expect(looksLikeStack("'Mona Sans', sans-serif")).toBe(true);
    expect(looksLikeStack('Georgia, serif')).toBe(true);
    expect(looksLikeStack('ui-monospace')).toBe(true);
    expect(looksLikeStack('swap')).toBe(false);
    expect(looksLikeStack('inherit')).toBe(false);
    expect(looksLikeStack('Georgia')).toBe(false);
  });

  it('stripComments keeps strings and removes comments', () => {
    const src = 'a accept="image/*" b /* c */ d // e\nurl(http://x) `//k`';
    expect(stripComments(src)).toBe('a accept="image/*" b  d \nurl(http://x) `//k`');
  });

  it('maps site-wide font variables to one family key each', () => {
    expect(primaryFamily('var(--font-inter), sans-serif')).toBe('var:--font-inter');
    expect(primaryFamily('var(--font-inter, Arial)')).toBe('var:--font-inter');
    expect(primaryFamily('var(--font-size-md)')).toBeUndefined();
    expect(primaryFamily('var(--other), sans-serif')).toBeUndefined();
  });
});

if (process.env.TYPE_RATCHET_PRINT) {
  console.log(
    JSON.stringify(
      Object.fromEntries(
        [...measured].map(([n, m]) => [
          n,
          { families: Object.fromEntries(m.families), widths: Object.fromEntries(m.widths) },
        ]),
      ),
      null,
      1,
    ),
  );
}
