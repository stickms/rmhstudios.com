// @vitest-environment node
/**
 * The flight rules (redesign plan 3.4): a sheet is turned in the room, and a fixed or sticky layer under a transform
 * no longer means the viewport. The paper's own sheets hold exactly these: the skip link and the confirm dialog (fixed,
 * hidden in flight) and the folded corner (sticky, hidden in flight). The older stylesheets are listed by sprint S8,
 * which deletes them; they are not read here.
 */
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';

const read = (f: string) => readFileSync(join(process.cwd(), 'components/rmh-research', f), 'utf8').replace(/\/\*[\s\S]*?\*\//g, '');

/** Selectors of every rule that sets `position: fixed` or `sticky`. */
function layers(css: string): string[] {
  const out: string[] = [];
  for (const m of css.matchAll(/([^{}]+)\{([^{}]*)\}/g)) {
    if (/position:\s*(fixed|sticky)/.test(m[2])) out.push(m[1].trim().replace(/\s+/g, ' '));
  }
  return out;
}

describe('the paper layers', () => {
  it('has only the skip link and the confirm dialog fixed in paper.css', () => {
    expect(layers(read('paper/paper.css'))).toEqual(['.rr .rr-skip', '.rr .pp-confirm']);
  });

  it('has only the room, its folded corner and the ring labels in room.css', () => {
    const found = layers(read('room.css'));
    expect(found.filter((s) => !/\.room-host|\.rr-paper-tab/.test(s))).toEqual([]);
    expect(found.some((s) => s.includes('.rr-paper-tab'))).toBe(true);
  });

  it('has only the reader tools sticky in the reader stylesheet, hidden in flight', () => {
    const css = read('pages/reader.css');
    expect(layers(css)).toEqual(['.rr .rd-tools']);
    expect(css).toMatch(/\.rr-paper--flying \.rd-tools\s*\{\s*visibility:\s*hidden/);
  });

  it('hides the corner and the head in flight, and the confirm dialog when the sheet is not held', () => {
    const room = read('room.css');
    expect(room).toMatch(/\.rr-paper--flying :is\(\.rr-paper-tab, \.pp-head\)\s*\{\s*visibility:\s*hidden/);
    expect(room).toMatch(/data-room-phase='held'\]\) \.rr-paper :is\([^)]*\.pp-confirm[^)]*\)\s*\{\s*display:\s*none !important/);
  });
});
