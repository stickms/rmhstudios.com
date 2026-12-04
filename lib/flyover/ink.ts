/**
 * Ink (FR-9, P-6): the tokens everything the flyover draws is made of, read from the computed style of `<html>`. Canvas
 * and SVG cannot use `var()`, so the engine reads the resolved values once and again on the bridge's `theme` event; a
 * drawing never holds a literal colour.
 */
import type { Ink } from './types';

const FALLBACK: Ink = {
  text: '#000000',
  muted: '#666666',
  border: '#d4d4d4',
  bg: '#ffffff',
  subtle: '#f4f4f4',
  sans: 'sans-serif',
  mono: 'monospace',
};

/**
 * The font stacks' custom properties are `--font-` plus `sans` or `mono`. The name is built here rather than written whole
 * because the site sheet scans this file (comments too) for Tailwind candidates, and a whole name reads as a utility
 * whose theme variable would then be added to the site-tier CSS (B5: it must stay byte-identical with the flyover off).
 */
const fontVar = (kind: 'sans' | 'mono'): string => `--font-${kind}`;

export function readInk(win: Window, doc: Document): Ink {
  const cs = win.getComputedStyle(doc.documentElement);
  const get = (name: string, fallback: string): string => {
    const v = cs.getPropertyValue(name).trim();
    return v === '' ? fallback : v;
  };
  return {
    text: get('--site-text', FALLBACK.text),
    muted: get('--site-text-muted', FALLBACK.muted),
    border: get('--site-border', FALLBACK.border),
    bg: get('--site-bg', FALLBACK.bg),
    subtle: get('--site-bg-subtle', FALLBACK.subtle),
    sans: get(fontVar('sans'), FALLBACK.sans),
    mono: get(fontVar('mono'), FALLBACK.mono),
  };
}

/** True when two inks differ in any token (a theme change that moved nothing needs no redraw). */
export function inkChanged(a: Ink, b: Ink): boolean {
  return (
    a.text !== b.text ||
    a.muted !== b.muted ||
    a.border !== b.border ||
    a.bg !== b.bg ||
    a.subtle !== b.subtle ||
    a.sans !== b.sans ||
    a.mono !== b.mono
  );
}
