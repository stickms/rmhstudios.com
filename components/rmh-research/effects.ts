/**
 * The effect that needs a script (effects.css draws the rest; the r-index's rank probe is React, in RIndexPage.tsx).
 * It acts out a point of the notation and moves only transform and opacity. Mounted once by Layout.tsx, off the
 * critical path; every listener is delegated on the document, and nothing runs while the reader is still.
 *
 * - E7 the loupe: a 2x reading glass over a plate, drawn as a ring with a stroke for its handle. It magnifies the
 *   plate's own ink mask (no other file), follows a fine pointer, and asks for at most one frame per pointer event,
 *   none at rest. Keyboard: with the plate's link focused, Shift and the arrow keys move it; Escape hides it. Plain
 *   arrows are left to scrolling. Off on touch and under the Still setting (read from `--rr-fx-motion`, which the
 *   stylesheet sets, so this file never reads the setting itself).
 *
 * E2 (the reading stroke) and E6 (the judgement in the running head) went with the bar they were drawn on.
 *
 * Cost, measured in the build notes: no frame at rest; one frame of two transform writes per pointer event over a
 * plate.
 */

const LENS = 176;
const ZOOM = 2;
const KEY_STEP = 24;

function motionOn(root: Element): boolean {
  return getComputedStyle(root).getPropertyValue('--rr-fx-motion').trim() === '1';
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
  return installLoupe(root);
}
