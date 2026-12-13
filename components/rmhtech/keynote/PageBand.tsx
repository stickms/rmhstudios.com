/**
 * The band at the foot of every page but the index: one photograph of Steve Jobs on the keynote stage beside one thing
 * he said that bears on the page, with where and when he said it. The print is behind glass and leans towards the
 * pointer in 3D (a mouse only; two CSS variables written once a frame while the pointer moves, nothing at rest). The
 * index has its own opening and hall (Memorial, KeynoteHall).
 *
 * Still path: the print stands square. Every quotation is his own words, from the source named under it.
 */
import { useEffect, useRef } from 'react';
import { useRouterState } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { pageFor, type AiPageId } from '../registry';
import { useStill } from '../motion/prefers';
import { PHOTOS, photoImg, type KeynotePhotoId } from './photos';
import './keynote.css';

type Band = { photo: KeynotePhotoId; quote: string; cite: string; alt: string };

/**
 * The photograph and quote at the foot of each page, by page; the credits page reads which page shows which print.
 * Literal `t()` calls, one band per page, so the extractor finds every key.
 */
export function useBands(): Partial<Record<AiPageId, Band>> {
  const { t } = useTranslation('c-rmhtech');
  const stage = t('keynote.band.alt-stage', { defaultValue: 'Steve Jobs on a keynote stage, in black and white.' });
  return {
    models: {
      photo: 'talk-portrait-2008',
      quote: t('keynote.band.models.quote', {
        defaultValue:
          '“You have to work hard to get your thinking clean to make it simple.”',
      }),
      cite: t('keynote.band.models.cite', { defaultValue: 'BusinessWeek, 1998' }),
      alt: stage,
    },
    model: {
      photo: 'bitmap-1984',
      quote: t('keynote.band.model.quote', {
        defaultValue: '“Design is not just what it looks like and feels like. Design is how it works.”',
      }),
      cite: t('keynote.band.model.cite', { defaultValue: 'The New York Times Magazine, 2003' }),
      alt: t('keynote.band.alt-1984', {
        defaultValue: 'Steve Jobs with the first Macintosh in 1984, printed as a one-bit dither.',
      }),
    },
    simulations: {
      photo: 'wraps-up-2007',
      quote: t('keynote.band.simulations.quote', { defaultValue: '“Real artists ship.”' }),
      cite: t('keynote.band.simulations.cite', { defaultValue: 'To the Macintosh team, 1983' }),
      alt: stage,
    },
    simulation: {
      photo: 'leopard-2008',
      quote: t('keynote.band.simulation.quote', {
        defaultValue:
          '“If you do something and it turns out pretty good, then you should go do something else wonderful, not dwell on it for too long. Just figure out what’s next.”',
      }),
      cite: t('keynote.band.simulation.cite', { defaultValue: 'NBC Nightly News, 2006' }),
      alt: stage,
    },
    emulator: {
      photo: 'macworld-2005',
      quote: t('keynote.band.emulator.quote', {
        defaultValue: '“It’s not a faith in technology. It’s faith in people.”',
      }),
      cite: t('keynote.band.emulator.cite', { defaultValue: 'Rolling Stone, 1994' }),
      alt: stage,
    },
    method: {
      photo: 'wwdc-2007',
      quote: t('keynote.band.method.quote', {
        defaultValue: '“Quality is more important than quantity. One home run is much better than two doubles.”',
      }),
      cite: t('keynote.band.method.cite', { defaultValue: 'BusinessWeek, 2006' }),
      alt: stage,
    },
    ledger: {
      photo: 'lasica-2007',
      quote: t('keynote.band.ledger.quote', {
        defaultValue: '“You can’t connect the dots looking forward; you can only connect them looking backwards.”',
      }),
      cite: t('keynote.band.ledger.cite', { defaultValue: 'Commencement address, Stanford, 2005' }),
      alt: stage,
    },
    compute: {
      photo: 'tablet-2010',
      quote: t('keynote.band.compute.quote', { defaultValue: '“Focusing is about saying no.”' }),
      cite: t('keynote.band.compute.cite', { defaultValue: 'Worldwide Developers Conference, 1997' }),
      alt: stage,
    },
    neuromorphic: {
      photo: 'gotfryd-1984',
      quote: t('keynote.band.neuromorphic.quote', {
        defaultValue: '“Everything around you that you call life was made up by people that were no smarter than you.”',
      }),
      cite: t('keynote.band.neuromorphic.cite', { defaultValue: 'Santa Clara Valley Historical Association, 1994' }),
      alt: t('keynote.band.alt-mac', {
        defaultValue: 'Steve Jobs in a suit leaning on the first Macintosh in 1984, in black and white.',
      }),
    },
    ethics: {
      photo: 'headshot-2010',
      quote: t('keynote.band.ethics.quote', {
        defaultValue:
          '“It’s technology married with liberal arts, married with the humanities, that yields us the result that makes our heart sing.”',
      }),
      cite: t('keynote.band.ethics.cite', { defaultValue: 'Introducing the second iPad, 2011' }),
      alt: t('keynote.band.alt-2010', {
        defaultValue: 'Steve Jobs smiling and holding up a phone, in black and white.',
      }),
    },
    'open-problems': {
      photo: 'bitmap-1972',
      quote: t('keynote.band.open-problems.quote', { defaultValue: '“Stay hungry. Stay foolish.”' }),
      cite: t('keynote.band.open-problems.cite', {
        defaultValue: 'Commencement address, Stanford, 2005, after the Whole Earth Catalog',
      }),
      alt: t('keynote.band.alt-1972', { defaultValue: 'A teenage Steve Jobs in 1972, printed as a one-bit dither.' }),
    },
    careers: {
      photo: 'joi-2007',
      quote: t('keynote.band.careers.quote', {
        defaultValue: '“The only way to do great work is to love what you do.”',
      }),
      cite: t('keynote.band.careers.cite', { defaultValue: 'Commencement address, Stanford, 2005' }),
      alt: t('keynote.band.alt-chair', {
        defaultValue: 'Steve Jobs seated in a leather armchair, mid-sentence, in black and white.',
      }),
    },
    contact: {
      photo: 'bitmap-2010',
      quote: t('keynote.band.contact.quote', {
        defaultValue: '“Your time is limited, so don’t waste it living someone else’s life.”',
      }),
      cite: t('keynote.band.contact.cite', { defaultValue: 'Commencement address, Stanford, 2005' }),
      alt: t('keynote.band.alt-2010-bitmap', {
        defaultValue: 'Steve Jobs smiling and holding up a phone, printed as a one-bit dither.',
      }),
    },
  };
}

export function PageBand() {
  const { t } = useTranslation('c-rmhtech');
  const pathname = useRouterState({ select: (s) => s.location.pathname });
  const id = pageFor(pathname)?.page.id;
  const bands = useBands();
  const band = id ? bands[id] : undefined;
  const still = useStill();
  const frame = useRef<HTMLDivElement>(null);

  // The lean: the print turns up to 9 degrees towards a mouse over it, and its glare follows. One rAF per move.
  useEffect(() => {
    const el = frame.current;
    if (!el || still) return;
    let raf = 0;
    let nx = 0;
    let ny = 0;
    const write = () => {
      raf = 0;
      el.style.setProperty('--kn-rx', `${(-ny * 9).toFixed(2)}deg`);
      el.style.setProperty('--kn-ry', `${(nx * 9).toFixed(2)}deg`);
      el.style.setProperty('--kn-gx', `${(50 + nx * 60).toFixed(1)}%`);
    };
    const move = (e: globalThis.PointerEvent) => {
      if (e.pointerType !== 'mouse') return;
      const r = el.getBoundingClientRect();
      nx = (e.clientX - r.left) / r.width - 0.5;
      ny = (e.clientY - r.top) / r.height - 0.5;
      if (!raf) raf = requestAnimationFrame(write);
    };
    const leave = () => {
      nx = 0;
      ny = 0;
      if (!raf) raf = requestAnimationFrame(write);
    };
    el.addEventListener('pointermove', move);
    el.addEventListener('pointerleave', leave);
    return () => {
      el.removeEventListener('pointermove', move);
      el.removeEventListener('pointerleave', leave);
      if (raf) cancelAnimationFrame(raf);
    };
  }, [still, band?.photo]);

  if (!band) return null;
  const p = PHOTOS[band.photo];
  const wide = p.w > p.h;
  return (
    <aside
      className="kn-band"
      data-wide={wide ? '' : undefined}
      aria-label={t('keynote.band.label', { defaultValue: 'In memory of Steve Jobs' })}
    >
      <div className="kn-band-in">
        <figure className="kn-band-fig">
          <div ref={frame} className="kn-band-frame">
            <div className="kn-band-print" data-bitmap={p.bitmap ? '' : undefined}>
              <img
                {...photoImg(band.photo)}
                sizes={wide ? '(min-width: 900px) 560px, 92vw' : '(min-width: 900px) 360px, 70vw'}
                alt={band.alt}
                loading="lazy"
                decoding="async"
              />
            </div>
          </div>
          <figcaption className="kn-band-credit">{p.year}</figcaption>
        </figure>
        <blockquote className="kn-band-quote">
          <p>{band.quote}</p>
          <footer>
            <span className="kn-band-who">Steve Jobs</span> <cite>{band.cite}</cite>
          </footer>
        </blockquote>
      </div>
    </aside>
  );
}
