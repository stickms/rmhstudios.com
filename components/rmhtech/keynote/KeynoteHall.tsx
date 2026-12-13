/**
 * "One more thing": the last section of the index, on the keynote stage. A Cover Flow of photographs of Steve Jobs, from
 * a 1972 yearbook to a 2010 keynote: the one in front faces the reader, the rest turn away on either side in CSS 3D, each
 * standing on its own reflection. Arrow keys, the two gel buttons, a click on a turned print or a horizontal swipe bring
 * the next one forward; the caption under the stage is announced politely.
 *
 * Cost: transforms only (the prints are composited layers), 600ms per move on the keynote's dissolve curve, nothing at
 * rest. Still path: the same prints and controls, moved without a transition (shell.css, the Still flags).
 */
import { useCallback, useEffect, useRef, useState } from 'react';
import type { KeyboardEvent, PointerEvent } from 'react';
import { useTranslation } from 'react-i18next';
import { PHOTOS, photoImg, type KeynotePhotoId } from './photos';
import './keynote.css';

type Slide = { id: KeynotePhotoId; place: string; alt: string };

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

/** Where a print stands, `d` places from the front: the front one forward and square, the rest turned away. */
function placement(d: number, rtl: boolean): string {
  if (d === 0) return 'translate3d(-50%, 0, 120px) rotateY(0deg)';
  const side = (d > 0 ? 1 : -1) * (rtl ? -1 : 1);
  const n = Math.abs(d);
  const x = side * (58 + (n - 1) * 22);
  return `translate3d(calc(-50% + ${x}%), 0, ${-n * 40}px) rotateY(${-side * 62}deg)`;
}

export function KeynoteHall() {
  const { t, i18n } = useTranslation('c-rmhtech');
  const slides = useSlides();
  const [at, setAt] = useState(1);
  const drag = useRef<{ x: number; id: number } | null>(null);
  const flow = useRef<HTMLDivElement>(null);
  const rtl = i18n?.dir?.() === 'rtl';
  const go = useCallback((i: number) => setAt(Math.max(0, Math.min(slides.length - 1, i))), [slides.length]);
  const cur = slides[at]!;
  // Arrow keys move focus with the front print, so the one control in the tab order is always the one in front.
  useEffect(() => {
    const el = flow.current;
    if (el && el.contains(document.activeElement))
      el.querySelector<HTMLElement>('[data-front] button')?.focus({ preventScroll: true });
  }, [at]);
  const photo = PHOTOS[cur.id];

  const onKey = (e: KeyboardEvent) => {
    const fwd = rtl ? 'ArrowLeft' : 'ArrowRight';
    const back = rtl ? 'ArrowRight' : 'ArrowLeft';
    if (e.key === fwd) go(at + 1);
    else if (e.key === back) go(at - 1);
    else if (e.key === 'Home') go(0);
    else if (e.key === 'End') go(slides.length - 1);
    else return;
    e.preventDefault();
  };
  const onDown = (e: PointerEvent) => {
    drag.current = { x: e.clientX, id: e.pointerId };
  };
  const onUp = (e: PointerEvent) => {
    const d = drag.current;
    drag.current = null;
    if (!d || d.id !== e.pointerId) return;
    const dx = e.clientX - d.x;
    if (Math.abs(dx) < 40) return;
    go(at + (dx < 0 !== rtl ? 1 : -1));
  };

  return (
    <section className="kn-hall" aria-labelledby="kn-hall-h">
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
      <div
        ref={flow}
        className="kn-flow"
        role="group"
        aria-roledescription={t('keynote.hall.carousel', { defaultValue: 'carousel' })}
        aria-label={t('keynote.hall.label', { defaultValue: 'Photographs of Steve Jobs' })}
        onKeyDown={onKey}
        onPointerDown={onDown}
        onPointerUp={onUp}
        onPointerCancel={() => (drag.current = null)}
      >
        <ol className="kn-flow-stage">
          {slides.map((s, i) => {
            const d = i - at;
            const p = PHOTOS[s.id];
            return (
              <li
                key={s.id}
                className="kn-flow-item"
                data-front={d === 0 ? '' : undefined}
                data-wide={p.w > p.h ? '' : undefined}
                style={{ transform: placement(d, rtl), zIndex: 50 - Math.abs(d) }}
                aria-current={d === 0 ? 'true' : undefined}
              >
                {/* ui-handrolled-ok: a print on the stage is the control that brings it forward; drawn by keynote.css */}
                <button
                  type="button"
                  className="kn-flow-print"
                  data-bitmap={p.bitmap ? '' : undefined}
                  onClick={() => go(i)}
                  tabIndex={d === 0 ? 0 : -1}
                  aria-label={t('keynote.hall.show', {
                    defaultValue: '{{year}}: {{place}}',
                    year: p.year,
                    place: s.place,
                  })}
                >
                  <img
                    {...photoImg(s.id)}
                    sizes="(min-width: 900px) 320px, 46vw"
                    alt={s.alt}
                    loading="lazy"
                    decoding="async"
                    draggable={false}
                  />
                </button>
              </li>
            );
          })}
        </ol>
      </div>
      <div className="kn-flow-bar">
        {/* ui-handrolled-ok: the hall's two gel controls, drawn by keynote.css in the stage's fixed inks */}
        <button type="button" className="kn-round" onClick={() => go(at - 1)} disabled={at === 0}>
          <span aria-hidden="true">{rtl ? '→' : '←'}</span>
          <span className="ai-sr">{t('keynote.hall.prev', { defaultValue: 'Earlier photograph' })}</span>
        </button>
        <p className="kn-flow-caption" aria-live="polite">
          <span className="kn-flow-year">{photo.year}</span>
          <span className="kn-flow-place">{cur.place}</span>
          <span className="kn-flow-credit">
            {t('keynote.hall.credit', { defaultValue: 'Photograph: {{credit}}', credit: photo.credit })}
          </span>
          <span className="ai-sr">
            {t('keynote.hall.position', { defaultValue: '{{n}} of {{total}}', n: at + 1, total: slides.length })}
          </span>
        </p>
        {/* ui-handrolled-ok: the hall's two gel controls, drawn by keynote.css in the stage's fixed inks */}
        <button type="button" className="kn-round" onClick={() => go(at + 1)} disabled={at === slides.length - 1}>
          <span aria-hidden="true">{rtl ? '←' : '→'}</span>
          <span className="ai-sr">{t('keynote.hall.next', { defaultValue: 'Later photograph' })}</span>
        </button>
      </div>
    </section>
  );
}
