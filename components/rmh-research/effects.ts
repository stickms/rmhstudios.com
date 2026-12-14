/**
 * The effects that need a script (effects.css draws the rest; the r-index's rank probe is React, in RIndexPage.tsx).
 * Each one acts out a point of the notation and moves only transform and opacity. Mounted once by Layout.tsx, off the
 * critical path; every listener is delegated on the document, and nothing runs while the reader is still.
 *
 * - E2 the reading stroke: the head's hair is a content stroke as long as the share of the page read (CSS, on the
 *   root scroll timeline). Here only its section ticks are placed: from each section heading's position, once on load,
 *   after fonts, after the page's content changes and after a resize, never per frame.
 * - E6 the judgement condenses: the element marked `data-rr-judge` (a search's number, a paper's title, the r-index
 *   equation) carries its judgement as words; once it has passed under the head, the head shows it after the page's
 *   kind mark. An IntersectionObserver sets `data-rr-fx-judged` on `.rr`; effects.css moves it where scroll timelines
 *   exist and motion is on, and simply shows it otherwise.
 * - E7 the loupe: a 2x reading glass over a plate, drawn as a ring with a stroke for its handle. It magnifies the
 *   plate's own ink mask (no other file), follows a fine pointer, and asks for at most one frame per pointer event,
 *   none at rest. Keyboard: with the plate's link focused, Shift and the arrow keys move it; Escape hides it. Plain
 *   arrows are left to scrolling. Off on touch and under the Still setting (read from `--rr-fx-motion`, which the
 *   stylesheet sets, so this file never reads the setting itself).
 *
 * Cost, measured in the build notes: no frame at rest; E7 one frame of two transform writes per pointer event over a
 * plate; E6 one observer callback per crossing; E2 a few element writes per layout change, debounced 200 ms.
 */

const LENS = 176;
const ZOOM = 2;
const KEY_STEP = 24;

const KIND_MARK: Record<string, string> = { object: 'a', concept: 'F(ξ)', function: 'f(ξ)' };

function motionOn(root: Element): boolean {
  return getComputedStyle(root).getPropertyValue('--rr-fx-motion').trim() === '1';
}

/** E2: section ticks on the reading stroke, as percentages of the page's scroll. */
function placeTicks(root: HTMLElement) {
  const bar = root.querySelector<HTMLElement>('.rr-fx-read');
  if (!bar) return;
  for (const b of bar.querySelectorAll('b')) b.remove();
  const max = document.documentElement.scrollHeight - innerHeight;
  if (max <= 0) return;
  const headH = root.querySelector('.rr-bar')?.getBoundingClientRect().height ?? 64;
  for (const h of root.querySelectorAll<HTMLElement>('.rr-main h2')) {
    if (h.offsetParent === null || h.closest('.rr-vh')) continue;
    const p = Math.max(0, Math.min(1, (h.getBoundingClientRect().top + scrollY - headH) / max));
    if (p <= 0.005 || p >= 0.995) continue;
    const b = document.createElement('b');
    b.style.setProperty('--rr-fx-p', `${(p * 100).toFixed(2)}%`);
    bar.appendChild(b);
  }
}

/** E6: copy the page's judgement into the head and watch its source leave. Returns a cleanup. */
function watchJudgement(root: HTMLElement): () => void {
  const slot = root.querySelector<HTMLElement>('.rr-fx-judge');
  const src = root.querySelector<HTMLElement>('[data-rr-judge]');
  root.removeAttribute('data-rr-fx-judged');
  if (!slot) return () => undefined;
  slot.replaceChildren();
  const words = src?.getAttribute('data-rr-judge')?.trim();
  if (!src || !words || !('IntersectionObserver' in window)) return () => undefined;
  const mark = KIND_MARK[root.getAttribute('data-rr-kind') ?? ''];
  if (mark) {
    const m = document.createElement('span');
    m.className = 'rr-formula rr-fx-judge-mark';
    m.textContent = mark;
    slot.appendChild(m);
  }
  const w = document.createElement('span');
  w.className = 'rr-fx-judge-words';
  w.dir = 'auto'; // a Latin title in an Arabic head must not lose its start to the ellipsis
  w.textContent = words;
  slot.appendChild(w);
  const headH = Math.round(root.querySelector('.rr-bar')?.getBoundingClientRect().height ?? 64);
  const io = new IntersectionObserver(
    ([e]) => {
      const gone = !e.isIntersecting && e.boundingClientRect.top < headH;
      root.toggleAttribute('data-rr-fx-judged', gone);
    },
    { rootMargin: `-${headH}px 0px 0px 0px`, threshold: 0 },
  );
  io.observe(src);
  return () => {
    io.disconnect();
    root.removeAttribute('data-rr-fx-judged');
  };
}

/** E7: the loupe. Returns a cleanup. */
function installLoupe(root: HTMLElement): () => void {
  const lens = document.createElement('div');
  lens.className = 'rr-fx-lens';
  lens.setAttribute('aria-hidden', 'true');
  lens.style.setProperty('--rr-fx-d', `${LENS}px`);
  const ring = document.createElement('div');
  ring.className = 'rr-fx-lens-ring';
  const plate = document.createElement('span');
  plate.className = 'rr-plate rr-fx-lens-plate';
  const img = document.createElement('span');
  img.className = 'rr-plate-img';
  const ink = document.createElement('span');
  ink.className = 'rr-plate-ink';
  img.appendChild(ink);
  plate.appendChild(img);
  ring.appendChild(plate);
  lens.appendChild(ring);
  root.appendChild(lens);

  const fine = matchMedia('(pointer: fine)');
  let cur: HTMLElement | null = null;
  let px = 0;
  let py = 0;
  let kx = 0;
  let ky = 0;
  let pending = 0;
  let w = 0;
  let h = 0;

  const hide = () => {
    if (pending) cancelAnimationFrame(pending);
    pending = 0;
    cur = null;
    lens.classList.remove('rr-fx-shown', 'rr-fx-on');
  };
  /** Take a plate into the lens: its mask, its proportions, its tone and its size at 2x. */
  const take = (target: HTMLElement): boolean => {
    if (cur === target) return true;
    if (!fine.matches || !motionOn(root)) return false;
    cur = target;
    const fig = target.closest<HTMLElement>('[data-plate]');
    plate.dataset.tone = fig?.dataset.tone ?? 'line';
    const cs = getComputedStyle(target);
    img.style.setProperty('--rr-plate-m', cs.getPropertyValue('--rr-plate-m'));
    img.style.setProperty('--rr-plate-ar', cs.getPropertyValue('--rr-plate-ar'));
    const r = target.getBoundingClientRect();
    w = r.width;
    h = r.height;
    plate.style.inlineSize = `${w * ZOOM}px`;
    return true;
  };
  const frame = () => {
    pending = 0;
    if (!cur) return;
    const r = cur.getBoundingClientRect();
    const lx = px - r.left;
    const ly = py - r.top;
    if (lx < 0 || ly < 0 || lx > r.width || ly > r.height) {
      hide();
      return;
    }
    if (Math.abs(r.width - w) > 1 || Math.abs(r.height - h) > 1) {
      w = r.width;
      h = r.height;
      plate.style.inlineSize = `${w * ZOOM}px`;
    }
    lens.style.transform = `translate3d(${px - LENS / 2}px, ${py - LENS / 2}px, 0)`;
    plate.style.transform = `translate3d(${LENS / 2 - lx * ZOOM}px, ${LENS / 2 - ly * ZOOM}px, 0)`;
    if (!lens.classList.contains('rr-fx-on')) {
      lens.classList.add('rr-fx-on');
      void lens.offsetWidth; // start the ring's fade from its hidden state
    }
    lens.classList.add('rr-fx-shown');
  };
  const ask = () => {
    if (!pending) pending = requestAnimationFrame(frame);
  };

  const onMove = (e: PointerEvent) => {
    if (e.pointerType === 'touch') return;
    const target = (e.target as Element | null)?.closest?.<HTMLElement>('[data-plate] .rr-plate-img');
    if (!target || target.closest('.rr-fx-lens') || !take(target)) {
      if (cur) hide();
      return;
    }
    px = e.clientX;
    py = e.clientY;
    ask();
  };
  const onScroll = () => {
    if (cur) hide();
  };
  const onKey = (e: KeyboardEvent) => {
    const a = document.activeElement;
    if (!(a instanceof HTMLElement) || !a.classList.contains('rr-plate-open')) return;
    if (e.key === 'Escape') {
      hide();
      return;
    }
    if (!e.shiftKey) return;
    const step = { ArrowLeft: [-KEY_STEP, 0], ArrowRight: [KEY_STEP, 0], ArrowUp: [0, -KEY_STEP], ArrowDown: [0, KEY_STEP] }[e.key];
    if (!step) return;
    const target = a.querySelector<HTMLElement>('.rr-plate-img');
    if (!target) return;
    const fresh = cur !== target;
    if (!take(target)) return;
    e.preventDefault();
    const r = target.getBoundingClientRect();
    if (fresh) {
      kx = r.width / 2;
      ky = r.height / 2;
    }
    kx = Math.max(0, Math.min(r.width, kx + step[0]));
    ky = Math.max(0, Math.min(r.height, ky + step[1]));
    px = r.left + kx;
    py = r.top + ky;
    ask();
  };
  const onBlur = (e: FocusEvent) => {
    if ((e.target as Element | null)?.classList?.contains('rr-plate-open')) hide();
  };

  document.addEventListener('pointermove', onMove, { passive: true });
  document.addEventListener('scroll', onScroll, { passive: true, capture: true });
  document.addEventListener('keydown', onKey);
  document.addEventListener('focusout', onBlur);
  return () => {
    hide();
    document.removeEventListener('pointermove', onMove);
    document.removeEventListener('scroll', onScroll, { capture: true });
    document.removeEventListener('keydown', onKey);
    document.removeEventListener('focusout', onBlur);
    lens.remove();
  };
}

/** Install every scripted effect on the microsite's root. Returns the cleanup. */
export function installEffects(root: HTMLElement): () => void {
  const offLoupe = installLoupe(root);
  let offJudge = watchJudgement(root);
  let timer = 0;
  let lastJudge = root.querySelector('[data-rr-judge]');
  let lastWords = lastJudge?.getAttribute('data-rr-judge') ?? null;
  const refresh = () => {
    timer = 0;
    placeTicks(root);
    const now = root.querySelector('[data-rr-judge]');
    const words = now?.getAttribute('data-rr-judge') ?? null;
    if (now !== lastJudge || words !== lastWords) {
      offJudge();
      offJudge = watchJudgement(root);
      lastJudge = now;
      lastWords = words;
    }
  };
  const later = () => {
    if (timer) clearTimeout(timer);
    timer = window.setTimeout(refresh, 200);
  };
  // A route change or a list that loads changes the page under the head: re-place the ticks, re-read the judgement.
  const main = root.querySelector('.rr-main');
  const mo = new MutationObserver(later);
  if (main) mo.observe(main, { childList: true, subtree: true, attributes: true, attributeFilter: ['data-rr-judge'] });
  addEventListener('resize', later);
  void document.fonts?.ready.then(later);
  later();
  return () => {
    if (timer) clearTimeout(timer);
    mo.disconnect();
    removeEventListener('resize', later);
    offJudge();
    offLoupe();
  };
}
