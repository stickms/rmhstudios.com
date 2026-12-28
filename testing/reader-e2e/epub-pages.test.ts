/**
 * The book reader draws each page from a hidden copy of the book. This opens a small EPUB in a real browser and compares
 * the pages the reader draws with what the browser itself shows. A page is a picture, so no other suite can see that it
 * is the wrong one: for eleven days every page of a chapter was drawn as the chapter's first.
 */
import { createServer, type Server } from 'node:http';
import type { AddressInfo } from 'node:net';
import { resolve } from 'node:path';
import { build } from 'esbuild';
import { chromium, type Browser, type Page } from 'playwright';
import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import { launchOptions } from '../../scripts/epic/browser';
import { makeBook } from './book';

const ROOT = resolve(import.meta.dirname, '../..');
const WIDTH = 755;
const HEIGHT = 1180;

interface Shot {
  page: number;
  section: number;
  /** Dark pixels in either picture, and those of them with none within 2px in the other. */
  ink: number;
  astray: number;
  /** The page as drawn, to tell two pages apart. */
  drawn: string;
  middle: number[];
}

let server: Server;
let browser: Browser;
let tab: Page;
const shots: Shot[] = [];

beforeAll(async () => {
  const bundle = await build({
    entryPoints: [resolve(ROOT, 'lib/library/epub-raster.ts')],
    bundle: true,
    format: 'esm',
    write: false,
    alias: { '@': ROOT },
  });
  const files: Record<string, [string, string | Uint8Array]> = {
    '/': [
      'text/html',
      '<!doctype html><body style="margin:0"><script type="module">' +
        'import { EpubRasterStore } from "/raster.js"; window.EpubRasterStore = EpubRasterStore;</script></body>',
    ],
    '/raster.js': ['text/javascript', bundle.outputFiles[0].text],
    '/book.epub': ['application/epub+zip', makeBook()],
  };
  server = createServer((req, res) => {
    const file = files[req.url ?? ''];
    if (!file) return void res.writeHead(404).end();
    res.writeHead(200, { 'content-type': file[0] }).end(file[1]);
  });
  await new Promise<void>((done) => server.listen(0, '127.0.0.1', done));
  browser = await chromium.launch(launchOptions());
  tab = await browser.newPage({ viewport: { width: WIDTH, height: HEIGHT } });
  await tab.goto(`http://127.0.0.1:${(server.address() as AddressInfo).port}/`);

  const pages = await tab.evaluate(async () => {
    const { EpubRasterStore } = window as unknown as { EpubRasterStore: any };
    const data = await (await fetch('/book.epub')).arrayBuffer();
    const { store, numPages } = await EpubRasterStore.open(data, { slug: 'reader-e2e', theme: 'light' });
    const draw = store.snapshot.draw.bind(store.snapshot);
    const w = window as unknown as Record<string, unknown>;
    store.snapshot.draw = async (...args: unknown[]) => (w.drawn = await draw(...args));
    w.store = store;
    return numPages as number;
  });

  for (let n = 1; n <= pages; n += 1) {
    const section = await tab.evaluate(async (page) => {
      const { store } = window as unknown as { store: any };
      await store.rasterize(page);
      Object.assign(store.host.style, { left: '0', zIndex: '9' });
      return store.pages.sectionOf(page).index as number;
    }, n);
    const shown = (await tab.screenshot({ type: 'png' })).toString('base64');
    const compared = await tab.evaluate(
      async ({ shown, width, height }) => {
        const { store, drawn } = window as unknown as { store: any; drawn: HTMLCanvasElement };
        Object.assign(store.host.style, { left: '-10000px', zIndex: '-1' });
        const image = new Image();
        image.src = `data:image/png;base64,${shown}`;
        await image.decode();
        const small = (source: CanvasImageSource) => {
          const canvas = Object.assign(document.createElement('canvas'), { width, height });
          canvas.getContext('2d')!.drawImage(source, 0, 0, width, height);
          return canvas;
        };
        const mine = small(drawn);
        const pixels = [mine, small(image)].map((c) => c.getContext('2d')!.getImageData(0, 0, width, height).data);
        const dark = (d: Uint8ClampedArray, i: number) => d[i * 4] + d[i * 4 + 1] + d[i * 4 + 2] < 480;
        let ink = 0;
        let astray = 0;
        for (const [a, b] of [pixels, [...pixels].reverse()]) {
          for (let y = 2; y < height - 2; y += 1) {
            for (let x = 2; x < width - 2; x += 1) {
              if (!dark(a, y * width + x)) continue;
              ink += 1;
              let near = false;
              for (let dy = -2; dy <= 2 && !near; dy += 1) {
                for (let dx = -2; dx <= 2 && !near; dx += 1) near = dark(b, (y + dy) * width + x + dx);
              }
              if (!near) astray += 1;
            }
          }
        }
        const at = ((height / 2) * width + Math.floor(width / 2)) * 4;
        return { ink, astray, drawn: mine.toDataURL(), middle: [...pixels[0].slice(at, at + 3)] };
      },
      { shown, width: WIDTH, height: HEIGHT },
    );
    shots.push({ page: n, section, ...compared });
  }
}, 60_000);

afterAll(async () => {
  await browser?.close();
  server?.close();
});

describe('the pages the reader draws', () => {
  it('covers every section, and the long ones take several pages', () => {
    const count = [0, 1, 2, 3, 4].map((section) => shots.filter((s) => s.section === section).length);
    expect(count[0]).toBe(1);
    for (const n of count.slice(1)) expect(n).toBeGreaterThan(1);
  });

  it('no two pages are the same picture', () => {
    expect(new Set(shots.map((s) => s.drawn)).size).toBe(shots.length);
  });

  it('each page is what the browser shows for that screen', () => {
    const wrong = shots.filter((s) => s.section > 0 && (s.ink < 500 || s.astray / s.ink > 0.01));
    expect(wrong.map((s) => `page ${s.page}: ${s.astray} of ${s.ink} dark pixels astray`)).toEqual([]);
  });

  it("draws a cover that is a picture inside an SVG", () => {
    expect(shots[0].middle).toEqual([224, 16, 16]);
  });
});
