/// <reference types="node" />
/**
 * The standing word's decorative copy (Sprint 16, feature 10): it is hidden from assistive technology, takes its own
 * direction from its text (member text: V-14), is unselectable by its stylesheet, and holds nothing interactive. The copy
 * is described as a tree by `lib/flyover/families/headings.ts` and drawn from it, so the markup is read here as a string
 * (jsdom is not installed).
 */
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { copyMarkup, copyTree, EXTRUDE_LAYERS, piecesOf } from '@/lib/flyover/families/headings';

const INTERACTIVE =
  /<(a|button|input|select|textarea|summary|details|label|form|iframe|audio|video)\b|tabindex|role=|contenteditable|onclick/i;

describe('the standing word copy', () => {
  const samples: Array<[string, string]> = [
    ['Latin', 'Yesterday'],
    ['Arabic', 'اليوم'],
    ['Devanagari', 'आज'],
    ['CJK', '今日のまとめ'],
    ['emoji', 'Launch \u{1F680}\u{1F468}‍\u{1F469}‍\u{1F467}'],
    ['markup as text', '<a href="/x">Today</a> & <button>go</button>'],
  ];

  it.each(samples)('%s: aria-hidden, dir="auto" on the root and on every piece', (_name, text) => {
    const html = copyMarkup(copyTree(piecesOf(text)));
    expect(html.startsWith('<div ')).toBe(true);
    const root = html.slice(0, html.indexOf('>'));
    expect(root).toContain('aria-hidden="true"');
    expect(root).toContain('dir="auto"');
    const pieceCount = piecesOf(text).length;
    const spans = html.match(/<span class="fly-hd-ch" dir="auto">/g) ?? [];
    expect(spans).toHaveLength(pieceCount * (1 + EXTRUDE_LAYERS));
    expect(html).not.toMatch(/<span(?![^>]*dir="auto")/);
  });

  it.each(samples)('%s: never includes an interactive element, a tab stop or a role', (_name, text) => {
    const html = copyMarkup(copyTree(piecesOf(text)));
    expect(html).not.toMatch(INTERACTIVE);
  });

  it('keeps shaped scripts in one piece so they stay joined', () => {
    const html = copyMarkup(copyTree(piecesOf('اليوم')));
    expect(html.match(/اليوم/g)).toHaveLength(1 + EXTRUDE_LAYERS);
  });

  it('the stylesheet makes the copy unselectable and draws the depth as strokes, with no text-shadow or glow', () => {
    const css = readFileSync(join(process.cwd(), 'components/flyover/headings.css'), 'utf8').replace(
      /\/\*[\s\S]*?\*\//g,
      '',
    );
    expect(css).toMatch(/\.fly-hd\s*\{[^}]*user-select:\s*none/);
    expect(css).toMatch(/-webkit-text-stroke:\s*1px\s+var\(--site-text-muted\)/);
    for (const banned of ['text-shadow', 'box-shadow', 'filter', 'gradient', 'mask', 'mix-blend-mode', '@keyframes']) {
      expect(css).not.toContain(banned);
    }
  });
});
