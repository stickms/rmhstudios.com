// @vitest-environment node
import { describe, expect, it } from 'vitest';
import { collectPage, flatScrollTop, linesOf, picturesOf, postParts, readableText, rebaseRows, type Anchor } from '../collect';
import type { WorldBlock, WorldPage } from '../page';

/**
 * Closing the world, or following a link out of it, scrolls the flat page to the camera's place: the inverse of
 * `collectPage`'s `view` (`scrollY + (innerHeight + layerTop) / 2 - colTop`), found again through the block's element.
 */
const el = (name: string) => ({ name }) as unknown as Element;
const a = el('a');
const b = el('b');
const c = el('c');
const anchors: Anchor[] = [
  { y: 0, h: 300, el: a },
  { y: 300, h: 400, el: b },
  { y: 700, h: 200, el: c },
];
const H = 800;

describe('flatScrollTop', () => {
  it('with the page where it was read, is the inverse of view', () => {
    const colTop = 120;
    const topOf = (e: Element) => colTop + anchors.find((x) => x.el === e)!.y;
    for (const row of [400, 500, 850]) {
      const scrollY = flatScrollTop(row, anchors, colTop, H, topOf);
      expect(scrollY + H / 2 - colTop).toBe(row);
    }
  });
  it('follows the block under the camera when the page moved since it was read', () => {
    // A picture above loaded: everything from b down moved 90px.
    const tops = new Map<Element, number>([[a, 120], [b, 510], [c, 910]]);
    expect(flatScrollTop(450, anchors, 120, H, (e) => tops.get(e) ?? null)).toBe(510 + 150 - H / 2);
  });
  it('takes the nearest block above when the camera is between blocks or past the last', () => {
    const tops = new Map<Element, number>([[a, 0], [b, 300], [c, 700]]);
    expect(flatScrollTop(1200, anchors, 0, H, (e) => tops.get(e) ?? null)).toBe(700 + 500 - H / 2);
  });
  it('skips a block whose element left the page, and falls back to the column without any', () => {
    const tops = new Map<Element, number>([[a, 1000]]);
    expect(flatScrollTop(450, anchors, 1000, H, (e) => tops.get(e) ?? null)).toBe(1000 + 450 - H / 2);
    expect(flatScrollTop(450, [], 1000, H, () => null)).toBe(1000 + 450 - H / 2);
  });
  it('never scrolls above the page', () => expect(flatScrollTop(100, [], 0, H, () => null)).toBe(0));
  it('keeps the reader on the same post, at the same part of it, when the window turned and the page was laid again', () => {
    // Portrait to landscape: the column is wider, so every post is shorter and higher up the page. The camera was 3/4 of
    // the way down b (row 600 of 300..700); b is now 200 tall at 260.
    const tops = new Map<Element, number>([[a, 100], [b, 260], [c, 460]]);
    const heights = new Map<Element, number>([[a, 160], [b, 200], [c, 120]]);
    const W = 400;
    const top = flatScrollTop(600, anchors, 100, W, (e) => tops.get(e) ?? null, (e) => heights.get(e) ?? 0);
    expect(top + W / 2).toBe(260 + 150);
    // Without the new heights the old offset (300 px into b) would land past b's end, in c.
    const old = flatScrollTop(600, anchors, 100, W, (e) => tops.get(e) ?? null);
    expect(old + W / 2).toBeGreaterThan(260 + 200);
  });
  it('with the page as it was read, the share is the same place', () => {
    const colTop = 120;
    const topOf = (e: Element) => colTop + anchors.find((x) => x.el === e)!.y;
    const hOf = (e: Element) => anchors.find((x) => x.el === e)!.h;
    for (const row of [400, 500, 850]) expect(flatScrollTop(row, anchors, colTop, H, topOf, hOf) + H / 2 - colTop).toBe(row);
  });
});

/**
 * A little DOM, enough for collect.ts to read real feed markup: elements with attributes and children, the simple
 * selectors it uses (tags, classes, attributes, `:not(...)`, `:scope >`), `innerText` with a block's lines apart, and a
 * box for each element.
 */
type Child = FakeEl | string;
const BLOCK = new Set(['article', 'div', 'p', 'main', 'footer', 'header']);
class FakeEl {
  parentElement: FakeEl | null = null;
  constructor(
    readonly tag: string,
    readonly attrs: Record<string, string>,
    readonly children: Child[],
  ) {
    for (const c of children) if (typeof c !== 'string') c.parentElement = this;
  }
  get textContent(): string {
    return this.children.map((c) => (typeof c === 'string' ? c : c.textContent)).join('');
  }
  get innerText(): string {
    const inner = this.children.map((c) => (typeof c === 'string' ? c : c.innerText)).join('');
    return BLOCK.has(this.tag) ? `\n${inner}\n` : inner;
  }
  get src() {
    return this.attrs.src ?? '';
  }
  get currentSrc() {
    return this.src;
  }
  getAttribute(name: string) {
    return this.attrs[name] ?? null;
  }
  getBoundingClientRect() {
    const [left, top, width, height] = (this.attrs['data-box'] ?? '0 0 0 0').split(' ').map(Number);
    return { left, top, width, height, right: left + width, bottom: top + height };
  }
  private one(sel: string): boolean {
    const re = /^([a-z][a-z0-9]*)|\.([\w-]+)|\[([\w-]+)(?:="([^"]*)")?\]|:not\(([^)]*)\)/g;
    let at = 0;
    for (const m of sel.trim().matchAll(re)) {
      if (m.index !== at) throw new Error(`selector not understood: ${sel}`);
      at += m[0].length;
      const [, tag, cls, attr, value, not] = m;
      if (tag && this.tag !== tag) return false;
      if (cls && !(this.attrs.class ?? '').split(' ').includes(cls)) return false;
      if (attr && (value === undefined ? !(attr in this.attrs) : this.attrs[attr] !== value)) return false;
      if (not !== undefined && this.one(not)) return false;
    }
    if (at !== sel.trim().length) throw new Error(`selector not understood: ${sel}`);
    return true;
  }
  matches(sel: string): boolean {
    return sel.split(',').some((s) => this.one(s));
  }
  closest(sel: string): FakeEl | null {
    return this.matches(sel) ? this : (this.parentElement?.closest(sel) ?? null);
  }
  contains(o: FakeEl): boolean {
    return o === this || (!!o.parentElement && this.contains(o.parentElement));
  }
  private *all(): Generator<FakeEl> {
    for (const c of this.children)
      if (typeof c !== 'string') {
        yield c;
        yield* c.all();
      }
  }
  querySelectorAll(sel: string): FakeEl[] {
    const scoped = /^:scope\s*>\s*(.+)$/.exec(sel);
    if (scoped) return this.children.filter((c): c is FakeEl => typeof c !== 'string' && c.matches(scoped[1]));
    return [...this.all()].filter((e) => e.matches(sel));
  }
  querySelector(sel: string): FakeEl | null {
    return this.querySelectorAll(sel)[0] ?? null;
  }
}
const h = (tag: string, attrs: Record<string, string> = {}, ...children: Child[]) => new FakeEl(tag, attrs, children);
const asEl = (e: FakeEl) => e as unknown as Element;

/** A heart, a repost and a reply as `RMHarkActions` draws them (`FeedAction`: an aria-hidden icon, a hidden label, a count). */
const actions = () =>
  h(
    'div',
    { class: 'feed-actions', 'data-fly': 'key' },
    ...['Like', 'Repost', 'Reply'].map((label, i) =>
      h(
        'button',
        { 'data-slot': 'feed-action', class: 'feed-action' },
        h('svg', { 'aria-hidden': 'true' }),
        h('span', { class: 'sr-only' }, label),
        h('span', { class: 'feed-action__count' }, String(i + 3)),
      ),
    ),
    h('span', { class: 'feed-actions__views t-meta' }, '120 views'),
  );

/** A post as `FeedRow` draws it on "/": the name's line holds only the name, and the handle and time are a line under it. */
function feedRow({ handle = '@ada', time = '2h', text = 'Notes on\nthe engine', photo = true, box = '0 100 600 200' } = {}) {
  return h(
    'article',
    { class: 'spine-item', 'data-feed-post': 'p1', 'data-box': box },
    h(
      'a',
      { href: '/rmhark/p1', class: 'block' },
      h(
        'div',
        { class: 'flex items-center gap-2.5' },
        h('img', { 'data-slot': 'avatar', src: '/u/ada.png', alt: '' }),
        h(
          'div',
          { class: 'min-w-0' },
          h(
            'span',
            { class: 't-body flex items-center gap-1 font-semibold text-site-text' },
            h('bdi', { class: 'truncate', 'data-slot': 'author-name' }, 'Ada Lovelace'),
            h('svg', { 'aria-hidden': 'true' }),
            h('span', { class: 'sr-only' }, 'Verified'),
          ),
          h('span', { class: 't-meta block truncate' }, h('bdi', {}, handle), ' · ', h('time', {}, time)),
        ),
      ),
      h('p', { class: 't-post mt-2 line-clamp-5' }, text),
      h('span', { class: 't-body mt-1 block font-medium underline', 'data-world-skip': '' }, 'Read more'),
      ...(photo ? [h('div', { 'data-fly': 'media' }, h('img', { src: 'https://cdn.example/m/1.jpg', alt: 'A loom' }))] : []),
    ),
    actions(),
  );
}

/** A post as `RMHarkCard` draws it: the name, the handle and the time are `t-meta` spans of one header line. */
function card(attrs: Record<string, string> = {}) {
  return h(
    'article',
    attrs,
    h(
      'div',
      { class: 'flex gap-3' },
      h('span', {}, h('img', { 'data-slot': 'avatar', src: '/u/ada.png' })),
      h(
        'div',
        { class: 'min-w-0 flex-1' },
        h(
          'div',
          { class: 't-body flex items-center gap-2' },
          h(
            'a',
            { href: '/@ada', class: 'flex min-w-0 items-center gap-1.5' },
            h('span', { 'data-slot': 'author-name' }, ' Ada  Lovelace '),
            h('span', { class: 't-meta truncate' }, '@ada'),
          ),
          h('span', { class: 't-meta shrink-0' }, '2h'),
          h('button', { 'aria-label': 'More' }),
        ),
        h('p', { class: 't-post mt-1' }, 'Notes on\nthe engine'),
        actions(),
      ),
    ),
  );
}

const iso = (s: string) => `⁨${s}⁩`;

describe('postParts', () => {
  it("reads FeedRow's post: the name, the handle and time from the line under it, each isolated, and the text", () => {
    expect(postParts(asEl(feedRow()))).toEqual({
      title: 'Ada Lovelace',
      meta: `${iso('@ada')} · ${iso('2h')}`,
      body: 'Notes on the engine',
    });
  });
  it("reads RMHarkCard's post, whose handle and time are on the name's line", () => {
    expect(postParts(asEl(card()))).toEqual({
      title: 'Ada Lovelace',
      meta: `${iso('@ada')} · ${iso('2h')}`,
      body: 'Notes on the engine',
    });
  });
  it('isolates a handle from an Arabic time, so neither reorders the other', () => {
    expect(postParts(asEl(feedRow({ time: 'منذ ٢ س' })))?.meta).toBe(`${iso('@ada')} · ${iso('منذ ٢ س')}`);
  });
  it('leaves out what a post does not have', () => {
    const bare = h('article', {}, h('div', {}, h('span', { class: 't-body' }, h('bdi', { 'data-slot': 'author-name' }, 'Ada'))));
    expect(postParts(asEl(bare))).toEqual({ title: 'Ada', meta: undefined, body: undefined });
  });
  it('is null for anything that is not a post', () => expect(postParts(asEl(h('p', {}, 'a paragraph')))).toBeNull());
});

describe('readableText', () => {
  it('keeps what the reader reads and drops the action row, "Read more" and what only a screen reader hears', () => {
    const text = readableText(asEl(feedRow())).replace(/\s+/g, ' ').trim();
    expect(text).toBe('Ada Lovelace @ada · 2h Notes on the engine');
  });
});

describe('picturesOf', () => {
  it("tells the author's avatar from the post's own photo", () => {
    expect(picturesOf(asEl(feedRow()))).toEqual({ avatar: '/u/ada.png', photo: 'https://cdn.example/m/1.jpg' });
    expect(picturesOf(asEl(feedRow({ photo: false })))).toEqual({ avatar: '/u/ada.png', photo: undefined });
  });
});

describe('collectPage', () => {
  function page(scrollY: number) {
    const main = h('main', { id: 'main-content', 'data-box': '0 100 600 2000' }, feedRow({ text: 'Short' }), feedRow({ box: '0 300 600 200' }));
    const win = { scrollY, innerHeight: 800 };
    const doc = {
      defaultView: win,
      title: 'Home',
      querySelector: (sel: string) => (sel === '#main-content' || sel === 'main' ? main : null),
      querySelectorAll: () => [],
    };
    return doc as unknown as Document;
  }
  it('reads each post as one text block, however short, its body without the action row, its avatar apart from its photo', () => {
    const p = collectPage(page(0))!;
    expect(p.blocks).toHaveLength(2);
    expect(p.blocks[0]).toMatchObject({
      kind: 'text',
      title: 'Ada Lovelace',
      meta: `${iso('@ada')} · ${iso('2h')}`,
      body: 'Short',
      avatar: '/u/ada.png',
      image: 'https://cdn.example/m/1.jpg',
      href: '/rmhark/p1',
      key: 'p1',
      y: 0,
      h: 200,
    });
    expect(p.blocks[1].y).toBe(200);
  });
  it("links an RMHarkCard row to its thread (data-post-href), not to its author's link, the first in it", () => {
    const row = card({ class: 'spine-item', 'data-feed-post': 'p9', 'data-post-href': '/u/ada/post/p9', 'data-box': '0 100 600 200' });
    const main = h('main', { id: 'main-content', 'data-box': '0 100 600 2000' }, row);
    const doc = {
      defaultView: { scrollY: 0, innerHeight: 800 },
      title: 'Ada',
      querySelector: (sel: string) => (sel === '#main-content' || sel === 'main' ? main : null),
      querySelectorAll: () => [],
    } as unknown as Document;
    expect(collectPage(doc)!.blocks[0]).toMatchObject({ kind: 'text', href: '/u/ada/post/p9', key: 'p9' });
  });
  it("opens at the page row under the layer's middle, below the bar it starts under", () => {
    // Column top 100 at scroll 0; the window is 800 tall and the layer starts 40px down: its middle is at 420.
    expect(collectPage(page(0), { layerTop: 40 })!.view).toBe(420 - 100);
    expect(collectPage(page(0))!.view).toBe(400 - 100);
  });
});

describe('linesOf', () => {
  /** An element whose text lays out in the given line boxes: [top, height] for each inline rect. */
  const laidOut = (rects: [number, number][]) =>
    ({
      ownerDocument: {
        createRange: () => ({
          selectNodeContents: () => {},
          getClientRects: () => rects.map(([top, height]) => ({ top, height, width: 40 })),
          detach: () => {},
        }),
      },
    }) as unknown as Element;
  it('counts the lines the page sets the text on, nested inlines on one line counted once', () => {
    expect(linesOf(laidOut([[100, 22]]))).toBe(1);
    expect(linesOf(laidOut([[100, 22], [101, 20], [122, 22], [144, 22]]))).toBe(3);
  });
  it('is 0 without layout', () => expect(linesOf({} as Element)).toBe(0));
});

describe('rebaseRows: a read after the windowed lists laid every row out', () => {
  const block = (id: number, y: number): WorldBlock =>
    ({ id, kind: 'text', x: 0, y, w: 600, h: 100, title: `row ${id}`, body: '', words: 2 }) as WorldBlock;
  const page = (ys: number[]): WorldPage => ({ width: 640, left: 200, length: Math.max(...ys) + 220, title: 'Home', sections: [], blocks: ys.map((y, i) => block(i, y)), view: 5000 });
  const els = (n: number) => Array.from({ length: n }, (_, i) => ({ i }) as unknown as Element);

  it('brings every row up by the shift, to where the world has the rows it read, with the length and view', () => {
    // The list's rows above the window were estimated 300px too tall in all: shown, the read rows sit 300px higher.
    const sources = els(3);
    const got = rebaseRows(page([4700, 4800, 4900]), sources, -300, 4000);
    expect(got.blocks.map((b) => b.y)).toEqual([5000, 5100, 5200]);
    expect(got.length).toBe(4900 + 220 + 300);
    expect(got.view).toBe(5300);
    expect(sources).toHaveLength(3);
  });
  it('leaves out a row above the first list row the world read, which could only land on what it holds there', () => {
    const sources = els(4);
    const s0 = sources.slice();
    // Estimated too short: shown, the rows sit 400px lower, and rows above the window come into the page.
    const got = rebaseRows(page([100, 3000, 4400, 4500]), sources, 400, 4000);
    expect(got.blocks.map((b) => [b.id, b.y])).toEqual([[0, 4000], [1, 4100]]);
    // Blocks and their elements stay paired.
    expect(sources).toEqual([s0[2], s0[3]]);
  });
  it('without a shift the read is the world’s already', () => {
    const p = page([100, 200]);
    expect(rebaseRows(p, els(2), 0, 150)).toBe(p);
  });
});
