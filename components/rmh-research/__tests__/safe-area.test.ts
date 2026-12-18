import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';

/**
 * RMH Research on an iPhone. There is no bar: a page is a sheet held in the room, so `--rr-bar-h` is 0 and anything
 * sticky, scrolled to the top or timed against it clears `--rr-top` (the top safe inset), never `--rr-bar-h` alone.
 * Anything pinned to the foot of the viewport follows Safari's toolbar with `var(--vv-follow, 0px)` (app/globals.css)
 * and pads the bottom safe inset, and the side padding is never less than the landscape notch's inset.
 *
 * A sheet in flight is under a transform, where `position: fixed` stops meaning the viewport. Every fixed layer a page
 * can draw inside the sheet is therefore named in room.css's rule that removes it unless the sheet is held.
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
  it('measures what sticks at the top from --rr-top, which counts the top safe inset, with no bar height', () => {
    const root = read('rmh-research.css');
    expect(root).toMatch(/--rr-top:\s*calc\(var\(--rr-bar-h\) \+ env\(safe-area-inset-top, 0px\)\)/);
    expect([...root.matchAll(/--rr-bar-h:\s*([^;]+);/g)].map((m) => m[1])).toEqual(['0px']);
    for (const f of sheets) {
      for (const { sel, body } of blocks(read(f))) {
        if (!body.includes('var(--rr-bar-h)')) continue;
        // only the token that adds the inset may read the bare bar height
        expect(body.includes('--rr-top:'), `${f}: ${sel}`).toBe(true);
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
    // the phone dock, the find sheet, the toast and the r-index readout bar
    expect(pinned.length).toBeGreaterThanOrEqual(4);
  });

  it('keeps the side padding clear of the notch in landscape', () => {
    expect(read('rmh-research.css')).toMatch(
      /--rr-pad:\s*max\([^;]*env\(safe-area-inset-left, 0px\), env\(safe-area-inset-right, 0px\)\)/,
    );
  });

  it('removes every fixed layer inside the sheet unless the sheet is held', () => {
    // Outside <main>, so never under the sheet's transform: the skip link, the dock (its slot is hidden instead), the
    // loupe (appended to the root), the room's own slot, and home's canvas and strip (home has no sheet).
    const outside = new Set(['.rr .rr-skip', '.rr .rr-dock', '.rr .rr-fx-lens', '.rr .room-host', '.rr .silo-canvas', ".rr .silo[data-mode='scene'] .silo-page"]);
    const room = read('room.css');
    const rule = blocks(room).filter(({ sel, body }) => sel.startsWith(".rr:not([data-room-phase='held']) .rr-paper ") && /display:\s*none\s*!important/.test(body));
    const covered = rule.map(({ sel }) => sel).join('\n');
    expect(room).toMatch(/\.rr:not\(\[data-room-phase='held'\]\) \.rr-dock-slot\s*\{\s*display:\s*none/);
    const scanned = [
      ...sheets.map((f) => [f, join(DIR, f)] as const),
      ['legacy.css', join(DIR, 'legacy.css')] as const,
      ['silo/silo.css', join(DIR, 'silo/silo.css')] as const,
      ['covid/covid.css', join(DIR, '..', 'covid', 'covid.css')] as const,
    ];
    const fixed: string[] = [];
    for (const [f, path] of scanned) {
      const css = readFileSync(path, 'utf8').replace(/\/\*[\s\S]*?\*\//g, '');
      for (const { sel, body } of blocks(css)) {
        if (!/position:\s*fixed/.test(body)) continue;
        for (const one of sel.split(',').map((x) => x.trim())) {
          if (outside.has(one)) continue;
          fixed.push(one);
          // the rule names the layer by the selector it is fixed under, less the `.rr` scope
          expect(covered, `${f}: ${one} is fixed inside the sheet and room.css does not hide it in flight`).toContain(one.replace(/^\.rr /, ''));
        }
      }
    }
    // the scrim, the find and reader sheets, the toast, the r-index readout and the reader's quote (the leak page's rail and pill went with its rebuild)
    expect(fixed.length).toBeGreaterThanOrEqual(6);
  });
});
