/**
 * The frame every shared card is drawn in (`../chrome.server`). Its palette is a hand copy of the Day tokens, and its
 * type is sized by an estimate over a renderer that never clips, so these hold the copy equal and the words inside.
 */
import { readFileSync } from 'node:fs';
import sharp from 'sharp';
import { describe, expect, it, vi } from 'vitest';
import * as shared from '../shared.server';

vi.mock('@/lib/cached.server', () => ({
  cached: (_k: string, _t: number, loader: () => Promise<unknown>) => loader(),
}));

import { fitText, linesOf } from '../chrome.server';
import { renderPageCard } from '../page-card.server';

const css = readFileSync('app/globals/tokens-themes.css', 'utf8');
const day = css.slice(css.indexOf('--site-bg: '));
const token = (name: string) => day.match(new RegExp(`--site-${name}: (#[0-9a-f]{6});`))?.[1];

describe('the shared card frame', () => {
  it('is drawn in the Day tokens of the site', () => {
    expect({
      bg: shared.CANVAS,
      surface: shared.SURFACE,
      'bg-subtle': shared.WELL,
      border: shared.HAIRLINE,
      text: shared.INK,
      'text-muted': shared.MUTED,
      accent: shared.ACCENT,
      'accent-fg': shared.ACCENT_FG,
      success: shared.SUCCESS,
      danger: shared.DANGER,
    }).toEqual(
      Object.fromEntries(
        ['bg', 'surface', 'bg-subtle', 'border', 'text', 'text-muted', 'accent', 'accent-fg', 'success', 'danger'].map(
          (name) => [name, token(name)],
        ),
      ),
    );
  });

  it('counts wide scripts and unbreakable words when it sizes type', () => {
    expect(linesOf('書'.repeat(16), 400, 60)).toBeGreaterThan(linesOf('Books and papers', 400, 60));
    expect(linesOf('Counterstrikeoffensive', 400, 60)).toBe(Infinity);
    expect(fitText('Counterstrikeoffensive', { width: 400, height: 400, steps: [60, 40, 30] })).toBe(30);
  });

  it('keeps a title and a supporting line that are far too long inside the panel', async () => {
    const png = await renderPageCard({
      cacheKey: 'frame-test',
      eyebrow: 'Test',
      title: 'Приключения и открытия '.repeat(5),
      subtitle: 'A long supporting line that goes on well past the room the panel has for it. '.repeat(4),
      lead: 'Lead',
      byline: { name: 'Ada', handle: 'ada' },
    });
    const { data, info } = await sharp(png).removeAlpha().raw().toBuffer({ resolveWithObject: true });
    const isInk = (x: number, y: number) => {
      const i = (y * info.width + x) * info.channels;
      return data[i]! < 60 && data[i + 1]! < 60 && data[i + 2]! < 60;
    };
    // The strip between the brand row and the panel, and the one between the panel and the footer.
    const stray = [82, 88, 94, 516, 522, 528].filter((y) =>
      Array.from({ length: info.width }, (_, x) => x).some((x) => isInk(x, y)),
    );
    expect(stray).toEqual([]);
  });
});
