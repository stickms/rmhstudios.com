import { useEffect, useRef, useState } from 'react';
import { gsap } from './gsap';
import { hasFinePointer, prefersReducedMotion } from './prefers';
import { framePosition, tiltFromVelocity } from './hover-preview-math';
import type { AvoidBox } from './hover-preview-math';

/** Where the row's words end: a range's box is the text itself, not the full-width row. */
function textBox(row: Element): AvoidBox {
  const range = document.createRange();
  range.selectNodeContents(row);
  const text = range.getBoundingClientRect();
  const box = row.getBoundingClientRect();
  return { right: text.right, top: box.top, bottom: box.bottom };
}

const WIPE_CLOSED = 'inset(100% 0px 0px 0px)';
const WIPE_OPEN = 'inset(0px)';

/**
 * One fixed picture frame for a list of links. A link opts in with
 * `data-preview="<image url>"`; the frame wipes open on the picture while the
 * pointer is over it, follows the pointer, leans with its speed, cross-wipes
 * between links and closes when the pointer leaves the list. Lists are found
 * with `listSelector`. Renders nothing on the server, on touch and under
 * reduced motion, so the page is identical without it.
 */
export function HoverPreview({ listSelector = '.roster-list' }: { listSelector?: string }) {
  const [enabled, setEnabled] = useState(false);
  const frame = useRef<HTMLDivElement>(null);
  const imgA = useRef<HTMLImageElement>(null);
  const imgB = useRef<HTMLImageElement>(null);

  useEffect(() => {
    setEnabled(hasFinePointer() && !prefersReducedMotion());
  }, []);

  useEffect(() => {
    if (!enabled) return;
    const el = frame.current;
    const imgs = [imgA.current, imgB.current];
    if (!el || !imgs[0] || !imgs[1]) return;
    const pair = imgs as HTMLImageElement[];
    const lists = Array.from(document.querySelectorAll<HTMLElement>(listSelector));
    const ctx = gsap.context(() => {
      gsap.set(el, { x: 0, y: 0, rotation: 0 });
    }, el);
    const moveX = gsap.quickTo(el, 'x', { duration: 0.5, ease: 'power3.out' });
    const moveY = gsap.quickTo(el, 'y', { duration: 0.5, ease: 'power3.out' });
    const lean = gsap.quickTo(el, 'rotation', { duration: 0.5, ease: 'power3.out' });

    let open = false;
    let current: Element | null = null;
    let top = 0; // index of the picture that is on top
    let lastX = 0;
    let lastT = 0;
    let settle = 0;

    const place = (e: PointerEvent, snap: boolean) => {
      const p = framePosition(e.clientX, e.clientY, window.innerWidth, window.innerHeight, current ? textBox(current) : undefined);
      if (snap) gsap.set(el, { x: p.x, y: p.y, rotation: 0 });
      else {
        moveX(p.x);
        moveY(p.y);
      }
    };
    const setWipe = (img: HTMLImageElement, clip: string, animate: boolean) => {
      img.style.transition = animate ? '' : 'none';
      img.style.clipPath = clip;
    };
    const show = (row: HTMLElement, e: PointerEvent) => {
      const src = row.dataset.preview;
      if (!src) return;
      if (!open) {
        const img = pair[top]!;
        img.decoding = 'async';
        if (img.getAttribute('src') !== src) img.src = src;
        setWipe(img, WIPE_OPEN, false);
        setWipe(pair[1 - top]!, WIPE_CLOSED, false);
        place(e, true);
        el.style.transition = 'none';
        el.style.clipPath = WIPE_CLOSED;
        void el.offsetHeight;
        el.style.transition = '';
        el.style.clipPath = WIPE_OPEN;
        open = true;
      } else {
        const out = pair[top]!;
        const incoming = pair[1 - top]!;
        if (out.getAttribute('src') === src) return;
        incoming.decoding = 'async';
        incoming.src = src;
        out.style.zIndex = '1';
        incoming.style.zIndex = '2';
        setWipe(incoming, WIPE_CLOSED, false);
        void incoming.offsetHeight;
        setWipe(incoming, WIPE_OPEN, true);
        top = 1 - top;
      }
    };
    const close = () => {
      if (!open) return;
      open = false;
      current = null;
      window.clearTimeout(settle);
      lean(0);
      el.style.clipPath = WIPE_CLOSED;
    };

    const onOver = (e: PointerEvent) => {
      if (e.pointerType !== 'mouse') return;
      const row = (e.target as Element | null)?.closest?.<HTMLElement>('[data-preview]') ?? null;
      if (!row || row === current) return;
      current = row;
      lastX = e.clientX;
      lastT = e.timeStamp;
      show(row, e);
    };
    const onMove = (e: PointerEvent) => {
      if (e.pointerType !== 'mouse' || !open) return;
      place(e, false);
      const dt = e.timeStamp - lastT;
      if (dt > 0) lean(tiltFromVelocity((e.clientX - lastX) / dt));
      lastX = e.clientX;
      lastT = e.timeStamp;
      window.clearTimeout(settle);
      settle = window.setTimeout(() => lean(0), 90);
    };
    const onLeave = () => close();

    for (const list of lists) {
      list.addEventListener('pointerover', onOver);
      list.addEventListener('pointermove', onMove, { passive: true });
      list.addEventListener('pointerleave', onLeave);
    }
    return () => {
      window.clearTimeout(settle);
      for (const list of lists) {
        list.removeEventListener('pointerover', onOver);
        list.removeEventListener('pointermove', onMove);
        list.removeEventListener('pointerleave', onLeave);
      }
      ctx.revert();
    };
  }, [enabled, listSelector]);

  if (!enabled) return null;
  return (
    <div ref={frame} className="hp-frame" aria-hidden="true">
      <img ref={imgA} className="hp-img" alt="" decoding="async" />
      <img ref={imgB} className="hp-img" alt="" decoding="async" />
    </div>
  );
}
