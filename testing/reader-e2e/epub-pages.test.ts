/**
 * The book reader draws each page from a hidden copy of the book. This opens a small EPUB in a real browser and compares
 * the pages the reader draws with what the browser itself shows. A page is a picture, so no other suite can see that it
 * is the wrong one: for eleven days every page of a chapter was drawn as the chapter's first.
 */
import { readFileSync } from 'node:fs';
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
/** The same book in a face, size and spacing the reader chose. */
const restyled: Shot[] = [];

beforeAll(async () => {
  const bundle = await build({
    entryPoints: [resolve(ROOT, 'lib/library/epub-raster.ts')],
    bundle: true,
    format: 'esm',
    write: false,
    alias: { '@': ROOT },
    plugins: [
      {
        // The faces a reader can choose are asset addresses, as Vite gives them.
        name: 'url',
        setup(esbuild) {
          esbuild.onResolve({ filter: /\?url$/ }, ({ path }) => ({ path: path.slice(1, -4), namespace: 'url' }));
          esbuild.onLoad({ filter: /./, namespace: 'url' }, ({ path }) => ({
            contents: `export default ${JSON.stringify(path)}`,
          }));
        },
      },
    ],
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
    const url = decodeURI(req.url ?? '');
    if (/^\/app\/fonts\/[\w@/.-]+\.(css|woff2)$/.test(url) && !url.includes('..')) {
      const type = url.endsWith('.css') ? 'text/css' : 'font/woff2';
      return void res.writeHead(200, { 'content-type': type }).end(readFileSync(resolve(ROOT, url.slice(1))));
    }
    const file = files[url];
    if (!file) return void res.writeHead(404).end();
    res.writeHead(200, { 'content-type': file[0] }).end(file[1]);
  });
  await new Promise<void>((done) => server.listen(0, '127.0.0.1', done));
  browser = await chromium.launch(launchOptions());
  tab = await browser.newPage({ viewport: { width: WIDTH, height: HEIGHT } });
  await tab.goto(`http://127.0.0.1:${(server.address() as AddressInfo).port}/`);

  const book = { page: '#ffffff', text: '#1a1a1a', bookColors: true, font: 'book', size: 1, line: 0 };
  restyled.push(...(await shoot({ ...book, font: 'literata', size: 1.3, line: 1.8 })));
  shots.push(...(await shoot(book)));
}, 60_000);

/** Every page as the reader draws it, held against the browser showing the same screen. */
async function shoot(look: { size: number } & Record<string, unknown>): Promise<Shot[]> {
  const shots: Shot[] = [];
  const pages = await tab.evaluate(async (look) => {
    const { EpubRasterStore } = window as unknown as { EpubRasterStore: any };
    const data = await (await fetch('/book.epub')).arrayBuffer();
    const { store, numPages } = await EpubRasterStore.open(data, { slug: 'reader-e2e', look });
    const draw = store.snapshot.draw.bind(store.snapshot);
    const w = window as unknown as Record<string, unknown>;
    store.snapshot.draw = async (...args: unknown[]) => (w.drawn = await draw(...args));
    (w.store as any)?.destroy();
    w.store = store;
    return numPages as number;
  }, look);

  for (let n = 1; n <= pages; n += 1) {
    const section = await tab.evaluate(async (page) => {
      const { store } = window as unknown as { store: any };
      await store.rasterize(page);
      Object.assign(store.host.style, { left: '0', zIndex: '9' });
      return store.pages.sectionOf(page).index as number;
    }, n);
    const shown = (await tab.screenshot({ type: 'png' })).toString('base64');
    const compared = await tab.evaluate(
      async ({ shown, width, height, size }) => {
        const { store, drawn } = window as unknown as { store: any; drawn: HTMLCanvasElement };
        Object.assign(store.host.style, { left: '-10000px', zIndex: '-1' });
        const image = new Image();
        image.src = `data:image/png;base64,${shown}`;
        await image.decode();
        // Larger text is a smaller page drawn larger, so the browser's own is as much smaller.
        const small = (source: CanvasImageSource, scale = 1) => {
          const canvas = Object.assign(document.createElement('canvas'), { width, height });
          canvas.getContext('2d')!.drawImage(source, 0, 0, width * scale, height * scale);
          return canvas;
        };
        const mine = small(drawn);
        const pixels = [mine, small(image, size)].map(
          (c) => c.getContext('2d')!.getImageData(0, 0, width, height).data,
        );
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
      { shown, width: WIDTH, height: HEIGHT, size: look.size },
    );
    shots.push({ page: n, section, ...compared });
  }
  return shots;
}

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
    const wrong = shots.filter((s) => s.section > 0 && (s.ink < 50 || s.astray / s.ink > 0.01));
    expect(wrong.map((s) => `page ${s.page}: ${s.astray} of ${s.ink} dark pixels astray`)).toEqual([]);
  });

  it('nor does a chosen face, size or spacing move a line from where it was counted', () => {
    expect(restyled.length).toBeGreaterThan(shots.length);
    const wrong = restyled.filter((s) => s.section > 0 && (s.ink < 50 || s.astray / s.ink > 0.01));
    expect(wrong.map((s) => `page ${s.page}: ${s.astray} of ${s.ink} dark pixels astray`)).toEqual([]);
    expect(new Set(restyled.map((s) => s.drawn)).size).toBe(restyled.length);
  });

  it('draws a cover that is a picture inside an SVG', () => {
    expect(shots[0].middle).toEqual([224, 16, 16]);
  });

  it('takes other colours at once and larger text on more pages', async () => {
    const found = await tab.evaluate(async () => {
      const { store, EpubRasterStore } = window as unknown as { store: any; EpubRasterStore: any };
      const dark = { page: '#15151a', text: '#d7d7db', bookColors: false, font: 'book', size: 1, line: 0 };
      store.cache.clear();
      await store.recolor(dark);
      await store.rasterize(2);
      const canvas = (window as unknown as { drawn: HTMLCanvasElement }).drawn;
      const { data } = canvas.getContext('2d')!.getImageData(0, 0, canvas.width, canvas.height);
      let paper = 0;
      let bright = 0;
      let sunk = 0;
      for (let i = 0; i < data.length; i += 4) {
        const light = data[i]! + data[i + 1]! + data[i + 2]!;
        if (data[i] === 0x15 && data[i + 1] === 0x15 && data[i + 2] === 0x1a) paper += 1;
        else if (light > 500) bright += 1;
        else if (light < 50) sunk += 1;
      }
      const file = await (await fetch('/book.epub')).arrayBuffer();
      const large = await EpubRasterStore.open(file, { slug: 'reader-e2e', look: { ...dark, size: 1.5 } });
      large.store.destroy();
      return {
        paper: paper / (data.length / 4),
        bright,
        sunk,
        sameLayout: [store.sameLayout(dark), store.sameLayout({ ...dark, line: 1.8 })],
        pages: [store.pages.numPages as number, large.numPages as number],
      };
    });
    expect(found.paper).toBeGreaterThan(0.5);
    expect(found.bright).toBeGreaterThan(500);
    // The book colours this section's heading black.
    expect(found.sunk).toBe(0);
    expect(found.sameLayout).toEqual([true, false]);
    expect(found.pages[1]).toBeGreaterThan(found.pages[0]! * 1.3);
  });
});
