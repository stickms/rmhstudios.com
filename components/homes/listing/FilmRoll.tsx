/**
 * RMHHomes, listing: the film roll. The photos are frames on a strip of film: a scroll-snap row with frame numbers
 * and sprocket holes, the frame in view lit, prev/next buttons and a progress ruler. A listing with no photos gets a
 * drawn elevation of its lot code instead. The strip scrolls by hand, by key (it is focusable) and by button.
 */
import { useCallback, useEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { ChevronLeft, ChevronRight } from 'lucide-react';
import { usePhotoAlt } from '@/components/homes/ListingGallery';
import { photoAlt } from '@/lib/homes/photos';
import { LOT_CODES, LOT_FILL_HEX } from '@/lib/homes/lot';
import type { Listing, ListingStatus } from '@/lib/homes/types';
import { motionStill } from '@/lib/appearance/prefs';

type Roll = Pick<Listing, 'images' | 'aiImages' | 'imageAlts' | 'title' | 'propertyType'>;

function useStatusWord(status: ListingStatus): string | null {
  const { t } = useTranslation('c-homes');
  if (status === 'ACTIVE') return null;
  if (status === 'RENTED') return t('status-rented', { defaultValue: 'Rented' });
  if (status === 'SOLD') return t('status-sold', { defaultValue: 'Sold' });
  return t('status-hidden', { defaultValue: 'Hidden' });
}

export function FilmRoll({ listing, status }: { listing: Roll; status: ListingStatus }) {
  const { t } = useTranslation('c-homes');
  const altFor = usePhotoAlt(listing);
  const strip = useRef<HTMLDivElement>(null);
  const [lit, setLit] = useState(0);
  const count = listing.images.length;
  const stamp = useStatusWord(status);

  useEffect(() => {
    const root = strip.current;
    if (!root || count < 2) return;
    const io = new IntersectionObserver(
      (entries) => {
        for (const e of entries) {
          if (e.isIntersecting && e.intersectionRatio > 0.6) setLit(Number((e.target as HTMLElement).dataset.i));
        }
      },
      { root, threshold: [0.6] },
    );
    root.querySelectorAll('[data-i]').forEach((n) => io.observe(n));
    return () => io.disconnect();
  }, [count]);

  const go = useCallback(
    (dir: 1 | -1) => {
      const root = strip.current;
      if (!root) return;
      const target = root.querySelector<HTMLElement>(`[data-i="${Math.max(0, Math.min(count - 1, lit + dir))}"]`);
      target?.scrollIntoView({ behavior: motionStill() ? 'auto' : 'smooth', inline: 'center', block: 'nearest' });
    },
    [count, lit],
  );

  if (count === 0) return <Elevation type={listing.propertyType} title={listing.title} stamp={stamp} />;

  return (
    <section className="lp-roll" aria-label={t('roll-label', { defaultValue: 'Photos' })}>
      <div
        ref={strip}
        className="lp-strip"
        tabIndex={0}
        role="group"
        aria-roledescription={t('roll-role', { defaultValue: 'film strip' })}
        aria-label={t('roll-strip', { defaultValue: '{{count}} photos, scroll sideways', count })}
        onKeyDown={(e) => {
          const rtl = document.documentElement.dir === 'rtl';
          const next = e.key === (rtl ? 'ArrowLeft' : 'ArrowRight');
          const prev = e.key === (rtl ? 'ArrowRight' : 'ArrowLeft');
          if (next || prev) {
            e.preventDefault();
            go(next ? 1 : -1);
          }
        }}
      >
        {listing.images.map((src, i) => {
          const d = photoAlt(listing, i);
          const ai = listing.aiImages.includes(src);
          return (
            <figure key={`${i}-${src}`} data-i={i} className={`lp-frame${i === lit ? ' is-lit' : ''}`}>
              <span className="lp-holes" aria-hidden="true" />
              <div className="lp-img">
                <img src={src} alt={altFor(i)} loading={i < 2 ? 'eager' : 'lazy'} decoding="async" />
                {ai && <span className="lp-ai">{t('ai-image', { defaultValue: 'Made by AI' })}</span>}
                {i === 0 && count > 1 && <span className="lp-cover">{t('cover', { defaultValue: 'Cover' })}</span>}
                {i === 0 && stamp && <span className="lp-stamp">{stamp}</span>}
              </div>
              <figcaption className="lp-cap">
                <b>{String(i + 1).padStart(2, '0')}</b>
                {d.kind === 'described' && (
                  <span dir="auto" aria-hidden="true">
                    {d.text}
                  </span>
                )}
              </figcaption>
              <span className="lp-holes" aria-hidden="true" />
            </figure>
          );
        })}
      </div>
      {count > 1 && (
        <div className="lp-roll-ui">
          <button
            type="button"
            className="lp-step"
            onClick={() => go(-1)}
            disabled={lit === 0}
            aria-label={t('prev-photo', { defaultValue: 'Previous photo' })}
          >
            <ChevronLeft aria-hidden className="lp-flip" />
          </button>
          <div
            className="lp-ruler"
            role="img"
            aria-label={t('photo-n', { defaultValue: 'Photo {{n}} of {{count}}', n: lit + 1, count })}
          >
            {listing.images.map((_, i) => (
              <i key={i} className={i === lit ? 'is-on' : ''} />
            ))}
          </div>
          <button
            type="button"
            className="lp-step"
            onClick={() => go(1)}
            disabled={lit === count - 1}
            aria-label={t('next-photo', { defaultValue: 'Next photo' })}
          >
            <ChevronRight aria-hidden className="lp-flip" />
          </button>
        </div>
      )}
    </section>
  );
}

/** No photos: the lot's elevation, drawn in its Sanborn fill, with a plain line saying there are none. */
function Elevation({ type, title, stamp }: { type: Listing['propertyType']; title: string; stamp: string | null }) {
  const { t } = useTranslation('c-homes');
  const fill = LOT_FILL_HEX[LOT_CODES[type].fill];
  return (
    <section className="lp-elev" aria-label={t('no-photos-label', { defaultValue: 'No photos' })}>
      <svg
        viewBox="0 0 320 150"
        role="img"
        aria-label={t('elevation-alt', { defaultValue: 'A drawing of the lot, not a photo of {{title}}', title })}
      >
        <path d="M0 132H320" stroke="currentColor" strokeWidth="1" />
        <path d="M70 132V62L160 18L250 62V132Z" fill={fill} stroke="currentColor" strokeWidth="2" strokeLinejoin="round" />
        <rect x="143" y="92" width="34" height="40" fill="none" stroke="currentColor" strokeWidth="2" />
        <rect x="94" y="74" width="30" height="26" fill="none" stroke="currentColor" strokeWidth="2" />
        <rect x="196" y="74" width="30" height="26" fill="none" stroke="currentColor" strokeWidth="2" />
      </svg>
      <p>{t('no-photos', { defaultValue: 'No photos yet. This is the lot as the plat codes it.' })}</p>
      {stamp && <span className="lp-stamp">{stamp}</span>}
    </section>
  );
}
