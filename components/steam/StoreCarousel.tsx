import { Children, useCallback, useEffect, useRef, useState, type ReactNode } from 'react';
import { ChevronLeft, ChevronRight } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { motionStill } from '@/lib/core/motion-still';

/**
 * A paged shelf, as the Steam store draws one: a page of capsules, an arrow at each side and a row of pill dots under
 * it. It is a scroller that snaps, so a finger or a trackpad moves it without script; the arrows scroll it by one page.
 * Nothing advances by itself.
 *
 * How many capsules make a page is the stylesheet's call (`--stm-per` per breakpoint, from `per`), so the dots are
 * counted from the scroller's own width and appear once it has been measured.
 */
export function StoreCarousel({ label, per, children }: { label: string; per: 3 | 4; children: ReactNode }) {
  const { t } = useTranslation('games-hub');
  const track = useRef<HTMLUListElement>(null);
  const [pages, setPages] = useState(0);
  const [page, setPage] = useState(0);

  const measure = useCallback(() => {
    const el = track.current;
    if (!el || !el.clientWidth) return;
    const count = Math.max(1, Math.round(el.scrollWidth / el.clientWidth));
    const max = el.scrollWidth - el.clientWidth;
    // scrollLeft counts down from zero in a right-to-left page.
    const at = Math.abs(el.scrollLeft);
    setPages(count);
    setPage(at >= max - 2 ? count - 1 : Math.min(count - 1, Math.round(at / el.clientWidth)));
  }, []);

  useEffect(() => {
    const el = track.current;
    if (!el) return;
    measure();
    const seen = new ResizeObserver(measure);
    seen.observe(el);
    el.addEventListener('scroll', measure, { passive: true });
    return () => {
      seen.disconnect();
      el.removeEventListener('scroll', measure);
    };
  }, [measure]);

  const go = (step: 1 | -1) => {
    const el = track.current;
    if (!el) return;
    const towards = getComputedStyle(el).direction === 'rtl' ? -step : step;
    el.scrollBy({ left: towards * el.clientWidth, behavior: motionStill() ? 'instant' : 'smooth' });
  };

  return (
    <div className="stm-car" data-per={per}>
      <button
        type="button"
        className="stm-car-arrow"
        data-side="back"
        aria-label={t('steam-carousel-back', { defaultValue: '{{shelf}}: previous page', shelf: label })}
        disabled={pages > 0 && page === 0}
        onClick={() => go(-1)}
      >
        <ChevronLeft aria-hidden className="rtl-flip" />
      </button>
      <ul className="stm-car-track" ref={track} aria-label={label}>
        {Children.map(children, (child) => (
          <li>{child}</li>
        ))}
      </ul>
      <button
        type="button"
        className="stm-car-arrow"
        data-side="next"
        aria-label={t('steam-carousel-next', { defaultValue: '{{shelf}}: next page', shelf: label })}
        disabled={pages > 0 && page >= pages - 1}
        onClick={() => go(1)}
      >
        <ChevronRight aria-hidden className="rtl-flip" />
      </button>
      <div className="stm-car-dots" aria-hidden>
        {pages > 1 ? Array.from({ length: pages }, (_, i) => <span key={i} data-on={i === page} />) : null}
      </div>
    </div>
  );
}
