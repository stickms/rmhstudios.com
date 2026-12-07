/**
 * Read the page being shown into the world's blocks (docs/world.md). The world is built from the page itself, not from
 * a copy of its data: every post, heading, picture and link in the main column becomes a slab where it sits, so the
 * world of the feed is the feed, and the world of Explore is Explore.
 *
 * A block is the outermost element of a kind the world knows (a feed row, an article, a heading, a figure, a
 * paragraph), so a post is one slab and not a slab per line. A page with few of those falls back to its list items and
 * links. The road covers the first `MAX_LENGTH` pixels of the page, so a long feed is a road of a few minutes' scrolling,
 * unless the caller asks for more (`maxLength`). A page that loads more as it is read is collected again with the same
 * `seen` set, which gives only the blocks not taken before, for the world's `extend`.
 */
import type { BlockKind, WorldBlock, WorldPage } from './page';

export const MAX_LENGTH = 7000;
const MAX_BLOCKS = 240;
const PRIMARY =
  '.spine-item, article, [data-fly]:not([data-fly="station"]), h1, h2, h3, .spine-station, figure, .page-heading, p, blockquote, pre, table';
const FALLBACK = 'li, a[href], img, button';

const words = (s: string) => (s.match(/\S+/g) ?? []).length;
const tidy = (s: string | null | undefined, n: number) => (s ?? '').replace(/\s+/g, ' ').trim().slice(0, n);

function kindOf(el: Element, text: string, img: boolean): BlockKind {
  if (el.matches('h1, h2, h3, .page-heading, .spine-station')) return 'heading';
  if (img && words(text) < 12) return 'media';
  if (el.matches('a[href], button') && words(text) < 6) return 'link';
  return 'text';
}

/** Every element of `selector` in `root` that is not inside another one already taken. */
function outermost(root: Element, selector: string): Element[] {
  const out: Element[] = [];
  for (const el of root.querySelectorAll(selector)) if (!out.some((o) => o.contains(el))) out.push(el);
  return out;
}

/**
 * What a face never shows: controls and what the reader does not see. Buttons and button-styled links (a post's action
 * row, `FeedAction` and `.feed-actions` in RMHarkActions, the composer's "Sign in"), anything hidden or only for screen
 * readers, and what a row marks `data-world-skip` (FeedRow's "Read more").
 */
export const SKIP =
  'button, [role="button"], [data-slot="button"], [data-slot="feed-action"], .feed-actions, [aria-hidden="true"], [hidden], .sr-only, [data-world-skip]';

const textOf = (el: Element) => (el as HTMLElement).innerText ?? el.textContent ?? '';

/**
 * A block's text as the reader sees it, without what `SKIP` names. Read from the live element, so its lines stay
 * apart, and each skipped part's text taken out of it, the last occurrence first (an action row ends a post).
 */
export function readableText(el: Element): string {
  let text = textOf(el);
  for (const x of el.querySelectorAll(SKIP)) {
    // A part inside another skipped part went with it.
    const outer = x.parentElement?.closest(SKIP);
    if (outer && el.contains(outer)) continue;
    const part = textOf(x);
    if (!part.trim()) continue;
    const i = text.lastIndexOf(part);
    if (i >= 0) text = `${text.slice(0, i)} ${text.slice(i + part.length)}`;
  }
  return text;
}

/** A block's pictures: its author's avatar (`data-slot="avatar"`, UserAvatar) and its own first other picture. */
export function picturesOf(el: Element): { avatar?: string; photo?: string } {
  const src = (img: Element | null) => {
    const s = img ? (img as HTMLImageElement).currentSrc || (img as HTMLImageElement).src : undefined;
    return s && /^(https?:|\/)/.test(s) ? s : undefined;
  };
  const imgs = el.matches('img') ? [el] : [...el.querySelectorAll('img')];
  const shown = imgs.filter((i) => !i.closest(SKIP));
  return {
    avatar: src(shown.find((i) => i.matches('[data-slot="avatar"]')) ?? null),
    photo: src(shown.find((i) => !i.matches('[data-slot="avatar"]')) ?? null),
  };
}

/** Wrapped in first-strong isolates (U+2068, U+2069), so a handle keeps its own direction beside an RTL time. */
const isolate = (s: string) => `\u2068${s}\u2069`;

/**
 * A post's parts as its face lays them out: the author's name, the handle and time, and the post's text. Both feed
 * rows mark the name `data-slot="author-name"`. The handle and time are the `t-meta` spans of its header line
 * (`RMHarkCard`), or the `t-meta` beside that line (`FeedRow`, where the name's line holds only the name), or failing
 * both the block's first `t-meta`; each part (a handle, a time) is isolated so it keeps its own direction. The text is its `t-post`. Anything
 * else is `null`, and reads as a title and the rest.
 */
/** How many lines an element's text is set on: its line boxes, told apart by their tops. */
export function linesOf(el: Element): number {
  // A document without layout (a test's) has no line boxes to count.
  if (typeof el.ownerDocument?.createRange !== 'function') return 0;
  const range = el.ownerDocument.createRange();
  range.selectNodeContents(el);
  const tops = new Set<number>();
  for (const r of range.getClientRects()) if (r.height > 0 && r.width > 0) tops.add(Math.round(r.top + r.height / 2));
  range.detach();
  // Rects of nested inlines on one line share a middle to within a pixel or two: count lines a line's height apart.
  const sorted = [...tops].sort((a, b) => a - b);
  let lines = 0;
  let last = -Infinity;
  for (const y of sorted) {
    if (y - last > 4) lines++;
    last = y;
  }
  return lines;
}

export function postParts(el: Element): { title: string; meta?: string; body?: string; lines?: number } | null {
  const name = el.querySelector('[data-slot="author-name"]');
  if (!name) return null;
  const header = name.closest('.t-body') ?? name.parentElement;
  let metas = [...(header?.querySelectorAll('.t-meta') ?? [])];
  if (!metas.length) metas = [...(header?.parentElement?.querySelectorAll(':scope > .t-meta') ?? [])];
  if (!metas.length) metas = [el.querySelector('.t-meta')].filter((m): m is Element => !!m);
  // FeedRow writes the handle and time in one span, joined by its own " · ": each part is isolated on its own.
  const meta = metas
    .filter((m) => !m.closest(SKIP))
    .flatMap((m) => tidy(m.textContent, 60).split(/\s+·\s+/))
    .map((part) => part.slice(0, 40))
    .filter(Boolean)
    .map(isolate)
    .join(' · ');
  const text = el.querySelector('.t-post');
  const body = text ? tidy(readableText(text), 600) : '';
  const lines = text && body ? linesOf(text) : 0;
  return { title: tidy(name.textContent, 90), meta: meta || undefined, body: body || undefined, ...(lines ? { lines } : {}) };
}

export interface CollectOptions {
  /**
   * The elements already in the world. Each element turned into a block is added to it, and one already in it is
   * skipped: a virtualised list drops and re-renders rows, so a block is new by identity, not by where it sits.
   */
  seen?: WeakSet<Element>;
  /** How far down the page to read, in page pixels: `MAX_LENGTH` unless the caller asks for more. */
  maxLength?: number;
  /** Given, each block's element is pushed onto it, in the blocks' order, so the caller can find a block on the page again. */
  sources?: Element[];
  /**
   * How far down the window the world's layer starts (the editions bar it sits below), so the opening view is the
   * page row at the layer's middle, `(innerHeight + layerTop) / 2`, not the window's.
   */
  layerTop?: number;
}

export function collectPage(doc: Document = document, { seen, maxLength = MAX_LENGTH, sources, layerTop = 0 }: CollectOptions = {}): WorldPage | null {
  const main = doc.querySelector('#main-content') ?? doc.querySelector('main');
  if (!main) return null;
  const column = main.querySelector('[data-slot="site-main-column"]') ?? main;
  const colRect = column.getBoundingClientRect();
  const top = colRect.top + (doc.defaultView?.scrollY ?? 0);
  const width = Math.round(colRect.width);
  if (width < 120) return null;

  let picked = outermost(column, PRIMARY);
  if (picked.length < 6) picked = outermost(column, `${PRIMARY}, ${FALLBACK}`);

  const blocks: WorldBlock[] = [];
  for (const el of picked) {
    if (blocks.length >= MAX_BLOCKS) break;
    if (seen?.has(el) || el.closest('[aria-hidden="true"], [hidden], .fly-gate, .sr-only')) continue;
    const r = el.getBoundingClientRect();
    if (r.width < 24 || r.height < 12) continue;
    const y = r.top + (doc.defaultView?.scrollY ?? 0) - top;
    if (y > maxLength) break;
    const text = tidy(readableText(el), 600);
    // A picture still on its way (lazy, or the world opened as the page arrived) is taken too: the face loads its own copy.
    const { avatar, photo } = picturesOf(el);
    const heading = el.matches('h1, h2, h3')
      ? el
      : [...el.querySelectorAll('h1, h2, h3, h4, strong, a')].find((h) => !h.closest(SKIP));
    const title = tidy(heading ? textOf(heading) : '', 90) || tidy(text, 90);
    const link = (el.matches('a[href]') ? el : el.querySelector('a[href]')) as HTMLAnchorElement | null;
    const post = postParts(el);
    const row = el.closest('[data-feed-post]') ?? el.querySelector('[data-feed-post]');
    // A post is text, however short: its face is the author line and the body, never its picture alone.
    const kind = post ? 'text' : kindOf(el, text, !!(avatar || photo));
    seen?.add(el);
    sources?.push(el);
    blocks.push({
      id: blocks.length,
      kind,
      x: Math.max(0, Math.round(r.left - colRect.left)),
      y: Math.round(y),
      w: Math.round(Math.min(r.width, width)),
      h: Math.round(Math.min(r.height, 900)),
      title: post?.title || title,
      ...(post?.meta ? { meta: post.meta } : {}),
      body: post ? (post.body ?? '') : text.startsWith(title) ? text.slice(title.length).trim() : text,
      ...(post?.lines ? { lines: post.lines } : {}),
      words: words(text),
      image: photo,
      ...(avatar ? { avatar } : {}),
      // A post row that opens its thread by script names it in `data-post-href`; its first link is only its author's.
      href: (post && row?.getAttribute('data-post-href')) || link?.getAttribute('href') || undefined,
      key: row?.getAttribute('data-feed-post') ?? undefined,
      ...(kind === 'heading'
        ? { fontSize: parseFloat(getComputedStyle(el.querySelector('h1, h2, h3, .t-title') ?? el).fontSize) || 32, level: el.matches('h1, .page-heading') ? (1 as const) : (2 as const) }
        : {}),
    });
  }
  if (blocks.length === 0) return null;

  const length = Math.min(maxLength, Math.max(...blocks.map((b) => b.y + b.h)) + 120);
  const sections = [...doc.querySelectorAll('.site-sidebar__sections a')].map((a) => tidy(a.textContent, 24)).filter(Boolean);
  const title = tidy(doc.querySelector('.page-heading .t-title, h1')?.textContent, 80) || tidy(doc.title, 80);
  const win = doc.defaultView;
  const view = Math.max(0, Math.min(length, (win?.scrollY ?? 0) + ((win?.innerHeight ?? 0) + layerTop) / 2 - top));
  return { width, left: Math.round(colRect.left), length, title, sections, blocks, view };
}

/**
 * A later read of a page whose windowed lists the world first read with the rows above the window only estimated
 * (WorldOverlay `settleRows`): once the lists lay every row out, the rows the world read sit `shift` px lower on the
 * page than it has them. Each block comes `shift` higher, to where the world has its neighbours, and the page's
 * `length` and `view` with it; with a shift, a block above `listTop` (the first list row the world read: the rows above
 * it were not on the page then) is left out, since nothing above it moved and it could only land on them. `sources`
 * keeps step with the blocks. Without a shift the read is the world's already.
 */
export function rebaseRows(page: WorldPage, sources: Element[], shift: number, listTop: number): WorldPage {
  if (!shift) return page;
  const blocks: WorldBlock[] = [];
  const kept: Element[] = [];
  page.blocks.forEach((b, i) => {
    const y = Math.round(b.y - shift);
    if (y < listTop) return;
    blocks.push({ ...b, id: blocks.length, y });
    kept.push(sources[i]);
  });
  sources.splice(0, sources.length, ...kept);
  const out: WorldPage = { ...page, blocks, length: page.length - shift };
  if (page.view !== undefined) out.view = Math.max(0, page.view - shift);
  return out;
}

/** A block the world holds, by its place in page rows (`y`, `h`, as `WorldBlock`) and the element it was read from. */
export interface Anchor {
  y: number;
  h: number;
  el: Element;
}

/**
 * The window's scroll for the flat page to show what the world's camera shows at page `row` (`WorldState.row`): the
 * inverse of `collectPage`'s `view`. The block under the camera (or the nearest one above it) is found on the page again
 * through its element, by `topOf` (its page top now, or `null` once it has left the page), so a page that moved under
 * the world since it was read (pictures loaded, a list laid out whole) still lands on that block. Without one it falls
 * back to the column's page top now, `colTop`. Never below 0. `innerHeight` is the window's height plus the layer's
 * top (`CollectOptions.layerTop`), so the row lands at the layer's middle, as `view` read it.
 */
export function flatScrollTop(
  row: number,
  anchors: readonly Anchor[],
  colTop: number,
  innerHeight: number,
  topOf: (el: Element) => number | null,
  heightOf?: (el: Element) => number,
): number {
  let above: { a: Anchor; top: number } | null = null;
  let under: { a: Anchor; top: number } | null = null;
  for (const a of anchors) {
    if (a.y > row) continue;
    const inside = row < a.y + a.h;
    if (!inside && above && a.y <= above.a.y) continue;
    const top = topOf(a.el);
    if (top === null) continue;
    if (inside) {
      under = { a, top };
      break;
    }
    above = { a, top };
  }
  const best = under ?? above;
  // The camera's place within its block, as a share of the block when the page has been laid out again since it was read
  // (the window turned): the same post, the same part of it.
  const into = (b: { a: Anchor; top: number }) => {
    const off = row - b.a.y;
    const h = heightOf?.(b.a.el);
    return h !== undefined && h > 0 && b.a.h > 0 && b === under ? (off / b.a.h) * h : off;
  };
  const at = best ? best.top + into(best) : colTop + row;
  return Math.max(0, Math.round(at - innerHeight / 2));
}
