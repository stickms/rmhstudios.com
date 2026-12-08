import { describe, it, expect } from 'vitest';
import { readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

/**
 * Words ratchet (design.md, section 6, Words).
 *
 * The site's English copy avoids a short list of patterns that read as machine-written or as the interface explaining
 * itself. Every string in every English catalog `locales/en/*.json` is scanned (nested objects are walked, every string
 * leaf counts, plural forms included). The namespace is the file name without `.json`. Patterns:
 *
 *   em-dash      the character U+2014 anywhere. Use a full stop, a comma or brackets.
 *   exclamation  `!` outside `!=`, `{{interpolation}}`, markdown images (`![`), a leading `! ` icon glyph and the
 *                product names in `PRODUCT_NAMES` (names that contain `!`, such as "Slice It!"). State the fact; the
 *                page is not excited.
 *   hype         seamless, powerful, unleash, supercharge, revolutionary, game-changing, effortless.
 *   not-but      "not X, but Y" within one clause (`not`, up to 60 characters with no sentence end, semicolon, colon or
 *                em dash, then `but`). Say Y.
 *   mid-colon    a colon followed by a space and a lowercase letter, where more than three words come before it since
 *                the last sentence end or line break. design.md allows a colon that introduces a list or a label, so
 *                these are not flagged: a colon after "for example", "such as", "including" or "e.g.", and a colon
 *                whose following text reads as a list (two or more commas before the next sentence end, or
 *                " and "/" or " joining items after at least one comma). Times (10:30), URL schemes (https://) and `{{interpolation}}`
 *                are ignored. Otherwise write two sentences.
 *   explains-ui  "click/tap here", "click/tap on", "click/tap/press the button/link", "click/tap/press the <word>
 *                button/link", "press the button", "the button/link below/above", "this page/screen/section
 *                shows/lets you/allows you". The interface should not describe itself.
 *
 * Existing offenders are listed by key path in `words-ratchet-baseline.json`
 * (`{ "<namespace>": { "<pattern>": ["key.path", ...] } }`, every list sorted). A string is one entry per pattern,
 * however many times the pattern matches inside it (count per string, not per match). The baseline records the state on
 * 2026-12-08. The ratchet only turns one way:
 *  - a hit whose key is not listed for its namespace and pattern fails: reword the new string. The failure names the
 *    file, the key path and the matched text with about 25 characters of context either side;
 *  - a listed key that no longer matches fails: remove it from the baseline, so the room cannot be refilled.
 * There is no escape hatch other than rewording. A genuine false positive is fixed by tightening the pattern here,
 * with a note in the same commit.
 *
 * Limits: only `locales/en` is scanned. String literals outside `t()` calls (defaults in code) and markdown content
 * files are not seen.
 *
 * To drop fixed keys from the baseline: `WORDS_RATCHET_WRITE=1 pnpm test lib/__tests__/words-ratchet.test.ts`. The
 * helper only removes keys that no longer match. Once a baseline exists it never adds a key, so it cannot absorb a new
 * offender; a missing baseline file is written in full (bootstrap only).
 */
const root = join(__dirname, '..', '..');
const CATALOGS = 'locales/en';
const BASELINE = 'lib/__tests__/words-ratchet-baseline.json';

type Listed = Record<string, Record<string, string[]>>;
type Hit = { namespace: string; pattern: string; key: string; text: string };

/** Product names that contain `!`. They are removed before the exclamation match (the `!` is part of the name). */
const PRODUCT_NAMES = ['Slice It!'];

/** Replaces every match with spaces of the same length, so indexes stay valid in the original string. */
const pad = (s: string, re: RegExp) => s.replace(re, (m) => ' '.repeat(m.length));

/** Text with interpolations and URL schemes blanked (same length), so `{{n}}!` or `https://` do not match. */
const bare = (s: string) => pad(pad(s, /\{\{[^}]*\}\}/g), /\b[a-z][a-z0-9+.-]*:\/\/\S*/gi);

type Match = { index: number; text: string };
const found = (m: RegExpExecArray | null): Match | null => (m ? { index: m.index, text: m[0] } : null);

const PATTERNS: Record<string, (s: string) => Match | null> = {
  'em-dash': (s) => (s.includes('\u2014') ? { index: s.indexOf('\u2014'), text: '\u2014' } : null),
  exclamation: (s) => {
    let t = bare(s);
    for (const name of PRODUCT_NAMES) t = t.split(name).join(' '.repeat(name.length));
    t = pad(t, /!\[/g).replace(/^\s*!\s/, (m) => ' '.repeat(m.length));
    const m = /!(?!=)/.exec(t);
    if (!m) return null;
    const start = Math.max(0, m.index - 20);
    return { index: start, text: s.slice(start, m.index + 1) };
  },
  hype: (s) =>
    found(
      /\b(seamless(ly)?|powerful|unleash(es|ed)?|supercharge[sd]?|revolutionary|game-changing|effortless(ly)?)\b/i.exec(
        s,
      ),
    ),
  'not-but': (s) => found(/\bnot\b[^.?!;:\u2014]{1,60}?,?\s+but\b/i.exec(s)),
  'mid-colon': (s) => {
    const t = bare(s);
    const re = /:\s+(?=[a-z])/g;
    let m: RegExpExecArray | null;
    while ((m = re.exec(t))) {
      const before = t.slice(0, m.index);
      const sentence = before.split(/[.?!]\s+|\n+/).pop() ?? '';
      if (sentence.trim().split(/\s+/).length <= 3) continue;
      if (/\b(for example|such as|including|e\.g\.)$/i.test(sentence.trim())) continue;
      const after = t.slice(m.index + m[0].length).split(/[.?!]\s+|\n+/)[0];
      const commas = (after.match(/,/g) ?? []).length;
      if (commas >= 2 || (commas >= 1 && /\s(and|or)\s/.test(after))) continue;
      const lead = before.match(/(\S+\s+){0,2}\S+$/)?.[0] ?? '';
      const index = m.index - lead.length;
      return { index, text: s.slice(index, m.index + m[0].length + (after.split(/\s+/)[0] ?? '').length) };
    }
    return null;
  },
  'explains-ui': (s) =>
    found(
      /\b(click|tap)\s+(here|on)\b|\b(click|tap|press)\s+the\s+(button|link)\b|\b(click|tap|press)\s+the\s+\w+\s+(button|link)\b|\bpress\s+the\s+button\b|\bthe\s+(button|link)\s+(below|above)\b|\bthis\s+(page|screen|section)\s+(shows|lets\s+you|allows\s+you)\b/i.exec(
        s,
      ),
    ),
};

/** The match with 25 characters of the original string either side. */
function context(text: string, found: Match): string {
  return text.slice(Math.max(0, found.index - 25), found.index + found.text.length + 25);
}

function walk(value: unknown, path: string, out: (key: string, text: string) => void) {
  if (typeof value === 'string') out(path, value);
  else if (value && typeof value === 'object') {
    for (const [k, v] of Object.entries(value)) walk(v, path ? `${path}.${k}` : k, out);
  }
}

function scan(): Hit[] {
  const hits: Hit[] = [];
  for (const file of readdirSync(join(root, CATALOGS))
    .filter((f) => f.endsWith('.json'))
    .sort()) {
    const namespace = file.slice(0, -'.json'.length);
    const data = JSON.parse(readFileSync(join(root, CATALOGS, file), 'utf8'));
    walk(data, '', (key, text) => {
      for (const [pattern, match] of Object.entries(PATTERNS)) {
        const hit = match(text);
        if (hit !== null) hits.push({ namespace, pattern, key, text: context(text, hit) });
      }
    });
  }
  return hits;
}

function toListed(hits: Hit[]): Listed {
  const out: Listed = {};
  for (const h of hits) {
    const list = ((out[h.namespace] ??= {})[h.pattern] ??= []);
    if (!list.includes(h.key)) list.push(h.key);
  }
  for (const pats of Object.values(out)) for (const p of Object.keys(pats)) pats[p].sort();
  return Object.fromEntries(
    Object.entries(out)
      .sort(([a], [b]) => (a < b ? -1 : 1))
      .map(([ns, pats]) => [ns, Object.fromEntries(Object.entries(pats).sort(([a], [b]) => (a < b ? -1 : 1)))]),
  );
}

const hits = scan();
const now = toListed(hits);
let baseline: Listed = {};
let haveBaseline = true;
try {
  baseline = JSON.parse(readFileSync(join(root, BASELINE), 'utf8'));
} catch (e) {
  // Only a missing file bootstraps; a parse error or any other failure must surface.
  if ((e as NodeJS.ErrnoException).code !== 'ENOENT') throw e;
  haveBaseline = false;
}

if (process.env.WORDS_RATCHET_WRITE) {
  // Never adds a key once a baseline exists; only drops keys that no longer match.
  const next: Listed = {};
  const source = haveBaseline ? baseline : now;
  for (const [ns, pats] of Object.entries(source)) {
    for (const [p, keys] of Object.entries(pats)) {
      const kept = keys.filter((k) => now[ns]?.[p]?.includes(k)).sort();
      if (kept.length) (next[ns] ??= {})[p] = kept;
    }
  }
  writeFileSync(join(root, BASELINE), `${JSON.stringify(next, null, 2)}\n`);
  baseline = next;
  haveBaseline = true;
}

const listed = (ns: string, p: string, key: string) => baseline[ns]?.[p]?.includes(key) ?? false;

describe('design.md section 6: words ratchet', () => {
  it('scans the English catalogs', () => {
    expect(readdirSync(join(root, CATALOGS)).filter((f) => f.endsWith('.json')).length).toBeGreaterThan(100);
  });

  it('no string gains a banned pattern', () => {
    const over = hits
      .filter((h) => !listed(h.namespace, h.pattern, h.key))
      .map((h) => `${CATALOGS}/${h.namespace}.json  ${h.key}  [${h.pattern}]  "${h.text}"`);
    expect(over, `Banned wording found. Reword it; do not add keys to ${BASELINE} (design.md section 6).`).toEqual([]);
  });

  it('the baseline only shrinks', () => {
    const gone: string[] = [];
    for (const [ns, pats] of Object.entries(baseline)) {
      for (const [p, keys] of Object.entries(pats)) {
        for (const k of keys) if (!now[ns]?.[p]?.includes(k)) gone.push(`${ns} / ${p}: ${k}`);
      }
    }
    expect(gone, `Copy improved. Remove these keys from ${BASELINE}, or run with WORDS_RATCHET_WRITE=1.`).toEqual([]);
  });

  it('self-check: product names, colon lists, original-string indexes', () => {
    expect(PATTERNS.exclamation('Slice It! menu')).toBeNull();
    expect(PATTERNS.exclamation('Slice It! is fun!')).not.toBeNull();
    expect(PATTERNS['mid-colon']('You can pick several things, such as: red, blue and green')).toBeNull();
    expect(PATTERNS['mid-colon']('You can choose from these options: red, green, blue')).toBeNull();
    expect(PATTERNS['mid-colon']('Pick one of the colours: red, green or blue')).toBeNull();
    expect(PATTERNS['mid-colon']('This is the reason we did it: money')).not.toBeNull();
    expect(PATTERNS['mid-colon']('Done.\nThis is the reason we did it: money')).not.toBeNull();
    const text = '{{count}} {{count}} {{count}} and this is the reason we did it: money';
    expect(context(text, PATTERNS['mid-colon'](text)!)).toContain('reason we did it: money');
    const bang = '{{name}} {{name}} wow!';
    expect(PATTERNS.exclamation(bang)!.index + PATTERNS.exclamation(bang)!.text.length).toBe(bang.length);
  });

  it('every baseline entry names a known pattern', () => {
    const unknown = Object.entries(baseline).flatMap(([ns, pats]) =>
      Object.keys(pats)
        .filter((p) => !(p in PATTERNS))
        .map((p) => `${ns} / ${p}`),
    );
    expect(unknown).toEqual([]);
  });
});
