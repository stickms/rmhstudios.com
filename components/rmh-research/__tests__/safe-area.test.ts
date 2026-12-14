import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';

/**
 * RMH Research on an iPhone: the running head pads the top safe inset, so anything sticky under it, scrolled to beneath
 * it or timed against it clears `--rr-top` (bar plus inset), never `--rr-bar-h` alone. Anything pinned to the foot of the
 * viewport follows Safari's toolbar with `var(--vv-follow, 0px)` (app/globals.css) and pads the bottom safe inset, and the
 * side padding is never less than the landscape notch's inset.
 */
const DIR = join(__dirname, '..');
const sheets = [
  ...readdirSync(DIR).filter((f) => f.endsWith('.css')),
  ...readdirSync(join(DIR, 'pages'))
    .filter((f) => f.endsWith('.css'))
    .map((f) => `pages/${f}`),
].filter((f) => f !== 'legacy.css');
const read = (f: string) => readFileSync(join(DIR, f), 'utf8').replace(/\/\*[\s\S]*?\*\//g, '');

/** Each `selector { … }` block with no nested block inside it. */
const blocks = (css: string) => [...css.matchAll(/([^{}]+)\{([^{}]*)\}/g)].map((m) => ({ sel: m[1].trim(), body: m[2] }));

describe('RMH Research safe areas', () => {
  it('measures what sits under the head from --rr-top, which counts the top safe inset', () => {
    const root = read('rmh-research.css');
    expect(root).toMatch(/--rr-top:\s*calc\(var\(--rr-bar-h\) \+ env\(safe-area-inset-top, 0px\)\)/);
    for (const f of sheets) {
      for (const { sel, body } of blocks(read(f))) {
        if (!body.includes('var(--rr-bar-h)')) continue;
        // only the bar's own row and the token that adds the inset may read the bare bar height
        expect(sel === '.rr .rr-bar-in' || body.includes('--rr-top:'), `${f}: ${sel}`).toBe(true);
      }
    }
  });

  it('pins nothing to the foot without following the toolbar and clearing the home indicator', () => {
    const pinned: string[] = [];
    for (const f of sheets) {
      for (const { sel, body } of blocks(read(f))) {
        if (!/position:\s*fixed/.test(body)) continue;
        const foot = /(^|[;\s])bottom:|inset-block:\s*auto\s|inset-block-end:/.test(body);
        if (!foot) continue;
        pinned.push(sel);
        expect(body, `${f}: ${sel}`).toContain('var(--vv-follow, 0px)');
        expect(body, `${f}: ${sel}`).toContain('env(safe-area-inset-bottom');
      }
    }
    // the phone dock, the Index sheet, the toast and the r-index readout bar
    expect(pinned.length).toBeGreaterThanOrEqual(4);
  });

  it('keeps the side padding clear of the notch in landscape', () => {
    expect(read('rmh-research.css')).toMatch(
      /--rr-pad:\s*max\([^;]*env\(safe-area-inset-left, 0px\), env\(safe-area-inset-right, 0px\)\)/,
    );
  });
});
