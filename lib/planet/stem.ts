import { fitStem, type StemRow } from './stem-fit';

/** How far a scrolling index's current row stays from its edges, clear of the fade there (site-shell.css). */
const EDGE = 20;

const px = (style: CSSStyleDeclaration, name: string) => Number.parseFloat(style.getPropertyValue(name)) || 0;

function setYield(item: HTMLElement, gone: boolean): void {
  if (item.hasAttribute('data-yield') !== gone) item.toggleAttribute('data-yield', gone);
  if (item.inert !== gone) item.inert = gone;
}

/** Marks which ends of a scrolling index have more rows past them, for the fade there. */
export function markEdges(slot: HTMLElement): void {
  slot.toggleAttribute('data-above', slot.scrollTop > 1);
  slot.toggleAttribute('data-below', slot.scrollTop + slot.clientHeight < slot.scrollHeight - 1);
}

function followCurrent(slot: HTMLElement): void {
  const row = slot.querySelector('[aria-current]')?.getBoundingClientRect();
  if (!row) return;
  const box = slot.getBoundingClientRect();
  if (row.top < box.top + EDGE) slot.scrollTop -= box.top + EDGE - row.top;
  else if (row.bottom > box.bottom - EDGE) slot.scrollTop += row.bottom - box.bottom + EDGE;
}

/**
 * Fits the places to the window (stem-fit.ts has the rule): what does not fit above the moon goes into the "More" row,
 * Feed and the place on screen excepted, and a page's own index that is still too tall scrolls in place. A place that
 * gives way is closed to nothing by site-shell.css and `inert`. The heights are the stylesheet's own (`--stem-*`).
 */
export function fitSidebar(inner: HTMLElement): void {
  const brand = inner.querySelector<HTMLElement>('.site-sidebar__brand');
  if (!brand || inner.clientHeight === 0) return;
  const slot = inner.querySelector<HTMLElement>('.site-sidebar__local');
  const more = inner.querySelector<HTMLElement>('.site-sidebar__overflow');
  const style = getComputedStyle(inner);
  const row = px(style, '--stem-row');
  const gap = px(style, '--stem-break');
  const name = px(style, '--stem-name');

  // The index at its own height: uncapped for the read, in the same task, so nothing is painted in between.
  const at = slot?.scrollTop ?? 0;
  slot?.style.removeProperty('min-block-size');
  slot?.style.removeProperty('max-block-size');
  slot?.removeAttribute('data-capped');
  const local = slot?.offsetHeight ?? 0;
  const open =
    slot && local > 0
      ? slot.closest('li')
      : inner.querySelector('.site-sidebar__link[aria-current="page"]')?.closest('li');

  const heads = [0];
  const headRows: (HTMLElement | null)[] = [null];
  const rows: StemRow[] = [];
  const places: HTMLElement[] = [];
  for (const item of inner.querySelectorAll<HTMLElement>('.site-sidebar__list > li')) {
    if (item === more) continue;
    if (item.classList.contains('site-sidebar__group')) {
      heads.push((item.hasAttribute('data-break') ? gap : 0) + (item.firstElementChild ? name : 0));
      headRows.push(item);
    } else {
      rows.push({ size: row, group: heads.length - 1, keep: item === open || item.dataset.place === '/' });
      places.push(item);
    }
  }
  const room = inner.clientHeight - brand.offsetHeight - px(style, '--stem-moon');
  const next = fitStem(rows, heads, room, local, row);
  places.forEach((item, i) => setYield(item, !next.shown[i]));
  headRows.forEach((item, group) => item && setYield(item, !next.groups.has(group)));
  if (more) setYield(more, next.shown.every(Boolean));
  if (slot && next.local < local) {
    // Inline, over the height the stylesheet holds for the index before it arrives.
    slot.style.minBlockSize = '0';
    slot.style.maxBlockSize = `${next.local}px`;
    slot.setAttribute('data-capped', '');
    slot.scrollTop = at;
    followCurrent(slot);
  }
  if (slot) markEdges(slot);
  inner.dataset.fit = '';
}
