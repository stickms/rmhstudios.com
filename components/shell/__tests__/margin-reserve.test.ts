// @vitest-environment node
/**
 * The margin's lists (Trending, Who to follow) mount a moment after the page; mounting into nothing they pushed "Write
 * a post" and the foot links down 124px. Their space is held from the first frame, at the rows this device last saw.
 */
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { MARGIN_LISTS_KEY, marginListsStep } from '@/lib/prepaint/margin-lists';
import type { PrepaintCtx } from '@/lib/prepaint/types';

const read = (p: string) => readFileSync(join(__dirname, '../../..', p), 'utf8');

function run(stored: string | null) {
  const attrs: Record<string, string> = {};
  vi.stubGlobal('localStorage', { getItem: (k: string) => (k === MARGIN_LISTS_KEY ? stored : null) });
  marginListsStep({ html: { setAttribute: (k: string, v: string) => void (attrs[k] = v) } } as unknown as PrepaintCtx);
  return attrs;
}

afterEach(() => vi.unstubAllGlobals());

describe('margin lists: a reserve of the rows this device last saw, from the first frame', () => {
  it('marks the rows before paint, and nothing for a first visit or a bad value', () => {
    expect(run('1:0')).toEqual({ 'data-margin-tags': '1', 'data-margin-people': '0' });
    expect(run('5:3')).toEqual({ 'data-margin-tags': '5', 'data-margin-people': '3' });
    expect(run(null)).toEqual({});
    expect(run('9:9')).toEqual({});
  });

  it('runs in the pre-paint stack', () => {
    expect(read('lib/prepaint/index.ts')).toMatch(/\{ name: 'margin-lists', run: marginListsStep, discord: false \}/);
  });

  it('shows only the marked rows, and nothing unmarked', () => {
    const css = read('components/shell/site-shell.css');
    expect(css).toMatch(/\.site-margin__reserve \{\s*display: none;/);
    expect(css).toMatch(/html\[data-margin-tags\] \.site-margin__reserve \{\s*display: contents;/);
    for (let n = 1; n < 5; n++)
      expect(css).toContain(`html[data-margin-tags='${n}'] .site-margin__reserve [data-reserve='tags'] li:nth-child(n + ${n + 1})`);
    for (let n = 1; n < 3; n++)
      expect(css).toContain(
        `html[data-margin-people='${n}'] .site-margin__reserve [data-reserve='people'] li:nth-child(n + ${n + 1})`,
      );
  });

  it('is drawn by the server and while the lists load, and the lists remember what they held', () => {
    const column = read('components/shell/MarginColumn.tsx');
    expect(column).toMatch(/<ArrivalSuspense fallback=\{<MarginListsReserve \/>\} wrap=\{false\}>/);
    expect(column).toMatch(/\) : \(\s*<MarginListsReserve \/>\s*\)\)\}/);
    const lists = read('components/shell/MarginLists.tsx');
    expect(lists).toContain('if (!data) return isError ? null : <MarginListsReserve />;');
    expect(lists).toContain('useRememberMarginLists(!!data, tags.length, people.length)');
    // The write lives in the memory module's hook, so this component stays off the useEffect + /api ratchet.
    expect(lists).not.toMatch(/\buseEffect\b/);
    expect(read('components/shell/margin-lists-memory.ts')).toContain('if (ready) rememberMarginLists(tags, people);');
  });
});
