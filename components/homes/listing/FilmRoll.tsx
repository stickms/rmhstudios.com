/**
 * RMHHomes, listing: the film roll. The photos are frames on a strip of film: a scroll-snap row with frame numbers
 * and sprocket holes, the frame in view lit, prev/next buttons and a progress ruler. A listing with no photos gets a
 * drawn elevation of its lot code instead. The strip scrolls by hand, by key (it is focusable) and by button.
 */
import { useCallback, useEffect, useRef, useState } from 'react';
import type { ReactNode } from 'react';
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

/** The strip always carries at least this many frames, so it runs past the page edge. */
const MIN_FRAMES = 3;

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
                <FramePhoto
                  src={src}
                  alt={altFor(i)}
                  eager={i < 2}
                  type={listing.propertyType}
                  fallbackLabel={t('photo-failed-atlas', { defaultValue: 'The photo did not load. This is the lot as the atlas draws it.' })}
                />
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
        {/* One or two photos leave the strip short: the rest of the roll is unexposed film, numbered and perforated. */}
        {Array.from({ length: Math.max(0, MIN_FRAMES - count) }, (_, k) => (
          <figure key={`blank-${k}`} className="lp-frame lp-blank" aria-hidden="true">
            <span className="lp-holes" />
            <div className="lp-img" />
            <figcaption className="lp-cap">
              <b>{String(count + k + 1).padStart(2, '0')}</b>
            </figcaption>
            <span className="lp-holes" />
          </figure>
        ))}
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

/**
 * One photo in its frame. A photo that fails (a deleted upload, a dead URL, a seed path) is never left to the browser's
 * broken-image glyph: the frame shows the drawn elevation of the lot instead, and says why in text.
 */
export function FramePhoto({
  src,
  alt,
  eager,
  type,
  fallbackLabel,
  empty = false,
}: {
  src: string;
  alt: string;
  eager: boolean;
  type: Listing['propertyType'];
  fallbackLabel: string;
  /** No photo at all: draw the elevation straight away. */
  empty?: boolean;
}) {
  const [failed, setFailed] = useState(false);
  const ref = useRef<HTMLImageElement>(null);
  useEffect(() => {
    setFailed(false);
    // A load that failed before hydration never fires `onError` on the client.
    const img = ref.current;
    if (img && img.complete && img.naturalWidth === 0) setFailed(true);
  }, [src]);
  if (failed || empty) {
    return (
      <div className="lp-img-fail" role={alt ? 'img' : undefined} aria-label={alt || undefined} aria-hidden={alt ? undefined : true}>
        <ElevationDrawing type={type} />
        {fallbackLabel && <span className="lp-img-fail-note" aria-hidden="true">{fallbackLabel}</span>}
      </div>
    );
  }
  return <img ref={ref} src={src} alt={alt} loading={eager ? 'eager' : 'lazy'} decoding="async" onError={() => setFailed(true)} />;
}

/** The lot as a line drawing in its Sanborn fill: the shape follows the property type. */
function ElevationDrawing({ type }: { type: Listing['propertyType'] }): ReactNode {
  const fill = LOT_FILL_HEX[LOT_CODES[type].fill];
  const stroke = { stroke: 'currentColor', strokeWidth: 2, fill: 'none', strokeLinejoin: 'round' as const };
  let body: ReactNode;
  if (type === 'APARTMENT') {
    body = (
      <>
        <path d="M80 132V30H240V132Z" fill={fill} stroke="currentColor" strokeWidth="2" />
        {[0, 1, 2].flatMap((r) => [0, 1, 2].map((c) => <rect key={`${r}${c}`} x={98 + c * 48} y={42 + r * 28} width="26" height="16" {...stroke} />))}
        <rect x="148" y="108" width="24" height="24" {...stroke} />
      </>
    );
  } else if (type === 'CONDO') {
    body = (
      <>
        <path d="M60 132V50H260V132Z" fill={fill} stroke="currentColor" strokeWidth="2" />
        {[0, 1, 2, 3].map((c) => <rect key={c} x={78 + c * 46} y="66" width="28" height="22" {...stroke} />)}
        <rect x="146" y="102" width="28" height="30" {...stroke} />
      </>
    );
  } else if (type === 'TOWNHOUSE') {
    body = (
      <>
        {[0, 1, 2].map((k) => (
          <g key={k}>
            <path d={`M${50 + k * 74} 132V70L${87 + k * 74} 40L${124 + k * 74} 70V132Z`} fill={fill} stroke="currentColor" strokeWidth="2" strokeLinejoin="round" />
            <rect x={77 + k * 74} y="98" width="20" height="34" {...stroke} />
            <rect x={65 + k * 74} y="72" width="14" height="14" {...stroke} />
            <rect x={95 + k * 74} y="72" width="14" height="14" {...stroke} />
          </g>
        ))}
      </>
    );
  } else if (type === 'ROOM') {
    body = (
      <>
        <path d="M70 132V32H250V132Z" fill={fill} stroke="currentColor" strokeWidth="2" />
        <rect x="132" y="56" width="56" height="48" {...stroke} />
        <path d="M160 56V104M132 80H188" stroke="currentColor" strokeWidth="1.5" />
      </>
    );
  } else {
    body = (
      <>
        <path d="M70 132V62L160 18L250 62V132Z" fill={fill} stroke="currentColor" strokeWidth="2" strokeLinejoin="round" />
        <path d="M214 40V24H228V52" {...stroke} />
        <rect x="143" y="92" width="34" height="40" {...stroke} />
        <rect x="94" y="74" width="30" height="26" {...stroke} />
        <rect x="196" y="74" width="30" height="26" {...stroke} />
      </>
    );
  }
  return (
    <svg viewBox="0 0 320 150" aria-hidden="true" focusable="false" className="lp-elev-svg">
      <path d="M0 132H320" stroke="currentColor" strokeWidth="1" />
      {body}
    </svg>
  );
}

/** No photos: the lot's elevation, drawn in its Sanborn fill, with a plain line saying there are none. */
function Elevation({ type, title, stamp }: { type: Listing['propertyType']; title: string; stamp: string | null }) {
  const { t } = useTranslation('c-homes');
  return (
    <section className="lp-elev" aria-label={t('no-photos-label', { defaultValue: 'No photos' })}>
      <div role="img" aria-label={t('elevation-alt', { defaultValue: 'A drawing of the lot, not a photo of {{title}}', title })}>
        <ElevationDrawing type={type} />
      </div>
      <p>{t('no-photos-atlas', { defaultValue: 'No photo yet. This is the lot as the atlas draws it.' })}</p>
      {stamp && <span className="lp-stamp">{stamp}</span>}
    </section>
  );
}
