/**
 * The releases row's previous and next acts (Explore, games and apps): from 1024px with a fine pointer a mouse cannot
 * swipe the sideways row, so two round 44px acts beside "See all" scroll it by its own width. On touch they are not
 * drawn (the stylesheet hides them, which also takes them out of the accessibility tree) and the row swipes.
 *
 * They also mark the row's ends on it (`data-start`, `data-end`), so the inline-end fade shows only while there is more
 * to see, and an act at an end is disabled. One passive scroll listener on the row; nothing runs at rest.
 */
import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { ChevronLeft, ChevronRight } from 'lucide-react';
import { IconButton } from '@/components/ui/icon-button';
import { motionStill } from '@/lib/appearance/prefs';

export function ArtRowArrows({ rowId }: { rowId: string }) {
  const { t } = useTranslation('site');
  const [ends, setEnds] = useState({ start: true, end: false });

  useEffect(() => {
    const row = document.getElementById(rowId);
    if (!row) return undefined;
    const measure = () => {
      const at = Math.abs(row.scrollLeft);
      const start = at <= 2;
      const end = at + row.clientWidth >= row.scrollWidth - 2;
      row.toggleAttribute('data-start', start);
      row.toggleAttribute('data-end', end);
      setEnds((prev) => (prev.start === start && prev.end === end ? prev : { start, end }));
    };
    measure();
    row.addEventListener('scroll', measure, { passive: true });
    const ro = typeof ResizeObserver !== 'undefined' ? new ResizeObserver(measure) : null;
    ro?.observe(row);
    return () => {
      row.removeEventListener('scroll', measure);
      ro?.disconnect();
    };
  }, [rowId]);

  const go = (dir: 1 | -1) => {
    const row = document.getElementById(rowId);
    if (!row) return;
    const rtl = getComputedStyle(row).direction === 'rtl';
    const reduce = motionStill();
    row.scrollBy({ left: dir * (rtl ? -1 : 1) * row.clientWidth * 0.9, behavior: reduce ? 'auto' : 'smooth' });
  };

  return (
    <span className="xs-arrows">
      <IconButton
        icon={ChevronLeft}
        variant="default"
        size="icon"
        className="rtl:[&_svg]:-scale-x-100"
        label={t('explore-row-previous', { defaultValue: 'Previous' })}
        aria-controls={rowId}
        disabled={ends.start}
        onClick={() => go(-1)}
      />
      <IconButton
        icon={ChevronRight}
        variant="default"
        size="icon"
        className="rtl:[&_svg]:-scale-x-100"
        label={t('explore-row-next', { defaultValue: 'Next' })}
        aria-controls={rowId}
        disabled={ends.end}
        onClick={() => go(1)}
      />
    </span>
  );
}
