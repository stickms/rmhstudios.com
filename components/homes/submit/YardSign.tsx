/**
 * RMHHomes, post a listing: the yard sign. An SVG sign on a stake whose lines are the form's own state: FOR RENT or FOR
 * SALE, the price, the beds and baths, the city, and the poster's name where a painted sign has the phone number. The
 * lettering (Sofia Sans Extra Condensed on a sheet-white face under a survey-red band) is real SVG text, fitted by measuring it, so a long value never leaves the board. It is a picture of the form
 * (`aria-hidden`); a polite, debounced status line says the same facts to a screen reader.
 */
import { useEffect, useLayoutEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import type { ListingType, PropertyType } from '@/lib/homes/types';
import { LOT_CODES, LOT_FILL_HEX } from '@/lib/homes/lot';
import { propertyTypeLabel } from '@/lib/homes/format';
import { currentDocumentLocale, formatNumber } from '@/lib/core/format';

export interface Draft {
  listingType: ListingType;
  /** The Sanborn flag on the sign; none until the form says. */
  propertyType?: PropertyType;
  price: string;
  beds: string;
  baths: string;
  city: string;
  state: string;
  title: string;
  poster: string;
  photos: string[];
}

export const BLANK_DRAFT: Draft = { listingType: 'RENT', propertyType: 'APARTMENT', price: '', beds: '', baths: '', city: '', state: '', title: '', poster: '', photos: [] };

/** One line of lettering that shrinks (from `base`) until it fits `max` wide. */
function FitText({ text, base, min = 22, max, x, y, className, anchor = 'middle' }: { text: string; base: number; min?: number; max: number; x: number; y: number; className?: string; anchor?: 'middle' | 'start' }) {
  const ref = useRef<SVGTextElement>(null);
  const [size, setSize] = useState(base);
  useLayoutEffect(() => {
    const el = ref.current;
    if (!el) return;
    const fit = () => {
      el.setAttribute('font-size', String(base));
      const w = el.getComputedTextLength();
      const next = w > max ? Math.max(min, Math.floor((base * max) / w)) : base;
      // Leave the attribute at the fitted size: React will not rewrite it when the state is already `next`.
      el.setAttribute('font-size', String(next));
      setSize(next);
    };
    fit();
    // The face loads after the first paint (font-display: optional swaps it in late): measure again when it lands.
    const fonts = document.fonts;
    void fonts?.ready.then(fit);
    fonts?.addEventListener('loadingdone', fit);
    return () => fonts?.removeEventListener('loadingdone', fit);
  }, [text, base, min, max]);
  return (
    <text ref={ref} x={x} y={y} textAnchor={anchor} fontSize={size} className={className} style={{ unicodeBidi: 'plaintext' }}>
      {text}
    </text>
  );
}

const usd = (n: number) => formatNumber(n, currentDocumentLocale(), { maximumFractionDigits: 0 });

export function YardSign({ draft, settle = 0 }: { draft: Draft; settle?: number }) {
  const { t } = useTranslation('c-homes');
  const rent = draft.listingType === 'RENT';
  const priceNum = Number(draft.price);
  const hasPrice = Number.isFinite(priceNum) && priceNum > 0;
  const head = rent ? t('sg-for-rent', { defaultValue: 'FOR RENT' }) : t('sg-for-sale', { defaultValue: 'FOR SALE' });
  const price = hasPrice ? `$${usd(priceNum)}` : '$ — — —';
  const mo = rent ? t('sg-per-mo', { defaultValue: '/MO' }) : '';
  const beds = draft.beds === '0' ? t('sg-studio', { defaultValue: 'STUDIO' }) : draft.beds ? t('sg-beds', { defaultValue: '{{n}} BED', n: draft.beds }) : '';
  const baths = draft.baths ? t('sg-baths', { defaultValue: '{{n}} BATH', n: draft.baths }) : '';
  const rooms = [beds, baths].filter(Boolean).join(' / ') || t('sg-rooms-blank', { defaultValue: 'BEDS / BATHS' });
  const place = [draft.city, draft.state].filter(Boolean).join(', ').toUpperCase() || t('sg-place-blank', { defaultValue: 'YOUR CITY' });
  const poster = draft.poster.toUpperCase() || t('sg-poster-blank', { defaultValue: 'YOUR NAME' });
  const title = draft.title.trim().toUpperCase();
  const lot = draft.propertyType ? LOT_CODES[draft.propertyType] : null;
  const typeWord = draft.propertyType ? propertyTypeLabel(draft.propertyType).toUpperCase() : '';
  const blank = (v: boolean) => (v ? ' is-blank' : '');

  const summary = [head.toLowerCase(), hasPrice ? `$${usd(priceNum)}${rent ? ' a month' : ''}` : '', beds, baths, [draft.city, draft.state].filter(Boolean).join(', ')]
    .filter(Boolean)
    .join(', ');
  const [said, setSaid] = useState('');
  useEffect(() => {
    const id = setTimeout(() => setSaid(summary), 600);
    return () => clearTimeout(id);
  }, [summary]);

  return (
    <div className="sg-signwrap">
      <svg viewBox="0 0 400 640" className="sg-svg" aria-hidden="true" focusable="false">
        <g className="sg-stake">
          <rect x="186" y="440" width="28" height="200" />
        </g>
        <g key={settle} className="sg-board">
          <rect x="20" y="16" width="360" height="450" className="sg-boardface" />
          <rect x="20" y="16" width="360" height="104" className="sg-band" />
          <FitText text={head} base={92} min={48} max={320} x={200} y={94} className="sg-head" />
          <FitText text={price} base={124} min={56} max={rent ? 236 : 320} x={rent ? 172 : 200} y={216} className={`sg-price${blank(!hasPrice)}`} />
          {rent && <text x="318" y="216" textAnchor="middle" className="sg-mo">{mo}</text>}
          {lot && (
            <g>
              <rect x="52" y="232" width="26" height="26" fill={LOT_FILL_HEX[lot.fill]} className="sg-flag" />
              <text x="65" y="251" textAnchor="middle" fontSize="16" className="sg-chip-letter">
                {lot.letter}
              </text>
              <text x="88" y="251" fontSize="15" className="sg-flag-word">
                {typeWord}
              </text>
            </g>
          )}
          {title && <FitText text={title} base={16} min={10} max={296} x={52} y={282} anchor="start" className="sg-title" />}
          <FitText text={rooms} base={60} min={28} max={296} x={200} y={346} className={`sg-line${blank(!beds && !baths)}`} />
          <FitText text={place} base={50} min={26} max={296} x={200} y={394} className={`sg-line${blank(!draft.city)}`} />
          <rect x="52" y="408" width="296" height="3" className="sg-rule" />
          <FitText text={poster} base={46} min={24} max={296} x={200} y={452} className={`sg-line${blank(!draft.poster)}`} />
        </g>
        {draft.photos.slice(0, 3).map((src, i) => (
          <g key={`${i}-${src}`} className="sg-taped" transform={`rotate(${[-4, 3, -2][i]} ${[76, 200, 324][i]} 548)`}>
            <rect x={[40, 164, 288][i]} y="512" width="72" height="54" className="sg-photo-frame" />
            <image href={src} x={[43, 167, 291][i]} y="515" width="66" height="48" preserveAspectRatio="xMidYMid slice" />
            <rect x={[64, 188, 312][i]} y="504" width="24" height="12" className="sg-tape" />
          </g>
        ))}
      </svg>
      <p className="hm-vh" role="status" aria-live="polite">
        {said}
      </p>
    </div>
  );
}
