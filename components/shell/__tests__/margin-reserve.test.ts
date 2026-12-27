// @vitest-environment node
/**
 * The margin's sections (Today, Trending and the rest) mount a moment after the page; mounting into nothing they pushed "Write
 * a post" and the foot links down 124px. Their space is held from the first frame, at the rows this device last saw.
 */
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { MARGIN_IDS, MARGIN_LISTS_KEY, MARGIN_ROWS, marginListsStep } from '@/lib/prepaint/margin-lists';
import type { PrepaintCtx } from '@/lib/prepaint/types';
import { MarginListsReserve } from '../MarginListsReserve';

const read = (p: string) => readFileSync(join(__dirname, '../../..', p), 'utf8');

function run(stored: string | null) {
  const vars: Record<string, string> = {};
  vi.stubGlobal('localStorage', { getItem: (k: string) => (k === MARGIN_LISTS_KEY ? stored : null) });
  const style = { setProperty: (k: string, v: string) => void (vars[k] = v) };
  marginListsStep({ html: { style } } as unknown as PrepaintCtx);
  return vars;
}

afterEach(() => vi.unstubAllGlobals());

describe('margin lists: a reserve of the rows this device last saw, from the first frame', () => {
  it('sets the rows before paint, and nothing for a first visit or a value of another shape', () => {
    expect(run('4:5:3:3:0:1')).toEqual({
      '--margin-today': '4',
      '--margin-tags': '5',
      '--margin-posts': '3',
      '--margin-people': '3',
      '--margin-communities': '0',
      '--margin-library': '1',
    });
    expect(run(null)).toEqual({});
    // What the margin wrote while it had two lists.
    expect(run('5:3')).toEqual({});
    expect(run('9:x:3::;:-1')).toEqual({ '--margin-posts': '3' });
  });

  it('runs in the pre-paint stack', () => {
    expect(read('lib/prepaint/index.ts')).toMatch(/\{ name: 'margin-lists', run: marginListsStep, discord: false \}/);
  });

  it('is as tall as those rows and their title, and nothing at none', () => {
    const css = read('components/shell/site-shell.css');
    expect(css).toMatch(
      /\.site-margin__reserve > \.site-margin__group \{\s*block-size: calc\(min\(var\(--rows\), 1\) \* 52px \+ var\(--rows\) \* var\(--margin-row\)\);\s*overflow: hidden;/,
    );
    const html = renderToStaticMarkup(createElement(MarginListsReserve));
    for (const id of MARGIN_IDS) expect(html).toContain(`--rows:var(--margin-${id}, 0)`);
    expect(html.match(/<li/g)).toHaveLength(MARGIN_IDS.reduce((sum, id) => sum + MARGIN_ROWS[id], 0));
  });

  it('is drawn by the server and while the lists load, and the lists remember what they held', () => {
    const column = read('components/shell/MarginColumn.tsx');
    expect(column).toMatch(/<ArrivalSuspense fallback=\{<MarginListsReserve \/>\} wrap=\{false\}>/);
    expect(column).toMatch(/\) : \(\s*<MarginListsReserve \/>\s*\)\)\s*\)\}/);
    const lists = read('components/shell/MarginLists.tsx');
    expect(lists).toContain('<MarginListsReserve only={EXPLORE_IDS} />');
    expect(lists).toContain('useRememberMarginLists(!!data, {');
    // The write lives in the memory module's hook, so this component stays off the useEffect + /api ratchet.
    expect(lists).not.toMatch(/\buseEffect\b/);
    expect(read('components/shell/margin-lists-memory.ts')).toContain('if (ready) rememberMarginLists(');
  });
});
