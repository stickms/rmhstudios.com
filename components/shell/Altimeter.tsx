import {
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
  type CSSProperties,
  type PointerEvent as ReactPointerEvent,
} from 'react';
import { motionStill } from '@/lib/appearance/prefs';
import { fractionAt, marksFor, MIN_SCREENS, sectionAt, type AltimeterMark } from '@/lib/altimeter';
import { hapticsEnabled, vibrate } from '@/lib/shared/platform';
import { useRenderedPathname } from './shell-router-state';
import './altimeter.css';

/** How long the phone's scrub handle stays after the last fast scroll, ms. */
const LINGER_MS = 1400;
const PHONE = '(max-width: 1023.98px)';
/** Scroll speed, px per ms, that brings the phone grip up. */
const FAST_SCROLL = 1.8;

/**
 * THE ALTIMETER (Orbit, owner 2026-12-14: "i want RMH Studios to truly be unique… still prioritize usage, … like
 * apple-designed human interfacing"). The page's height drawn as an instrument: a graduated ruler (the globe bezel's
 * degree ticks, turned upright) with one long tick per section heading and a lit dot at where you are.
 *
 *  - Desktop: it stands in the gutter between the column and the margin, sticky like the margin. At rest it is the
 *    ticks and the dot; under the pointer the section names open beside it, and pressing or dragging anywhere on it
 *    scrubs the page there (a click near a section lands on that section's heading).
 *  - Phone: nothing at rest. A fast scroll (over 1.8px per ms) brings a grip up on the
 *    edge, the way a photo library's fast-scroll handle comes up: hold it and drag, and the page follows the thumb, with
 *    the section you are in named beside it and a tick of haptics at each section where the device has a motor. It
 *    goes again 1.4s after the scrolling stops.
 *
 * It is a pointer convenience over the page's own scroll, which stays the way in for the keyboard and assistive
 * technology, so it is `aria-hidden` and holds nothing focusable. A page under 2.2 windows tall draws none.
 *
 * COST: no frame loop. A passive scroll listener writes one transform on the dot (and, on a phone, an attribute while
 * rushing); layout is read only when the page's size changes (a ResizeObserver on the column, settled 120ms) or the
 * page changes. Under Still nothing animates; the instrument still works.
 */
export function Altimeter() {
  const pathname = useRenderedPathname();
  const rootRef = useRef<HTMLDivElement>(null);
  const trackRef = useRef<HTMLDivElement>(null);
  const dotRef = useRef<HTMLSpanElement>(null);
  const bubbleRef = useRef<HTMLSpanElement>(null);
  const [marks, setMarks] = useState<AltimeterMark[]>([]);
  const [tall, setTall] = useState(false);
  const live = useRef<Live>({ range: 0, marks: [], section: -1 });
  const place = (p?: number) => placeDot(trackRef.current, dotRef.current, bubbleRef.current, live.current, p);

  // Measure the page: its scroll range and where its sections start.
  useEffect(() => {
    const main = document.getElementById('main-content');
    if (!main) return;
    let settle: ReturnType<typeof setTimeout> | null = null;
    const measure = () => {
      settle = null;
      const doc = document.documentElement;
      const range = doc.scrollHeight - window.innerHeight;
      const isTall = doc.scrollHeight >= window.innerHeight * MIN_SCREENS;
      const headings = [...main.querySelectorAll<HTMLElement>('h2, [data-altimeter-mark]')]
        .filter((h) => h.offsetParent !== null && !h.closest('[aria-hidden="true"], dialog, [role="dialog"]'))
        .map((h) => ({
          top: h.getBoundingClientRect().top + window.scrollY,
          text: h.getAttribute('data-altimeter-mark') || headingText(h),
        }));
      const next = marksFor(headings, range);
      live.current.range = range;
      live.current.marks = next;
      live.current.section = -2;
      setTall(isTall);
      setMarks((prev) => (sameMarks(prev, next) ? prev : next));
      placeDot(trackRef.current, dotRef.current, bubbleRef.current, live.current);
    };
    const soon = () => {
      if (settle) clearTimeout(settle);
      settle = setTimeout(measure, 120);
    };
    measure();
    const ro = new ResizeObserver(soon);
    ro.observe(main);
    window.addEventListener('resize', soon, { passive: true });
    return () => {
      ro.disconnect();
      window.removeEventListener('resize', soon);
      if (settle) clearTimeout(settle);
    };
  }, [pathname]);

  // Follow the scroll: the dot, the lit section and, on a phone moving fast, the grip.
  useEffect(() => {
    const phone = window.matchMedia(PHONE);
    let linger: ReturnType<typeof setTimeout> | null = null;
    let lastY = window.scrollY;
    let lastT = 0;
    const onScroll = () => {
      placeDot(trackRef.current, dotRef.current, bubbleRef.current, live.current);
      const root = rootRef.current;
      // A fast scroll is over 1.8px per ms between two events close together (a pause has no speed worth reading).
      const y = window.scrollY;
      const t = performance.now();
      const dt = t - lastT;
      const fast = lastT > 0 && dt > 0 && dt <= 120 && Math.abs(y - lastY) / dt > FAST_SCROLL;
      lastY = y;
      lastT = t;
      if (!root || !phone.matches) return;
      if (fast && !root.hasAttribute('data-active') && root.hasAttribute('data-tall'))
        root.setAttribute('data-active', '');
      if (!root.hasAttribute('data-active')) return;
      if (linger) clearTimeout(linger);
      linger = setTimeout(() => {
        linger = null;
        if (!root.hasAttribute('data-scrubbing')) root.removeAttribute('data-active');
      }, LINGER_MS);
    };
    window.addEventListener('scroll', onScroll, { passive: true });
    return () => {
      window.removeEventListener('scroll', onScroll);
      if (linger) clearTimeout(linger);
    };
  }, []);

  // The marks drawn anew: light the current one again.
  useLayoutEffect(() => {
    live.current.section = -2;
    placeDot(trackRef.current, dotRef.current, bubbleRef.current, live.current);
  }, [marks]);

  // Scrub: press anywhere on the ruler (desktop) or on the grip (phone) and drag.
  function onPointerDown(e: ReactPointerEvent<HTMLDivElement>) {
    const track = trackRef.current;
    const root = rootRef.current;
    if (!track || !root || e.button !== 0) return;
    e.preventDefault();
    const rect = track.getBoundingClientRect();
    const startY = e.clientY;
    let moved = false;
    let section = live.current.section;
    root.setAttribute('data-scrubbing', '');
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);

    const goTo = (p: number, smooth: boolean) => {
      window.scrollTo({ top: p * live.current.range, behavior: smooth ? 'smooth' : 'instant' });
    };
    const move = (ev: PointerEvent) => {
      if (!moved && Math.abs(ev.clientY - startY) < 4) return;
      moved = true;
      const p = fractionAt(ev.clientY, rect.top, rect.height);
      goTo(p, false);
      place(p);
      const now = sectionAt(live.current.marks, p);
      if (now !== section) {
        section = now;
        if (hapticsEnabled()) vibrate(6);
      }
    };
    const up = (ev: PointerEvent) => {
      target.removeEventListener('pointermove', move);
      target.removeEventListener('pointerup', up);
      target.removeEventListener('pointercancel', up);
      root.removeAttribute('data-scrubbing');
      if (!moved && ev.type === 'pointerup') {
        // A click: to the nearest section if it is within 14px of the press, else to the point pressed.
        let p = fractionAt(ev.clientY, rect.top, rect.height);
        const near = live.current.marks.find((m) => Math.abs(m.at - p) * rect.height < 14);
        if (near) p = near.at;
        const still = motionStill();
        goTo(p, !still);
      }
    };
    const target = e.currentTarget as HTMLElement;
    target.addEventListener('pointermove', move);
    target.addEventListener('pointerup', up);
    target.addEventListener('pointercancel', up);
  }

  return (
    <div
      ref={rootRef}
      className="altimeter"
      aria-hidden
      data-tall={tall ? '' : undefined}
      style={{ '--marks': marks.length } as CSSProperties}
    >
      <div ref={trackRef} className="altimeter__track" onPointerDown={onPointerDown}>
        {marks.map((m, i) => (
          <span
            key={`${i}-${m.label}`}
            data-mark=""
            className="altimeter__mark"
            style={{ '--at': m.at } as CSSProperties}
          >
            <span className="altimeter__label">{m.label}</span>
          </span>
        ))}
        <span ref={dotRef} className="altimeter__dot">
          <span ref={bubbleRef} className="altimeter__bubble" />
        </span>
      </div>
    </div>
  );
}

interface Live {
  range: number;
  marks: AltimeterMark[];
  /** The lit section's index; -2 forces the next placing to light it again. */
  section: number;
}

function progress(live: Live): number {
  return live.range > 0 ? Math.min(1, Math.max(0, window.scrollY / live.range)) : 0;
}

/** Put the dot where the page is (or at `p` while scrubbing), and light the section it is in. */
function placeDot(
  track: HTMLElement | null,
  dot: HTMLElement | null,
  bubble: HTMLElement | null,
  live: Live,
  p = progress(live),
): void {
  if (!track || !dot) return;
  dot.style.setProperty('--p', p.toFixed(4));
  const section = sectionAt(live.marks, p);
  if (section === live.section) return;
  live.section = section;
  for (const [i, el] of [...track.querySelectorAll('[data-mark]')].entries()) {
    el.toggleAttribute('data-current', i === section);
  }
  if (bubble) bubble.textContent = live.marks[section]?.label ?? '';
}

/** A heading's words without a count beside them ("Pictures 232" reads as "Pictures"). */
function headingText(h: HTMLElement): string {
  return [...h.childNodes]
    .map((n) => (n.textContent ?? '').trim())
    .filter((t) => t && !/^[\d\s.,\u0660-\u0669+%]+$/.test(t))
    .join(' ');
}

function sameMarks(a: readonly AltimeterMark[], b: readonly AltimeterMark[]): boolean {
  return a.length === b.length && a.every((m, i) => m.label === b[i]!.label && Math.abs(m.at - b[i]!.at) < 0.002);
}
