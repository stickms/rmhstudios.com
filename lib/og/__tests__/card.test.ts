/**
 * The one card renderer (`lib/og/card.server.ts`). A card that comes out wrong has no error, only a wrong picture, so
 * these read the pixels: the layout is border-box, `scale` draws the same layout larger, a picture and an emoji are
 * drawn, and nothing in a tree can make the server fetch.
 */
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { createElement as h, type CSSProperties, type ReactNode } from 'react';
import sharp from 'sharp';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { FAVICON_DISC } from '../chrome.server';
import { cardFontFaces } from '../fonts.server';

vi.mock('@/lib/cached.server', () => ({
  cached: (_k: string, _t: number, loader: () => Promise<unknown>) => loader(),
}));

import { renderCard } from '../card.server';

afterEach(() => vi.unstubAllGlobals());

const box = (style: CSSProperties, ...children: ReactNode[]) =>
  h('div', { style: { display: 'flex', ...style } }, ...children);

async function pixels(png: Buffer) {
  const { data, info } = await sharp(png).removeAlpha().raw().toBuffer({ resolveWithObject: true });
  return {
    width: info.width,
    height: info.height,
    at: (x: number, y: number) => [...data.subarray((y * info.width + x) * 3, (y * info.width + x) * 3 + 3)],
  };
}
const RED = [255, 0, 0];
const BLACK = [0, 0, 0];

describe('renderCard', () => {
  const padded = box(
    { width: '100px', height: '100px', padding: '20px', background: '#000' },
    box({ width: '100%', height: '100%', background: '#f00' }),
  );

  it('lays a padded box out border-box, as the cards expect', async () => {
    // The red inner box sits inside the 20px padding of a 100px box: 60px square at (20, 20).
    const image = await pixels(await renderCard(padded, { width: 100, height: 100, fonts: [] }));
    expect([image.at(20, 20), image.at(79, 79)]).toEqual([RED, RED]);
    expect([image.at(19, 19), image.at(80, 80)]).toEqual([BLACK, BLACK]);
  });

  it('draws the same layout larger at a scale', async () => {
    const image = await pixels(await renderCard(padded, { width: 100, height: 100, fonts: [], scale: 2 }));
    expect([image.width, image.height]).toEqual([200, 200]);
    expect([image.at(40, 40), image.at(159, 159)]).toEqual([RED, RED]);
    expect([image.at(39, 39), image.at(160, 160)]).toEqual([BLACK, BLACK]);
  });

  it('expands function components and draws text', async () => {
    const Word = ({ text }: { text: string }) => h('span', { style: { color: '#fff', fontSize: 60 } }, text);
    const card = box({ width: '100%', height: '100%', background: '#000' }, h(Word, { text: 'H' }));
    const fonts = cardFontFaces({ weights: [400] });
    const { channels } = await sharp(await renderCard(card, { width: 80, height: 80, fonts })).stats();
    expect(channels[0]!.max).toBe(255);
  });

  it('never fetches what a tree points at', async () => {
    const fetchMock = vi.fn().mockResolvedValue(new Response('x'));
    vi.stubGlobal('fetch', fetchMock);
    const card = box({ width: '100%', height: '100%', background: '#f00' }, [
      h('img', { key: 1, src: 'http://169.254.169.254/latest', alt: '', width: 10, height: 10 }),
      box({ width: 10, height: 10, backgroundImage: 'url(http://127.0.0.1:1/x.png)' }),
    ]);
    const image = await pixels(await renderCard(card, { width: 40, height: 40, fonts: [] }));
    expect(image.at(35, 35)).toEqual(RED);
    expect(fetchMock).not.toHaveBeenCalled();
  });

  it('draws an emoji as its picture, and still draws the card when there is none', async () => {
    const card = box({ width: '100%', height: '100%', background: '#000', fontSize: 60 }, '😀');
    const options = { width: 80, height: 80, fonts: cardFontFaces({ weights: [400] }) };
    const svg =
      '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 36 36"><rect width="36" height="36" fill="#f00"/></svg>';
    vi.stubGlobal('fetch', vi.fn().mockResolvedValue(new Response(svg)));
    const drawn = await pixels(await renderCard(card, options));
    expect(drawn.at(30, 40)).toEqual(RED);

    vi.stubGlobal('fetch', vi.fn().mockRejectedValue(new Error('offline')));
    const without = await pixels(await renderCard(card, options));
    expect(without.at(30, 40)).not.toEqual(RED);
  });

  it('is the only module that imports the renderer', () => {
    const hits = execFileSync('git', ['grep', '-lE', 'from [\'"](takumi-js|satori|@resvg)', '--', '*.ts', '*.tsx'], {
      encoding: 'utf8',
    });
    expect(hits.trim().split('\n')).toEqual(['lib/og/card.server.ts']);
  });
});

describe('the favicon on a card', () => {
  it('is cropped to its disc', async () => {
    const svg = readFileSync('public/favicon.svg', 'utf8').replace(/viewBox="[^"]*"/, `viewBox="${FAVICON_DISC}"`);
    const { data, info } = await sharp(Buffer.from(svg)).resize(200, 200).ensureAlpha().raw().toBuffer({
      resolveWithObject: true,
    });
    const alpha = (x: number, y: number) => data[(y * info.width + x) * 4 + 3]!;
    // The disc touches all four sides and leaves the corners empty.
    for (const [x, y] of [[100, 1], [100, 198], [1, 100], [198, 100]] as const)
      expect(alpha(x, y), `${x},${y}`).toBe(255);
    for (const [x, y] of [[2, 2], [197, 2], [2, 197], [197, 197]] as const) expect(alpha(x, y), `${x},${y}`).toBe(0);
  });
});
