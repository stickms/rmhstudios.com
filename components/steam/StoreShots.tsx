import { useRef, useState } from 'react';
import { ChevronLeft, ChevronRight, Maximize2, X } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import type { StoreShot } from '@/lib/games/store-types';

/**
 * A title's screenshots, as Steam's store page shows them: one large picture with a strip of small ones under it, and
 * the large one opening at full size in a window. Nothing changes by itself. The pictures are plain `<img>`s because
 * each has only the two sizes it is drawn at (`scripts/game-art/store-shots.mjs`), and only the first loads at once. The site's media-reveal script
 * marks each as it loads, which can be before React takes the page over; hence `suppressHydrationWarning`.
 */
export function StoreShots({ shots, title }: { shots: StoreShot[]; title: string }) {
  const { t } = useTranslation('games-hub');
  const [at, setAt] = useState(0);
  const dialog = useRef<HTMLDialogElement>(null);
  const shot = shots[at];
  if (!shot) return null;
  const label = t('steam-shots', { defaultValue: 'Screenshots of {{title}}', title });
  const position = t('steam-shot-position', { defaultValue: '{{n}} of {{total}}', n: at + 1, total: shots.length });
  const go = (step: 1 | -1) => setAt((i) => (i + step + shots.length) % shots.length);

  return (
    <div className="stm-shots" role="group" aria-label={label}>
      <button
        type="button"
        className="stm-shot-main"
        onClick={() => dialog.current?.showModal()}
        aria-label={t('steam-shot-open', { defaultValue: 'View full size: {{alt}}', alt: shot.alt })}
      >
        <img key={shot.src} src={shot.src} alt="" width={1280} height={720} fetchPriority={at === 0 ? 'high' : undefined} decoding="async" suppressHydrationWarning />
        <span className="stm-shot-zoom" aria-hidden>
          <Maximize2 />
        </span>
      </button>
      <ul className="stm-shot-strip">
        {shots.map((s, i) => (
          <li key={s.src}>
            <button
              type="button"
              aria-label={t('steam-shot-show', { defaultValue: 'Screenshot {{n}}: {{alt}}', n: i + 1, alt: s.alt })}
              aria-current={i === at ? 'true' : undefined}
              onClick={() => setAt(i)}
            >
              <img src={s.thumb} alt="" width={240} height={135} loading="lazy" decoding="async" suppressHydrationWarning />
            </button>
          </li>
        ))}
      </ul>

      {/* The browser's own modal: it holds the focus, closes on Escape and gives the focus back. */}
      <dialog
        ref={dialog}
        className="stm-shot-view"
        aria-label={label}
        onKeyDown={(e) => {
          if (e.key !== 'ArrowLeft' && e.key !== 'ArrowRight') return;
          const forward = (e.key === 'ArrowRight') !== (getComputedStyle(e.currentTarget).direction === 'rtl');
          go(forward ? 1 : -1);
        }}
      >
        <img key={shot.src} src={shot.src} alt={shot.alt} width={1280} height={720} loading="lazy" decoding="async" suppressHydrationWarning />
        <div className="stm-shot-view-bar">
          <p aria-live="polite">
            <span className="stm-shot-view-n">{position}</span> <bdi>{shot.alt}</bdi>
          </p>
          {shots.length > 1 ? (
            <>
              <button type="button" className="stm-btn" onClick={() => go(-1)} aria-label={t('steam-shot-previous', { defaultValue: 'Previous screenshot' })}>
                <ChevronLeft aria-hidden className="rtl-flip" />
              </button>
              <button type="button" className="stm-btn" onClick={() => go(1)} aria-label={t('steam-shot-next', { defaultValue: 'Next screenshot' })}>
                <ChevronRight aria-hidden className="rtl-flip" />
              </button>
            </>
          ) : null}
          <button type="button" className="stm-btn" onClick={() => dialog.current?.close()} aria-label={t('steam-shot-close', { defaultValue: 'Close' })}>
            <X aria-hidden />
          </button>
        </div>
      </dialog>
    </div>
  );
}
