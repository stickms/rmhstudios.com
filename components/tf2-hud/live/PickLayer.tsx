/** Over the live game while a panel is being picked: outlines the one under the pointer, and hands it over on a press. */

import { useEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { releasePointer } from '@/lib/tf2-game/client/input/keyboard-mouse';
import { pickDrawn, type Picked } from '@/lib/tf2-game/client/custom-hud/drawn';

export default function PickLayer({ onPick, onCancel }: { onPick: (picked: Picked) => void; onCancel: () => void }) {
  const { t } = useTranslation('c-tf2-hud');
  const ref = useRef<HTMLButtonElement>(null);
  const [over, setOver] = useState<Picked | null>(null);
  useEffect(() => {
    releasePointer();
    ref.current?.focus({ preventScroll: true });
  }, []);
  // The layer sits in the scaled stage; the outline is placed on it, in its own px.
  const box = (() => {
    const el = ref.current;
    if (!over || !el) return null;
    const r = el.getBoundingClientRect();
    const k = r.width / Math.max(1, el.clientWidth);
    return { left: (over.box.x - r.left) / k, top: (over.box.y - r.top) / k, width: over.box.w / k, height: over.box.h / k };
  })();
  return (
    <button
      ref={ref}
      type="button"
      className="absolute inset-0 z-50 cursor-crosshair overflow-hidden outline-none"
      aria-label={t('live-pick-hint', { defaultValue: 'Press a panel to open its code. Esc cancels.' })}
      onPointerMove={(e) => setOver(pickDrawn(e.clientX, e.clientY))}
      onPointerLeave={() => setOver(null)}
      onKeyDown={(e) => {
        if (e.key !== 'Escape') return;
        e.preventDefault();
        e.stopPropagation();
        onCancel();
      }}
      onClick={(e) => {
        const hit = pickDrawn(e.clientX, e.clientY);
        if (hit) onPick(hit);
      }}
    >
      {box && over ? (
        <span aria-hidden className="pointer-events-none absolute border-2 border-app-accent" style={box}>
          <span
            className={`absolute start-0 bg-app-accent px-1.5 py-0.5 font-mono text-xs whitespace-nowrap text-app-accent-fg ${box.top > 26 ? 'bottom-full' : 'top-0'}`}
          >
            {over.node.name}
          </span>
        </span>
      ) : null}
    </button>
  );
}
