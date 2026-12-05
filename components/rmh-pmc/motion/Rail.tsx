import { useEffect, useRef } from 'react';
import { PmcLink } from '../shared';
import type { PmcTo } from '../shared';
import { useTranslation } from 'react-i18next';
import { MEDIA } from '../media';
import type { PmcMediaId } from '../media';
import { hasFinePointer, prefersReducedMotion } from './prefers';

export interface RailItem {
  href: PmcTo;
  media: PmcMediaId;
  title: string;
  line: string;
}

function RailPanel({ item }: { item: RailItem }) {
  const m = MEDIA[item.media];
  const vid = useRef<HTMLVideoElement>(null);
  const play = () => {
    const v = vid.current;
    if (v && hasFinePointer() && !prefersReducedMotion()) void v.play().catch(() => {});
  };
  const stop = () => vid.current?.pause();
  return (
    <PmcLink
      to={item.href}
      className="rail-panel"
      onPointerEnter={play}
      onPointerLeave={stop}
      onFocus={play}
      onBlur={stop}
      draggable={false}
    >
      <img className="rail-poster" src={m.poster} alt="" loading="lazy" decoding="async" draggable={false} onError={(e) => (e.currentTarget.hidden = true)} suppressHydrationWarning />
      {m.video ? (
        <video
          ref={vid}
          className="rail-video"
          src={m.video}
          muted
          loop
          playsInline
          preload="none"
          aria-hidden="true"
          onError={(e) => (e.currentTarget.hidden = true)}
        />
      ) : null}
      <span className="rail-dim" aria-hidden="true" />
      <span className="rail-copy">
        <span className="t-heading">{item.title}</span>
        <span className="t-body">{item.line}</span>
      </span>
    </PmcLink>
  );
}

/**
 * A horizontal rail of tall panels. The native scroller (with scroll-snap) is
 * always there, so touch, trackpad, keyboard and no-JS all work; a fine pointer
 * additionally gets drag-to-scroll and a "Drag" cursor. Hovering a panel plays
 * its footage (fine pointer only).
 */
export function Rail({ items, className = '' }: { items: RailItem[]; className?: string }) {
  const { t } = useTranslation('c-rmh-pmc');
  const scroller = useRef<HTMLDivElement>(null);
  const drag = useRef({ down: false, x: 0, left: 0, moved: 0 });

  // Vertical wheel scrolls the rail sideways while it can still move that way,
  // then lets the page scroll. Horizontal-dominant input (trackpads) is left
  // to the browser. Needs a non-passive native listener to preventDefault.
  useEffect(() => {
    const el = scroller.current;
    if (!el) return;
    let idle = 0;
    const onWheel = (e: WheelEvent) => {
      if (e.ctrlKey || Math.abs(e.deltaY) <= Math.abs(e.deltaX)) return;
      const max = el.scrollWidth - el.clientWidth;
      if (max <= 0) return;
      const atStart = el.scrollLeft <= 0;
      const atEnd = el.scrollLeft >= max - 1;
      if ((e.deltaY < 0 && atStart) || (e.deltaY > 0 && atEnd)) return;
      e.preventDefault();
      // Mandatory snap would pull a ~100px nudge straight back to the panel it
      // started on, so snapping is off while the wheel is turning and returns
      // 150ms after the last tick (the browser then settles on the nearest panel).
      el.classList.add('is-wheeling');
      window.clearTimeout(idle);
      idle = window.setTimeout(() => el.classList.remove('is-wheeling'), 150);
      const unit = e.deltaMode === 1 ? 16 : e.deltaMode === 2 ? el.clientWidth : 1;
      el.scrollLeft += e.deltaY * unit;
    };
    el.addEventListener('wheel', onWheel, { passive: false });
    return () => {
      window.clearTimeout(idle);
      el.removeEventListener('wheel', onWheel);
    };
  }, []);

  return (
    <div
      ref={scroller}
      className={`rail ${className}`.trim()}
      data-cursor="drag"
      data-cursor-label={t('cursor-drag', { defaultValue: 'Drag' })}
      onPointerDown={(e) => {
        if (e.pointerType !== 'mouse' || !scroller.current) return;
        drag.current = { down: true, x: e.clientX, left: scroller.current.scrollLeft, moved: 0 };
        scroller.current.classList.add('is-dragging');
      }}
      onPointerMove={(e) => {
        const d = drag.current;
        if (!d.down || !scroller.current) return;
        const dx = e.clientX - d.x;
        d.moved = Math.max(d.moved, Math.abs(dx));
        scroller.current.scrollLeft = d.left - dx;
      }}
      onPointerUp={() => {
        drag.current.down = false;
        scroller.current?.classList.remove('is-dragging');
      }}
      onPointerLeave={() => {
        drag.current.down = false;
        scroller.current?.classList.remove('is-dragging');
      }}
      onClickCapture={(e) => {
        if (drag.current.moved > 5) {
          e.preventDefault();
          drag.current.moved = 0;
        }
      }}
    >
      {items.map((item) => (
        <RailPanel item={item} key={item.href} />
      ))}
    </div>
  );
}
