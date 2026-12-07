import { describe, it, expect } from 'vitest';
import { readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import * as ts from './ts-ast';
import { isSiteTier } from '../../eslint-local-rules/design-scope.js';

/**
 * No hand-rolled UI on the site tier (owner, 2026-12-02: "not allow handrolled or independent UI elements, since we
 * force this design scheme").
 *
 * The site's controls come from `components/ui/`. A page that writes its own `<button>`, `<input>`, `<select>` or
 * `<textarea>`, or boxes content with a hand-written `bg-site-surface border rounded-site` stack, is a second copy of a
 * primitive: it drifts (a text button nobody can tell is clickable, a field with a different focus ring) and every
 * theme and accessibility fix has to be made twice.
 *
 *   hand-rolled           use instead
 *   <button>              <Button> (variant default | primary | ghost | danger), <IconButton> for an icon only
 *   <input>               <Input>, <SearchField>, <Switch>, <Slider>
 *   <select>              <Select>
 *   <textarea>            <Textarea>
 *   bg-site-surface box   a divider from `components/ui/rules.tsx` (`Section`, `Notice`, `Cells`), a
 *                         `.surface-field` / `.surface-overlay` role, or a panel built once in `components/ui/`
 *                         (a site page may box content; it may not hand-write the box: docs/design-language.md §0.3)
 *
 * Files under `components/ui/` are the primitives themselves and are exempt, and so are full-screen games and apps
 * (`isSiteTier`, which keeps them on their own `--app-*` theme).
 *
 * Existing violations live in `ui-handrolled-baseline.json`, per file and per kind. The baseline only shrinks:
 *  - a file with MORE than its baseline (or any, if it is not listed) fails: use the primitive;
 *  - a file with FEWER than its baseline fails until the entry is lowered, so a fixed file can never regress.
 *    `UI_BASELINE_UPDATE=1 pnpm test lib/__tests__/ui-handrolled-ratchet.test.ts` lowers entries (it never raises one);
 *    `UI_BASELINE_UPDATE=init` re-seeds from the tree and is for widening the rule, never for hiding a new violation.
 *
 * A genuinely primitive-less element (a contenteditable surface, a drag handle, a file drop zone) is allowed by a
 * comment on the same line or the two before it: `ui-handrolled-ok: <why, at least ten characters>`. A reviewer weighs
 * the reason; a bare marker does not count.
 */
const ROOTS = ['app/routes', 'components', 'features'];
const KINDS = ['button', 'input', 'select', 'textarea', 'box'] as const;
type Kind = (typeof KINDS)[number];
type Counts = Partial<Record<Kind, number>>;

const root = join(__dirname, '..', '..');
const BASELINE_PATH = join(__dirname, 'ui-handrolled-baseline.json');

const PRIMITIVE_FOR: Record<Kind, string> = {
  button: '<Button> / <IconButton> from components/ui',
  input: '<Input> / <SearchField> / <Switch> from components/ui',
  select: '<Select> from components/ui',
  textarea: '<Textarea> from components/ui',
  box: 'a divider (components/ui/rules.tsx), a .surface-field / .surface-overlay role, or a panel built once in components/ui/',
};

function sources(dir: string): string[] {
  const out: string[] = [];
  for (const entry of readdirSync(join(root, dir), { withFileTypes: true })) {
    const path = `${dir}/${entry.name}`;
    if (entry.isDirectory()) {
      if (entry.name !== 'node_modules' && entry.name !== '__tests__') out.push(...sources(path));
    } else if (path.endsWith('.tsx') && !path.endsWith('.test.tsx')) {
      out.push(path);
    }
  }
  return out;
}

/** Site-tier files this gate holds to the rule. `components/ui/` holds the primitives. */
export function governedFiles(): string[] {
  return ROOTS.flatMap(sources).filter((p) => isSiteTier(p) && !p.startsWith('components/ui/'));
}

const QUICK = /<(button|input|select|textarea)\b|bg-site-surface/;
const OK_MARKER = /ui-handrolled-ok:\s*(\S[^\n*]{9,})/;

function staticAttr(attrs: ts.JsxAttributes, name: string): string | null {
  for (const prop of attrs.properties) {
    if (ts.isJsxAttribute(prop) && ts.isIdentifier(prop.name) && prop.name.text === name) {
      const init = prop.initializer;
      if (init && ts.isStringLiteral(init)) return init.text;
      return null;
    }
  }
  return null;
}

function classText(attrs: ts.JsxAttributes, source: string): string {
  for (const prop of attrs.properties) {
    if (ts.isJsxAttribute(prop) && ts.isIdentifier(prop.name) && prop.name.text === 'className' && prop.initializer) {
      return source.slice(prop.initializer.getStart(), prop.initializer.end);
    }
  }
  return '';
}

/** A hand-written card: the surface fill, a border and a site radius on one element's class list. */
function isBoxedSurface(cls: string): boolean {
  return (
    /(^|[\s"'`{])bg-site-surface(?![\w-])/.test(cls) &&
    /(^|[\s"'`{])border(?![\w-])|border-site-border/.test(cls) &&
    /rounded-site(?![\w-])/.test(cls)
  );
}

function hasOk(lines: string[], line0: number): boolean {
  for (let i = Math.max(0, line0 - 2); i <= line0; i++) if (OK_MARKER.test(lines[i] ?? '')) return true;
  return false;
}

export interface Hit {
  kind: Kind;
  line: number;
}

/** The hand-rolled elements in one file that carry no `ui-handrolled-ok` reason. */
export function handRolled(path: string, text: string): Hit[] {
  if (!QUICK.test(text)) return [];
  const file = ts.createSourceFile(path, text, ts.ScriptTarget.Latest, true, ts.ScriptKind.TSX);
  const lines = text.split('\n');
  const hits: Hit[] = [];
  const visit = (node: ts.Node): void => {
    const el = ts.isJsxOpeningElement(node) || ts.isJsxSelfClosingElement(node) ? node : null;
    if (el && ts.isIdentifier(el.tagName)) {
      const tag = el.tagName.text;
      const line0 = file.getLineAndCharacterOfPosition(el.getStart()).line;
      const found: Kind[] = [];
      if (tag === 'button' || tag === 'select' || tag === 'textarea') found.push(tag);
      else if (tag === 'input') {
        const type = staticAttr(el.attributes, 'type');
        // hidden and file inputs have no visual to standardise; every other input has a primitive
        if (type !== 'hidden' && type !== 'file') found.push('input');
      }
      if (isBoxedSurface(classText(el.attributes, text))) found.push('box');
      if (found.length && !hasOk(lines, line0)) for (const kind of found) hits.push({ kind, line: line0 + 1 });
    }
    ts.forEachChild(node, visit);
  };
  visit(file);
  return hits;
}

function count(hits: Hit[]): Counts {
  const out: Counts = {};
  for (const h of hits) out[h.kind] = (out[h.kind] ?? 0) + 1;
  return out;
}

function readBaseline(): Record<string, Counts> {
  return JSON.parse(readFileSync(BASELINE_PATH, 'utf8')) as Record<string, Counts>;
}

describe('no hand-rolled UI on the site tier', () => {
  const baseline = readBaseline();
  const update = process.env.UI_BASELINE_UPDATE === '1';
  const init = process.env.UI_BASELINE_UPDATE === 'init';
  const current = new Map<string, { counts: Counts; hits: Hit[] }>();
  for (const path of governedFiles()) {
    const hits = handRolled(path, readFileSync(join(root, path), 'utf8'));
    if (hits.length) current.set(path, { counts: count(hits), hits });
  }

  if (init) {
    // One-time seed (and the way to re-seed after a deliberate widening of the rule): record today's counts.
    it('seeds the baseline from the current tree', () => {
      const seeded: Record<string, Counts> = {};
      for (const [path, { counts }] of [...current].sort(([a], [b]) => a.localeCompare(b))) seeded[path] = counts;
      writeFileSync(BASELINE_PATH, `${JSON.stringify(seeded, null, 2)}\n`);
    });
    return;
  }

  if (update) {
    it('lowers the baseline (never raises it)', () => {
      const next: Record<string, Counts> = {};
      for (const [path, base] of Object.entries(baseline)) {
        const now = current.get(path)?.counts ?? {};
        const kept: Counts = {};
        for (const kind of KINDS) {
          const v = Math.min(base[kind] ?? 0, now[kind] ?? 0);
          if (v > 0) kept[kind] = v;
        }
        if (Object.keys(kept).length) next[path] = kept;
      }
      writeFileSync(BASELINE_PATH, `${JSON.stringify(next, null, 2)}\n`);
    });
    return;
  }

  it('adds no hand-rolled button, field or boxed surface', () => {
    const problems: string[] = [];
    for (const [path, { counts, hits }] of current) {
      for (const kind of KINDS) {
        const now = counts[kind] ?? 0;
        const allowed = baseline[path]?.[kind] ?? 0;
        if (now > allowed) {
          const lines = hits.filter((h) => h.kind === kind).map((h) => h.line);
          problems.push(
            `${path}: ${now} hand-rolled ${kind} (baseline ${allowed}) at line ${lines.join(', ')}. Use ${PRIMITIVE_FOR[kind]}.`,
          );
        }
      }
    }
    expect(
      problems,
      `${problems.join('\n')}\n\nThe site tier uses the shared primitives (docs/design-language.md §0.3). If no primitive can do the job, extend the primitive; for a true exception add a comment "ui-handrolled-ok: <reason>" on or just above the element.`,
    ).toEqual([]);
  });

  it('keeps the baseline honest: a fixed file must have its entry lowered', () => {
    const stale: string[] = [];
    for (const [path, base] of Object.entries(baseline)) {
      for (const kind of KINDS) {
        const was = base[kind] ?? 0;
        const now = current.get(path)?.counts[kind] ?? 0;
        if (was > now) stale.push(`${path}: ${kind} ${was} -> ${now}`);
      }
    }
    expect(
      stale,
      `These files improved; lower their baseline entries (UI_BASELINE_UPDATE=1 pnpm test lib/__tests__/ui-handrolled-ratchet.test.ts):\n${stale.join('\n')}`,
    ).toEqual([]);
  });

  it('only lists files that exist and are governed', () => {
    const governed = new Set(governedFiles());
    const missing = Object.keys(baseline).filter((p) => !governed.has(p));
    expect(missing, `Baseline entries for files that are gone or exempt: ${missing.join(', ')}`).toEqual([]);
  });
});
