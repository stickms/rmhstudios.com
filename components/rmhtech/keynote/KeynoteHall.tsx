/**
 * "One more thing": the last section of the index, on the keynote stage. Nine photographs of Steve Jobs, from a 1972
 * yearbook to a 2010 keynote, stand on the faces of a ring (CSS 3D: each print is turned `rotateY` around one shared
 * axis, seen through one perspective). The stage pins while the reader scrolls down through the hall and that scroll
 * turns the ring one print at a time; after the last print the stage lets go and the page goes on. A horizontal swipe,
 * a trackpad's sideways scroll or a drag turn it too (they scroll the page, so there is one source of truth), and the
 * two round buttons, the arrow keys, Home, End and a click on a turned print scroll the page to that print's place.
 * When scrolling stops between two prints the page settles on the nearer one. The caption under the stage is
 * announced politely.
 *
 * Cost: one passive scroll listener, attached only while the hall is within a screen of the viewport
 * (IntersectionObserver). A scroll event requests ONE animation frame if none is pending (no loop: the frame requests
 * no successor); the frame reads one rect and writes ONE transform (`rotateY`) on the ring, and sets the current index
 * in state only when it changes. The ring's nine faces are composited layers moved by that one transform; images are
 * mounted for the five faces that can face the reader (the rest are back-face hidden) and kept once seen. The settle
 * is one smooth `scrollTo` on `scrollend` (or 160ms after the last scroll event where `scrollend` is missing). Nothing
 * runs at rest.
 *
 * Still path (`useStill()`: reduced motion or the Globe motion setting Still), and before hydration: no 3D, no pin and
 * no scroll-driven motion. The prints are a flat row that scrolls sideways with snap points, and the buttons and keys
 * step it without animation.
 */
import { useCallback, useEffect, useRef, useState } from 'react';
import type { CSSProperties, KeyboardEvent, PointerEvent as ReactPointerEvent } from 'react';
import { useTranslation } from 'react-i18next';
import { useStill } from '../motion/prefers';
import { PHOTOS, photoImg, type KeynotePhotoId } from './photos';
import './keynote.css';

type Slide = { id: KeynotePhotoId; place: string; alt: string };

/** The nine prints in the order of `HALL_PHOTO_IDS` (hall-ids.ts), which the credits page reads: keep the two in step. */
function useSlides(): Slide[] {
  const { t } = useTranslation('c-rmhtech');
  return [
    {
      id: 'bitmap-1972',
      place: t('keynote.hall.1972.place', { defaultValue: 'Homestead High School yearbook, Cupertino' }),
      alt: t('keynote.hall.1972.alt', {
        defaultValue: 'A teenage Steve Jobs with long hair and a bow tie, printed as a one-bit dither.',
      }),
    },
    {
      id: 'gotfryd-1984',
      place: t('keynote.hall.1984.place', { defaultValue: 'With the first Macintosh, January' }),
      alt: t('keynote.hall.1984.alt', {
        defaultValue: 'Steve Jobs in a suit and tie leaning on a small all-in-one computer, his hands together.',
      }),
    },
    {
      id: 'macworld-2005',
      place: t('keynote.hall.2005.place', { defaultValue: 'On stage at Macworld, San Francisco' }),
      alt: t('keynote.hall.2005.alt', {
        defaultValue: 'Steve Jobs standing alone on a dark stage in a black turtleneck and jeans.',
      }),
    },
    {
      id: 'joi-2007',
      place: t('keynote.hall.2007a.place', { defaultValue: 'In conversation at D5, Carlsbad' }),
      alt: t('keynote.hall.2007a.alt', {
        defaultValue: 'Steve Jobs seated in a leather armchair, mid-sentence, both hands raised.',
      }),
    },
    {
      id: 'wwdc-2007',
      place: t('keynote.hall.2007b.place', { defaultValue: 'Keynote, Worldwide Developers Conference' }),
      alt: t('keynote.hall.2007b.alt', {
        defaultValue: 'Steve Jobs on stage holding a clicker, his other hand open towards the audience.',
      }),
    },
    {
      id: 'talk-portrait-2008',
      place: t('keynote.hall.2008.place', { defaultValue: 'Keynote, Macworld, San Francisco' }),
      alt: t('keynote.hall.2008.alt', {
        defaultValue: 'Steve Jobs standing in a black turtleneck, hands at his sides, a screen behind him.',
      }),
    },
    {
      id: 'headshot-2010',
      place: t('keynote.hall.2010a.place', { defaultValue: 'Keynote, Worldwide Developers Conference' }),
      alt: t('keynote.hall.2010a.alt', {
        defaultValue: 'Steve Jobs smiling broadly, holding up a phone beside his face.',
      }),
    },
    {
      id: 'tablet-2010',
      place: t('keynote.hall.2010b.place', { defaultValue: 'Introducing a tablet, San Francisco' }),
      alt: t('keynote.hall.2010b.alt', {
        defaultValue: 'Steve Jobs holding a tablet computer up in front of his chest with both hands.',
      }),
    },
    {
      id: 'bitmap-2010',
      place: t('keynote.hall.2010c.place', {
        defaultValue: 'The same smile, as the first Macintosh would have drawn it',
      }),
      alt: t('keynote.hall.2010c.alt', {
        defaultValue: 'Steve Jobs smiling, holding up a phone, printed as a one-bit dither.',
      }),
    },
  ];
}

/** Degrees between two faces of the ring: nine prints share the full turn. */
const STEP_DEG = 360 / 9;
/** Faces this many places from the front can face the reader (at most 80 degrees round); the rest show their backs. */
const NEAR = 2;

/** Everything the scroll drive needs, measured on mount and on resize; read by the buttons and the drag. */
type Drive = {
  /** Page scroll position at which the first print is in front, and the scroll length of the whole turn. */
  start: () => number;
  travel: number;
  /** Page scroll length of one face's width, so a drag of one print turns the ring by one print. */
  perPx: number;
  /** A wheel or drag steering the ring holds the settle back until this time (performance.now()). */
  hold: number;
  settle: () => void;
};

export function KeynoteHall() {
  const { t, i18n } = useTranslation('c-rmhtech');
  const slides = useSlides();
  const total = slides.length;
  const still = useStill();
  const [hydrated, setHydrated] = useState(false);
  useEffect(() => setHydrated(true), []);
  const ring = hydrated && !still;
  // The reading direction as laid out (`<html dir>`, set before paint), read after mount.
  const sectionRef = useRef<HTMLElement>(null);
  const [rtl, setRtl] = useState(false);
  useEffect(() => {
    const el = sectionRef.current;
    if (el) setRtl(getComputedStyle(el).direction === 'rtl');
  }, [i18n?.language]);
  const side = rtl ? -1 : 1;

  const [at, setAt] = useState(0);
  const atRef = useRef(0);
  const [seen, setSeen] = useState<ReadonlySet<number>>(() => new Set([0, 1, 2, total - 2, total - 1]));
  const trackRef = useRef<HTMLDivElement>(null);
  const pinRef = useRef<HTMLDivElement>(null);
  const ringRef = useRef<HTMLOListElement>(null);
  const viewRef = useRef<HTMLDivElement>(null);
  const rowRef = useRef<HTMLOListElement>(null);
  const drive = useRef<Drive | null>(null);
  const drag = useRef<{ id: number; x: number; moved: boolean } | null>(null);
  const suppressClick = useRef(false);

  // Mount the images of every face that can face the reader (the ring closes, so the last print stands beside the
  // first), and keep them once seen.
  useEffect(() => {
    setSeen((prev) => {
      let next: Set<number> | null = null;
      for (let k = -NEAR; k <= NEAR; k++) {
        const i = (at + k + total) % total;
        if (!prev.has(i)) (next ??= new Set(prev)).add(i);
      }
      return next ?? prev;
    });
  }, [at, total]);

  // The ring: vertical page scroll turns it. One passive listener while the hall is near; one frame per scroll event.
  useEffect(() => {
    const track = trackRef.current;
    const pin = pinRef.current;
    const el = ringRef.current;
    if (!ring || !track || !pin || !el) return;
    let frame = 0;
    let timer = 0;
    let touching = false;
    const hasScrollEnd = 'onscrollend' in window;
    const pinTop = () => parseFloat(getComputedStyle(pin).top) || 0;
    const d: Drive = {
      start: () => window.scrollY + track.getBoundingClientRect().top - pinTop(),
      travel: 0,
      perPx: 1,
      hold: 0,
      settle: () => {},
    };
    const measure = () => {
      d.travel = Math.max(1, track.offsetHeight - pin.offsetHeight);
      const face = el.firstElementChild as HTMLElement | null;
      d.perPx = face ? d.travel / (total - 1) / Math.max(1, face.offsetWidth) : 1;
    };
    const progress = () => {
      const top = track.getBoundingClientRect().top;
      return Math.min(1, Math.max(0, (pinTop() - top) / d.travel));
    };
    const paint = () => {
      frame = 0;
      const pos = progress() * (total - 1);
      el.style.transform = `rotateY(${(-side * pos * STEP_DEG).toFixed(3)}deg)`;
      const i = Math.round(pos);
      if (i !== atRef.current) {
        atRef.current = i;
        setAt(i);
      }
    };
    // When scrolling stops between two prints, settle on the nearer one (inside the turn only, never at its ends).
    d.settle = () => {
      if (touching || drag.current?.moved || performance.now() < d.hold) return;
      const p = progress();
      if (p <= 0 || p >= 1) return;
      const pos = p * (total - 1);
      const target = Math.round(pos);
      if (Math.abs(pos - target) < 0.02) return;
      window.scrollTo({ top: d.start() + (target / (total - 1)) * d.travel, behavior: 'smooth' });
    };
    const onScroll = () => {
      if (!frame) frame = requestAnimationFrame(paint);
      if (!hasScrollEnd) {
        window.clearTimeout(timer);
        timer = window.setTimeout(d.settle, 160);
      }
    };
    const onEnd = () => d.settle();
    const onTouchStart = () => (touching = true);
    const onTouchEnd = () => {
      touching = false;
      if (!hasScrollEnd) {
        window.clearTimeout(timer);
        timer = window.setTimeout(d.settle, 160);
      }
    };
    let on = false;
    const listen = (yes: boolean) => {
      if (yes === on) return;
      on = yes;
      const m = yes ? 'addEventListener' : 'removeEventListener';
      window[m]('scroll', onScroll, { passive: true } as AddEventListenerOptions);
      if (hasScrollEnd) window[m]('scrollend', onEnd);
      window[m]('touchstart', onTouchStart, { passive: true } as AddEventListenerOptions);
      window[m]('touchend', onTouchEnd, { passive: true } as AddEventListenerOptions);
      window[m]('touchcancel', onTouchEnd, { passive: true } as AddEventListenerOptions);
    };
    const io = new IntersectionObserver(
      ([entry]) => {
        listen(!!entry?.isIntersecting);
        if (entry?.isIntersecting) onScroll();
      },
      { rootMargin: '100% 0px' },
    );
    io.observe(track);
    const ro = new ResizeObserver(() => {
      measure();
      onScroll();
    });
    ro.observe(track);
    ro.observe(pin);
    measure();
    paint();
    drive.current = d;
    return () => {
      listen(false);
      io.disconnect();
      ro.disconnect();
      if (frame) cancelAnimationFrame(frame);
      window.clearTimeout(timer);
      el.style.transform = '';
      drive.current = null;
    };
  }, [ring, side, total]);

  // A sideways trackpad scroll over the stage turns the ring by scrolling the page (passive: nothing to cancel).
  useEffect(() => {
    const view = viewRef.current;
    if (!ring || !view) return;
    let timer = 0;
    const onWheel = (e: WheelEvent) => {
      const d = drive.current;
      if (!d || Math.abs(e.deltaX) <= Math.abs(e.deltaY)) return;
      // each scrollBy ends a scroll of its own, so the settle waits for the gesture, not for the first event
      d.hold = performance.now() + 180;
      window.clearTimeout(timer);
      timer = window.setTimeout(() => drive.current?.settle(), 200);
      window.scrollBy({ top: e.deltaX * side * d.perPx, behavior: 'instant' });
    };
    view.addEventListener('wheel', onWheel, { passive: true });
    return () => {
      view.removeEventListener('wheel', onWheel);
      window.clearTimeout(timer);
    };
  }, [ring, side]);

  // In the flat row, the print across the row's middle is the current one.
  useEffect(() => {
    const row = rowRef.current;
    if (ring || !row) return;
    const items = [...row.children] as HTMLElement[];
    const io = new IntersectionObserver(
      (entries) => {
        for (const e of entries)
          if (e.isIntersecting) {
            const i = items.indexOf(e.target as HTMLElement);
            if (i >= 0) {
              atRef.current = i;
              setAt(i);
            }
          }
      },
      { root: row, rootMargin: '0px -49%', threshold: 0 },
    );
    items.forEach((it) => io.observe(it));
    return () => io.disconnect();
  }, [ring]);

  const go = useCallback(
    (to: number) => {
      const i = Math.max(0, Math.min(total - 1, to));
      if (ring) {
        const d = drive.current;
        if (d) window.scrollTo({ top: d.start() + (i / (total - 1)) * d.travel, behavior: 'smooth' });
        return;
      }
      const item = rowRef.current?.children[i] as HTMLElement | undefined;
      item?.scrollIntoView({ inline: 'center', block: 'nearest', behavior: 'instant' });
      atRef.current = i;
      setAt(i);
    },
    [ring, total],
  );

  // Arrow keys move focus with the front print, so the one print in the tab order is always the one in front.
  useEffect(() => {
    const host = ring ? viewRef.current : rowRef.current;
    if (host && host.contains(document.activeElement))
      host.querySelector<HTMLElement>('[data-front] button')?.focus({ preventScroll: true });
  }, [at, ring]);

  const onKey = (e: KeyboardEvent) => {
    const fwd = rtl ? 'ArrowLeft' : 'ArrowRight';
    const back = rtl ? 'ArrowRight' : 'ArrowLeft';
    if (e.key === fwd) go(atRef.current + 1);
    else if (e.key === back) go(atRef.current - 1);
    else if (e.key === 'Home') go(0);
    else if (e.key === 'End') go(total - 1);
    else return;
    e.preventDefault();
  };

  // A drag across the stage turns the ring by scrolling the page; a vertical touch still scrolls (touch-action: pan-y).
  const onDown = (e: ReactPointerEvent) => {
    if (!ring || (e.pointerType === 'mouse' && e.button !== 0)) return;
    drag.current = { id: e.pointerId, x: e.clientX, moved: false };
  };
  const onMove = (e: ReactPointerEvent) => {
    const g = drag.current;
    const d = drive.current;
    if (!g || !d || g.id !== e.pointerId) return;
    const dx = e.clientX - g.x;
    if (!g.moved) {
      if (Math.abs(dx) < 6) return;
      g.moved = true;
      (e.currentTarget as HTMLElement).setPointerCapture?.(e.pointerId);
    }
    g.x = e.clientX;
    window.scrollBy({ top: -dx * side * d.perPx, behavior: 'instant' });
  };
  const onUp = (e: ReactPointerEvent) => {
    const g = drag.current;
    if (!g || g.id !== e.pointerId) return;
    drag.current = null;
    if (g.moved) {
      suppressClick.current = true;
      window.setTimeout(() => (suppressClick.current = false), 0);
      drive.current?.settle();
    }
  };
  const onCancel = () => {
    drag.current = null;
    drive.current?.settle();
  };

  const cur = slides[at]!;
  const photo = PHOTOS[cur.id];

  const faces = slides.map((s, i) => {
    const p = PHOTOS[s.id];
    const front = i === at;
    const mounted = !ring || seen.has(i);
    return (
      <li
        key={s.id}
        className="kn-face"
        data-front={front ? '' : undefined}
        style={ring ? { transform: `rotateY(${side * i * STEP_DEG}deg) translateZ(var(--kn-r))` } : undefined}
        aria-current={front ? 'true' : undefined}
      >
        {/* ui-handrolled-ok: a print on the ring is the control that brings it to the front; drawn by keynote.css */}
        <button
          type="button"
          className="kn-print"
          data-bitmap={p.bitmap ? '' : undefined}
          onClick={() => {
            if (!suppressClick.current) go(i);
          }}
          tabIndex={front ? 0 : -1}
          aria-label={t('keynote.hall.show', {
            defaultValue: '{{year}}: {{place}}',
            year: p.year,
            place: s.place,
          })}
        >
          {mounted ? (
            <img
              {...photoImg(s.id)}
              sizes="(min-width: 900px) 300px, 50vw"
              alt={s.alt}
              loading="lazy"
              decoding="async"
              draggable={false}
            />
          ) : null}
        </button>
      </li>
    );
  });

  return (
    <section ref={sectionRef} className="kn-hall" aria-labelledby="kn-hall-h" data-mode={ring ? 'ring' : 'row'}>
      <div className="kn-hall-head">
        <p className="kn-hall-kicker">{t('keynote.hall.kicker', { defaultValue: 'One more thing' })}</p>
        <h2 id="kn-hall-h" className="kn-hall-title">
          {t('keynote.hall.title', { defaultValue: 'The keynote, 1972 to 2010.' })}
        </h2>
        <p className="kn-hall-lede">
          {t('keynote.hall.lede', {
            defaultValue:
              'Nine photographs in black and white. The archive is printed as the first Macintosh drew a picture, one bit at a time with Bill Atkinson’s dither; the stage is printed as silver.',
          })}
        </p>
      </div>
      <div ref={trackRef} className="kn-track" style={{ '--kn-n': total } as CSSProperties}>
        <div ref={pinRef} className="kn-pin">
          <div
            ref={viewRef}
            className="kn-stage"
            role="group"
            aria-roledescription={t('keynote.hall.carousel', { defaultValue: 'carousel' })}
            aria-label={t('keynote.hall.label', { defaultValue: 'Photographs of Steve Jobs' })}
            onKeyDown={onKey}
            onPointerDown={onDown}
            onPointerMove={onMove}
            onPointerUp={onUp}
            onPointerCancel={onCancel}
          >
            {ring ? (
              <div className="kn-axis">
                <ol ref={ringRef} className="kn-ring">
                  {faces}
                </ol>
              </div>
            ) : (
              <ol ref={rowRef} className="kn-row">
                {faces}
              </ol>
            )}
          </div>
          <div className="kn-bar">
            {/* ui-handrolled-ok: the hall's two round controls, drawn by keynote.css in the stage's fixed inks */}
            <button type="button" className="kn-round" onClick={() => go(at - 1)} disabled={at === 0}>
              <span aria-hidden="true">{rtl ? '→' : '←'}</span>
              <span className="ai-sr">{t('keynote.hall.prev', { defaultValue: 'Earlier photograph' })}</span>
            </button>
            <p className="kn-caption" aria-live="polite">
              <span className="kn-year">{photo.year}</span>
              <span className="kn-place">{cur.place}</span>
              <span className="kn-count">
                {t('keynote.hall.position', { defaultValue: '{{n}} of {{total}}', n: at + 1, total })}
              </span>
            </p>
            {/* ui-handrolled-ok: the hall's two round controls, drawn by keynote.css in the stage's fixed inks */}
            <button type="button" className="kn-round" onClick={() => go(at + 1)} disabled={at === total - 1}>
              <span aria-hidden="true">{rtl ? '←' : '→'}</span>
              <span className="ai-sr">{t('keynote.hall.next', { defaultValue: 'Later photograph' })}</span>
            </button>
          </div>
        </div>
      </div>
    </section>
  );
}
