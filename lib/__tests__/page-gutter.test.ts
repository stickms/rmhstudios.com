/**
 * The page-gutter gate: a site-tier page does not indent its content a second time.
 *
 * `PageLayout` and `PageFrame` already pad the page, and the title sits on that edge. A wrapper with a site radius and
 * horizontal padding and nothing to see (no fill, ring, shadow or all-sides border) is a ghost box: it pushes the
 * content off the edge the title is on, and the reader sees a misaligned column with no reason for it. That is the one
 * shape this gate fails, on a site-tier `.tsx` file under `components/`, `features/` or `app/routes/`. The class text
 * of one element is a `className` value, or a `cn(` / `clsx(` / `cva(` call's arguments with every string literal
 * inside it joined.
 *
 * Never flagged: a control, a picture or an overlay (by class marker or tag); a keycap (`kbd`), a `figure` and an
 * element with an inline `style` colour (a swatch); a class string on the app-tier (`*-app-*`, `rounded-app*`) or a
 * brand (`*-rebar-*`) palette, which is another tier's look; and a class picked from an upper-case lookup table
 * (`BAND[i]`), which may carry a fill the scan cannot read.
 *
 * Until 2026-12-06 this file was `steel-rules.test.ts` and also failed a bordered group box, the `surface-card` and
 * `surface-panel` roles and an import of `components/ui/card` (Steel R3, rules before boxes). The owner retired R3
 * with the rest of Steel's look rules, so a site page may box a group of content again; those three checks and the
 * 1px-rule check on the divider stylesheet are gone. A boxed surface written by hand outside `components/ui/` is still
 * counted by `ui-handrolled-ratchet.test.ts`: build it as a primitive.
 */
import { describe, expect, it } from 'vitest';
import { readFileSync, readdirSync } from 'node:fs';
import { join } from 'node:path';
import { isSiteTier } from '../../eslint-local-rules/design-scope.js';

const ROOT = process.cwd();
const SCAN_DIRS = ['components', 'features', join('app', 'routes')];

/** The pointer every violation prints. */
const POINTER =
  'PageLayout and PageFrame supply the page gutter (' +
  join('components', 'feed', 'PageLayout.tsx') +
  '); see ' +
  join('docs', 'page-consistency.md') +
  ' section 3, Structure.';

export type GutterKind = 'ghost-box';

export interface GutterViolation {
  file: string;
  line: number;
  kind: GutterKind;
  detail: string;
}

/** Tags whose border is the control itself (or a picture, or a dialog), not a group box. */
const CONTROL_TAGS = new Set([
  'Button',
  'Input',
  'Select',
  'Textarea',
  'button',
  'input',
  'select',
  'textarea',
  'img',
  'kbd',
  'figure',
]);
const OVERLAY_TAG_PREFIXES = ['Dialog', 'Popover', 'Menu'];

/** A class token, optionally behind variant prefixes (`md:`, `hover:`, `[&>*]:`). */
const token = (name: string) => new RegExp(`(?:^|\\s)(?:\\S*:)*${name}(?![\\w-])`);
const CONTROL_MARKERS = [
  /(?:^|\s)(?:\S*:)*bg-site-surface(?![\w-])/,
  /(?:^|\s)(?:\S*:)*bg-site-bg-subtle(?![\w-])/,
  token('surface-field'),
  token('surface-overlay'),
  /(?:^|\s)(?:\S*:)*aspect-/,
  /(?:^|\s)(?:\S*:)*size-\d/,
];
/**
 * A ghost box: `rounded-site` with horizontal padding and nothing to see (no fill, ring, shadow or all-sides border).
 * Its padding indents the content away from the page edge that the title sits on. Vertical padding alone is fine (it is spacing); a row that needs a hover fill uses `row-hover`.
 */
const ROUNDED_SITE = /(?:^|\s)(?:\S*:)*rounded-site(?![\w-])/;
const HORIZONTAL_PAD = /(?:^|\s)(?:\S*:)*(?:p|px|ps|pe|pl|pr)-\d/;
const VISIBLE_SURFACE = [
  token('border'),
  /(?:^|\s)(?:\S*:)*bg-/,
  /(?:^|\s)(?:\S*:)*ring(?:-|\s|$)/,
  /(?:^|\s)(?:\S*:)*shadow/,
  token('surface-overlay'),
  token('surface-field'),
  token('surface-chrome'),
];
/** A constant-named table indexed in the class expression: its entries can hold the fill the scanner cannot see. */
const LOOKUP_CLASS = /\b[A-Z][A-Z0-9_]*\[/;
const FIXED_H = /(?:^|\s)(?:\S*:)*h-\d/;
const FIXED_W = /(?:^|\s)(?:\S*:)*w-\d/;

/** True when the class text carries a marker that makes its border a control, a picture or an overlay. */
function isControlOrPicture(classes: string): boolean {
  if (CONTROL_MARKERS.some((re) => re.test(classes))) return true;
  return FIXED_H.test(classes) && FIXED_W.test(classes);
}

/** An inline colour on the element: a swatch of a colour the user chose, which has to keep its own edge (S4). */
const INLINE_COLOUR = /\bstyle=\{\{[^}]*\b(?:color|backgroundColor|background)\b/;

/** True when the element is a control, a picture, a swatch or an overlay by its tag. */
function isControlTag(tag: string): boolean {
  const name = /^<([A-Za-z][\w.]*)/.exec(tag)?.[1] ?? '';
  return CONTROL_TAGS.has(name) || OVERLAY_TAG_PREFIXES.some((p) => name.startsWith(p)) || INLINE_COLOUR.test(tag);
}

/** App-tier (`rounded-app`, `text-app-*`) and brand (`border-rebar-*`) palettes belong to other tiers (L8). */
const OTHER_PALETTE = /(?:^|\s)(?:\S*:)*(?:rounded-app|[a-z]+-app-|[a-z]+-rebar-)/;

/** 1-based line number for a source index. */
function lineAt(src: string, idx: number): number {
  let line = 1;
  for (let i = 0; i < idx && i < src.length; i++) if (src[i] === '\n') line++;
  return line;
}

/**
 * The opening JSX tag that encloses `idx`: from the nearest preceding `<` to the first `>` at brace-depth 0. Same helper
 * as design-consistency.test.ts, so `=>` inside an attribute expression does not end the tag early.
 */
function enclosingTag(src: string, idx: number): string {
  let start = idx;
  while (start > 0 && src[start] !== '<') start--;
  let depth = 0;
  let end = idx;
  for (let i = idx; i < src.length; i++) {
    const c = src[i];
    if (c === '{') depth++;
    else if (c === '}') depth--;
    else if (c === '>' && depth <= 0) {
      end = i;
      break;
    }
    end = i;
  }
  return src.slice(start, end + 1);
}

/** Blank comments in place (newlines kept, so line numbers hold). `://` in a URL is not a comment. */
function stripComments(src: string): string {
  const blank = (m: string) => m.replace(/[^\n]/g, ' ');
  return src
    .replace(/\/\*[\s\S]*?\*\//g, blank)
    .replace(/(^|[^:\\])\/\/[^\n]*/g, (m, pre: string) => pre + blank(m.slice(pre.length)));
}

const STRING_LITERAL = /"([^"\n]*)"|'([^'\n]*)'|`([^`]*)`/g;

/** The text of one string literal match. */
function literalText(m: RegExpMatchArray): string {
  return m[1] ?? m[2] ?? m[3] ?? '';
}

/** Index of the quote that closes the string literal opened at `i` (or the line end for '/" strings). */
function skipQuoted(src: string, i: number): number {
  const q = src[i];
  for (let j = i + 1; j < src.length; j++) {
    if (src[j] === '\\') {
      j++;
      continue;
    }
    if (src[j] === q) return j;
    if (q !== '`' && src[j] === '\n') return j;
  }
  return src.length;
}

/** Index just past the bracket that closes the `(` or `{` at `open`, skipping quoted text. */
function closeIndex(src: string, open: number): number {
  const opener = src[open];
  const closer = opener === '(' ? ')' : '}';
  let depth = 0;
  for (let i = open; i < src.length; i++) {
    const c = src[i];
    if (c === '"' || c === "'" || c === '`') {
      i = skipQuoted(src, i);
    } else if (c === opener) {
      depth++;
    } else if (c === closer) {
      depth--;
      if (depth === 0) return i + 1;
    }
  }
  return src.length;
}

interface Span {
  start: number;
  end: number;
}

/**
 * The class contexts of one file: each `className` attribute value (a quoted value or a `{…}` expression) and each
 * `cn(` / `clsx(` / `cva(` call, as a balanced span. A context nested in an earlier one is part of it.
 */
const CONTEXT_OPEN = /\bclassName\s*=\s*(?=["{])|\b(?:cn|clsx|cva)\s*\(/g;

function classContexts(code: string): Span[] {
  const spans: Span[] = [];
  let covered = 0;
  for (const m of code.matchAll(CONTEXT_OPEN)) {
    const start = m.index ?? 0;
    if (start < covered) continue;
    const head = m[0];
    let end: number;
    if (head.endsWith('(')) {
      end = closeIndex(code, start + head.length - 1);
    } else {
      const at = start + head.length;
      if (code[at] === '{') {
        end = closeIndex(code, at);
      } else {
        const close = code.indexOf('"', at + 1);
        end = close < 0 ? code.length : close + 1;
      }
    }
    spans.push({ start, end });
    covered = end;
  }
  return spans;
}

/** Every string literal inside a span, joined: the class text the span composes. */
function classTextOf(code: string, span: Span): string {
  const parts: string[] = [];
  for (const m of code.slice(span.start, span.end).matchAll(STRING_LITERAL)) parts.push(literalText(m));
  return parts.join(' ');
}

/**
 * The site-tier scanner, a pure function of one file's source. `file` is only used to label the violations. Exported so
 * the gate's own rules are unit-tested on inline snippets.
 */
export function scanPageGutter(src: string, file: string): GutterViolation[] {
  // Every box this gate fails carries the class itself.
  if (!src.includes('rounded-site')) return [];
  const code = stripComments(src);
  const spans = classContexts(code);
  const out: GutterViolation[] = [];

  const check = (text: string, at: number, raw = '') => {
    if (OTHER_PALETTE.test(text)) return;
    if (!ROUNDED_SITE.test(text) || !HORIZONTAL_PAD.test(text)) return;
    if (VISIBLE_SURFACE.some((re) => re.test(text))) return;
    // A class picked from a lookup table (`BAND[i]`, `TONE[kind]`) may carry the fill, which a string scan cannot read.
    if (LOOKUP_CLASS.test(raw)) return;
    if (isControlOrPicture(text) || isControlTag(enclosingTag(code, at))) return;
    out.push({
      file,
      line: lineAt(code, at),
      kind: 'ghost-box',
      detail:
        'rounded-site with horizontal padding and no fill, ring, shadow or border: drop the padding (and the radius)',
    });
  };

  for (const span of spans) check(classTextOf(code, span), span.start, code.slice(span.start, span.end));
  // String literals outside any class context (a `const` holding classes, say) are checked on their own.
  for (const m of code.matchAll(STRING_LITERAL)) {
    const idx = m.index ?? 0;
    if (spans.some((s) => idx >= s.start && idx < s.end)) continue;
    check(literalText(m), idx);
  }

  return out.sort((a, b) => a.line - b.line);
}

/** Recursively collect production `.tsx` sources (skip generated + test files). */
function collectTsx(dir: string, out: string[] = []): string[] {
  let entries;
  try {
    entries = readdirSync(join(ROOT, dir), { withFileTypes: true });
  } catch {
    return out;
  }
  for (const entry of entries) {
    const rel = join(dir, entry.name);
    if (entry.isDirectory()) {
      if (entry.name === 'node_modules' || entry.name === '__tests__') continue;
      collectTsx(rel, out);
    } else if (entry.name.endsWith('.tsx') && !entry.name.endsWith('.test.tsx') && entry.name !== 'routeTree.gen.ts') {
      out.push(rel);
    }
  }
  return out;
}

const SITE_FILES = SCAN_DIRS.flatMap((d) => collectTsx(d)).filter(isSiteTier);

/** A whole-tier scan reads and scans every site file, so it runs once per test file, not once per test. */
let scanCache: Map<string, GutterViolation[]> | undefined;

/** Violations by file, for the whole site tier. */
function scanAll(): Map<string, GutterViolation[]> {
  if (scanCache) return scanCache;
  const byFile = new Map<string, GutterViolation[]>();
  for (const file of SITE_FILES) {
    const v = scanPageGutter(readFileSync(join(ROOT, file), 'utf8'), file);
    if (v.length) byFile.set(file, v);
  }
  scanCache = byFile;
  return byFile;
}

/** The first whole-tier scan is slow on a shared CI runner (the default 5 s timed out there). */
const SCAN_TIMEOUT_MS = 60_000;

describe('scanPageGutter (the scanner itself)', () => {
  it('does not flag a bordered group box, a card role or a ui/card import (Steel R3, retired 2026-12-06)', () => {
    expect(scanPageGutter('<div className="border rounded-site p-4">x</div>', 'x.tsx')).toEqual([]);
    expect(scanPageGutter('const x = cn("border p-4", "rounded-site");', 'x.tsx')).toEqual([]);
    expect(scanPageGutter('<div className="surface-card p-4" />', 'x.tsx')).toEqual([]);
    expect(scanPageGutter("import { Card } from '@/components/ui/card';", 'x.tsx')).toEqual([]);
  });

  it('flags a ghost box: rounded-site with horizontal padding and nothing visible', () => {
    expect(scanPageGutter('<div className="rounded-site p-5" />', 'x.tsx').map((v) => v.kind)).toEqual(['ghost-box']);
    expect(scanPageGutter('<div className="rounded-site px-4 py-3" />', 'x.tsx')).toHaveLength(1);
    expect(scanPageGutter('<div className={cn("space-y-3", "rounded-site ps-4")} />', 'x.tsx')).toHaveLength(1);
  });

  it('does not flag vertical padding, a fill, a ring, an overlay or a control', () => {
    expect(scanPageGutter('<div className="rounded-site py-3" />', 'x.tsx')).toEqual([]);
    expect(scanPageGutter('<div className="rounded-site px-4 bg-site-bg-subtle" />', 'x.tsx')).toEqual([]);
    expect(scanPageGutter('<div className="rounded-site px-4 hover:bg-site-bg-subtle" />', 'x.tsx')).toEqual([]);
    expect(scanPageGutter('<div className="rounded-site p-4 ring-1 ring-site-accent" />', 'x.tsx')).toEqual([]);
    expect(scanPageGutter('<div className="surface-overlay rounded-site p-4" />', 'x.tsx')).toEqual([]);
    expect(scanPageGutter('<Button className="rounded-site px-4" />', 'x.tsx')).toEqual([]);
    expect(scanPageGutter('<div className="rounded-app p-4" />', 'x.tsx')).toEqual([]);
  });
  it('does not flag a class picked from a lookup table, which may carry the fill', () => {
    expect(scanPageGutter("<div className={cn('rounded-site px-4 py-3', BAND[i % 4])} />", 'x.tsx')).toEqual([]);
    expect(scanPageGutter("<div className={cn('rounded-site px-4 py-3', band[i % 4])} />", 'x.tsx')).toHaveLength(1);
  });
});

describe('the page gutter on the site tier', () => {
  it('scans a non-trivial set of site-tier sources', () => {
    expect(SITE_FILES.length).toBeGreaterThan(200);
    expect(SITE_FILES).toContain(join('components', 'feed', 'PageLayout.tsx'));
  });

  it(
    'no site-tier file has a ghost box',
    () => {
      const offenders: string[] = [];
      for (const [file, violations] of scanAll()) {
        for (const v of violations) {
          offenders.push(`${file}:${v.line} ${v.kind}: ${v.detail}. ${POINTER}`);
        }
      }
      expect(offenders, offenders.join('\n')).toEqual([]);
    },
    SCAN_TIMEOUT_MS,
  );
});

