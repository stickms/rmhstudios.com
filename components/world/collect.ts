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

function kindOf(el: Element, text: string, img: HTMLImageElement | null): BlockKind {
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
 * A post's parts as its face lays them out: the author's name, the handle and time, and the post's text. A feed row
 * (`RMHarkCard`) marks the name `data-slot="author-name"`; the handle and time are the `t-meta` spans of its header
 * line, and the text is its `t-post`. Anything else is `null`, and reads as a title and the rest.
 */
export function postParts(el: Element): { title: string; meta?: string; body?: string } | null {
  const name = el.querySelector('[data-slot="author-name"]');
  if (!name) return null;
  const header = name.closest('.t-body') ?? name.parentElement;
  const meta = [...(header?.querySelectorAll('.t-meta') ?? [])]
    .map((m) => tidy(m.textContent, 40))
    .filter(Boolean)
    .join(' · ');
  const text = el.querySelector('.t-post');
  const body = text ? tidy((text as HTMLElement).innerText ?? text.textContent, 600) : '';
  return { title: tidy(name.textContent, 90), meta: meta || undefined, body: body || undefined };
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
}

export function collectPage(doc: Document = document, { seen, maxLength = MAX_LENGTH, sources }: CollectOptions = {}): WorldPage | null {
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
    const text = tidy((el as HTMLElement).innerText ?? el.textContent, 600);
    const img = (el.matches('img') ? el : el.querySelector('img')) as HTMLImageElement | null;
    const heading = el.matches('h1, h2, h3') ? el : el.querySelector('h1, h2, h3, h4, strong, a');
    const title = tidy((heading as HTMLElement | null)?.innerText ?? heading?.textContent, 90) || tidy(text, 90);
    const link = (el.matches('a[href]') ? el : el.querySelector('a[href]')) as HTMLAnchorElement | null;
    // A picture still on its way (lazy, or the world opened as the page arrived) is taken too: the face loads its own copy.
    const src = img ? img.currentSrc || img.src : undefined;
    const kind = kindOf(el, text, img);
    const post = postParts(el);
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
      words: words(text),
      image: src && /^(https?:|\/)/.test(src) ? src : undefined,
      href: link?.getAttribute('href') ?? undefined,
      key: (el.closest('[data-feed-post]') ?? el.querySelector('[data-feed-post]'))?.getAttribute('data-feed-post') ?? undefined,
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
  const view = Math.max(0, Math.min(length, (win?.scrollY ?? 0) + (win?.innerHeight ?? 0) / 2 - top));
  return { width, left: Math.round(colRect.left), length, title, sections, blocks, view };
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
 * back to the column's page top now, `colTop`. Never below 0.
 */
export function flatScrollTop(
  row: number,
  anchors: readonly Anchor[],
  colTop: number,
  innerHeight: number,
  topOf: (el: Element) => number | null,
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
  const at = best ? best.top + (row - best.a.y) : colTop + row;
  return Math.max(0, Math.round(at - innerHeight / 2));
}
