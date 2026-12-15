/**
 * Motion follows the site's own setting only (owner, 2026-12-15: "dont use the systems reduced motion setting, only the
 * one in our actual settings page"). The setting is Settings → Motion, written as `html[data-jelly-motion='still']`
 * by the pre-paint script and read with `motionStill()` (lib/appearance/prefs.ts). CSS gates a still path on that
 * attribute; script reads `motionStill()` and watches the attribute.
 *
 * This guard fails when the operating system's preference comes back in the source: a media query, a `matchMedia`
 * read, or a comment that sends a reader to it. It scans the source trees and skips only the files listed below, which
 * name the preference for a reason other than following it.
 */
import { readFileSync, readdirSync, statSync } from 'node:fs';
import { join, relative, sep } from 'node:path';
import { describe, expect, it } from 'vitest';

const ROOT = join(__dirname, '..', '..');
/** Spelled in two halves so this file does not trip its own scan. */
const SYSTEM = ['prefers-reduced', 'motion'].join('-');
const ROOTS = ['app', 'components', 'lib', 'hooks', 'stores', 'features', 'server', 'go-services'];
const EXT = /\.(css|ts|tsx|mjs|cjs|js|go)$/;
const SKIP_DIR = new Set(['node_modules', '.git', 'generated', 'dist', 'build']);

/** Files that may name the preference, and why. */
const ALLOWED = new Map<string, string>([
  // The user-agent tool reports what the browser says about itself; it does not change any motion.
  ['components/toolbox/user-agent/UserAgentTool.tsx', 'reports the browser preference as a fact'],
  // The pre-paint harness stubs matchMedia for every query the pre-paint script might ask.
  ['lib/__tests__/prepaint-harness.ts', 'a matchMedia stub for tests'],
]);

function walk(dir: string, out: string[]): string[] {
  let names: string[];
  try {
    names = readdirSync(dir);
  } catch {
    return out;
  }
  for (const name of names) {
    if (SKIP_DIR.has(name)) continue;
    const full = join(dir, name);
    const st = statSync(full);
    if (st.isDirectory()) walk(full, out);
    else if (EXT.test(name)) out.push(full);
  }
  return out;
}

const SELF = relative(ROOT, __filename).split(sep).join('/');

describe('motion follows the site setting, not the system one', () => {
  it('names no reduced-motion media query outside the allowed files', () => {
    const offenders = ROOTS.flatMap((r) => walk(join(ROOT, r), []))
      .map((f) => relative(ROOT, f).split(sep).join('/'))
      .filter((f) => f !== SELF && !ALLOWED.has(f))
      .filter((f) => readFileSync(join(ROOT, f), 'utf8').includes(SYSTEM));
    expect(offenders, `gate on html[data-jelly-motion='still'] / motionStill() instead`).toEqual([]);
  });

  it('keeps the allow list honest', () => {
    for (const f of ALLOWED.keys()) expect(readFileSync(join(ROOT, f), 'utf8')).toContain(SYSTEM);
  });
});
