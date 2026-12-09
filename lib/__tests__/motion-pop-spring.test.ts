/** Floating surfaces must retarget on interruption and finish before unmount. */
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { POP_COLLAPSE_MS } from '@/lib/motion';
import { readCss } from './css-source';
const CSS = readCss(join(__dirname, '../../app/globals.css'));
const DIALOG = readFileSync(join(__dirname, '../../components/ui/dialog.css'), 'utf8');

describe('reversible floating surfaces', () => {
  it('fades, never slides, and never replaces positioning transforms', () => {
    const start = CSS.indexOf('/* Transitions retarget');
    const end = CSS.indexOf('@keyframes motion-presence', start);
    const rules = CSS.slice(start, end).replace(/\/\*[\s\S]*?\*\//g, '');
    expect(rules).toContain('transition:');
    expect(rules).toContain('@starting-style');
    // A pop surface may unfold by the individual `scale` property (it composes with a positioning transform); no
    // `transform`, `translate`, `rotate` or `clip-path` here, which would replace or fight one.
    expect(rules).not.toMatch(/transform:|translate:|rotate:|clip-path:/);
    expect(rules).not.toMatch(/(?<![\w-])scale:\s*0\.[0-8]/);
  });
  it('opens a pop surface in M1 and holds it still under Still', () => {
    expect(CSS).toMatch(/\[data-motion='pop'\]:not\(\[data-state='closed'\]\) \{[^}]*opacity var\(--m1\)/);
    expect(CSS).toMatch(
      /html\[data-jelly-motion='still'\] \[data-motion='pop'\]:not\(\[data-state='closed'\]\) \{\s*transition: none;/,
    );
  });
  it('lets Radix Presence wait for the transition without animating a second property', () => {
    expect(CSS).toMatch(/animation: motion-presence var\(--motion-collapse\)/);
    expect(CSS).toMatch(/@keyframes motion-presence\s*\{\s*from\s*\{\s*visibility: visible/);
    expect(DIALOG).toContain('animation: ui-dialog-presence var(--motion-out)');
  });
  it('keeps the React exit lifetime equal to the CSS close duration', () => {
    const collapse = /--motion-collapse:\s*([\d.]+)s/.exec(CSS);
    expect(collapse).not.toBeNull();
    expect(Math.round(Number(collapse![1]) * 1000)).toBe(POP_COLLAPSE_MS);
    expect(POP_COLLAPSE_MS).toBe(160);
  });
  it('dialogs open and close by opacity alone, with the scrim fading alongside (M5)', () => {
    expect(DIALOG).toContain('@starting-style');
    expect(DIALOG).not.toMatch(/scale:|transform:|translateY|rotate/);
  });
  it('under Still a dialog, its scrim, a sheet and a menu appear and go at once', () => {
    const rule = /html\[data-jelly-motion='still'\]\s*:is\(([^)]*(?:\([^)]*\)[^)]*)*)\)\s*\{\s*transition: none;\s*animation: none;\s*\}/.exec(CSS);
    expect(rule).not.toBeNull();
    for (const sel of [
      // Every dialog and sheet slot (overlay and content), and every [data-motion] value (pop, rise, fade).
      "[data-slot^='dialog-']",
      "[data-slot^='sheet-']",
      '[data-motion]',
      '.glass-scrim',
      '.surface-overlay',
      '.anchored-menu',
    ]) {
      expect(rule![1]).toContain(sel);
    }
    // The menu's own presence timer stands down too, so the closed menu leaves in the same render.
    const presence = readFileSync(join(__dirname, '../../hooks/usePopPresence.ts'), 'utf8');
    expect(presence).toMatch(/if \(reduced \|\| motionStill\(\)\) \{\s*setGone\(true\);/);
  });
});
