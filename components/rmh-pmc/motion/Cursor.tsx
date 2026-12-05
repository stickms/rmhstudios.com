import { useEffect, useRef, useState } from 'react';
import { hasFinePointer } from './prefers';

/**
 * A ring that follows a fine pointer while it is over an element marked
 * `data-cursor` (video frames, the rail). `data-cursor-label` becomes the ring's
 * text ("Drag"). Renders nothing on the server, on touch, and with no pointer
 * movement. Positioned straight from pointer events: no frame loop.
 */
export function Cursor() {
  const [enabled, setEnabled] = useState(false);
  const [label, setLabel] = useState('');
  const [active, setActive] = useState(false);
  const ring = useRef<HTMLDivElement>(null);

  useEffect(() => {
    setEnabled(hasFinePointer());
  }, []);

  useEffect(() => {
    if (!enabled) return;
    const move = (e: PointerEvent) => {
      if (e.pointerType !== 'mouse') return;
      const target = (e.target as Element | null)?.closest?.('[data-cursor]') as HTMLElement | null;
      setActive(Boolean(target));
      setLabel(target?.dataset.cursorLabel ?? '');
      const el = ring.current;
      if (el) el.style.transform = `translate3d(${e.clientX}px, ${e.clientY}px, 0) translate(-50%, -50%)`;
    };
    const leave = () => setActive(false);
    document.addEventListener('pointermove', move, { passive: true });
    document.documentElement.addEventListener('pointerleave', leave);
    return () => {
      document.removeEventListener('pointermove', move);
      document.documentElement.removeEventListener('pointerleave', leave);
    };
  }, [enabled]);

  if (!enabled) return null;
  return (
    <div ref={ring} className={`rmhp-cursor${active ? ' is-active' : ''}${label ? ' has-label' : ''}`} aria-hidden="true">
      {label ? <span className="t-small">{label}</span> : null}
    </div>
  );
}
