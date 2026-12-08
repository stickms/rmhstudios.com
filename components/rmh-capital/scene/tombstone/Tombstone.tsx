/**
 * The deal toy, ready to place on a Deal page's lead: `<Scene name="tombstone">` with the flat card as its still.
 * Three-free: the 3D block (TombstoneScene) loads only through `<Scene>`'s dynamic import, and only for a fine
 * pointer on a screen at least 820px wide; everyone else gets the still, which is a designed card of the same object.
 *
 * ```tsx
 * <Tombstone
 *   className="rc-deal-toy"
 *   title={d.tomb.parties}
 *   amount={d.tomb.amount.value}
 *   unit={d.tomb.amount.unit}
 *   firm={d.tomb.firm}
 *   role={d.tomb.role}
 *   date={d.tomb.date}
 *   iso={d.iso}
 *   scale={{ position: magnitudeOf(DEAL_AMOUNT_USD[id]), from: '$1', to: '$10 trillion' }}
 * />
 * ```
 *
 * The strings are the page's own (the engraving may only say what the DOM says). The host keeps a 4:5 shape
 * (`.rc-tomb`): give it an inline size or a block size, not both.
 */
import { useEffect, useRef, useState, useSyncExternalStore } from 'react';
import { Scene } from '../Scene';
import { TombstoneStill } from './TombstoneStill';
import type { TombstoneStillProps } from './TombstoneStill';

const loadTombstone = () => import('./TombstoneScene');

/** Fine pointers on screens wide enough for the lead to hold the block: stricter than the stage's own rule. */
export const TOMBSTONE_QUERY = '(pointer: fine) and (min-width: 820px)';

function subscribe(onChange: () => void) {
  if (typeof window === 'undefined' || typeof window.matchMedia !== 'function') return () => {};
  const q = window.matchMedia(TOMBSTONE_QUERY);
  q.addEventListener('change', onChange);
  return () => q.removeEventListener('change', onChange);
}
const fine = () =>
  typeof window !== 'undefined' && typeof window.matchMedia === 'function'
    ? window.matchMedia(TOMBSTONE_QUERY).matches
    : false;
const never = () => false;

/** The first opaque background colour at or above `el`, as CSS computes it. */
function groundOf(el: HTMLElement | null): string | undefined {
  for (let n = el; n; n = n.parentElement) {
    const bg = getComputedStyle(n).backgroundColor;
    const m = /rgba?\(([^)]+)\)/.exec(bg);
    if (!m) continue;
    const parts = m[1]
      .split(/[\s,/]+/)
      .filter(Boolean)
      .map(Number);
    if (parts.length >= 3 && (parts.length < 4 || parts[3] === 1)) {
      const hex = parts
        .slice(0, 3)
        .map((v) => Math.round(v).toString(16).padStart(2, '0'))
        .join('');
      return `#${hex}`;
    }
  }
  return undefined;
}

export interface TombstoneProps extends TombstoneStillProps {
  className?: string;
}

export function Tombstone({ className = '', tone = 'paper', decorative, iso, ...text }: TombstoneProps) {
  const allowed = useSyncExternalStore(subscribe, fine, never);
  const box = useRef<HTMLDivElement>(null);
  const [ground, setGround] = useState<string | undefined>(undefined);
  useEffect(() => {
    if (allowed) setGround(groundOf(box.current?.parentElement ?? null));
  }, [allowed, tone]);

  const still = <TombstoneStill tone={tone} decorative={decorative} iso={iso} {...text} />;
  return (
    <div ref={box} className={`rc-tomb ${className}`.trim()} data-tone={tone}>
      {allowed ? (
        <Scene
          name="tombstone"
          className="rc-scene--fill"
          still={still}
          load={loadTombstone}
          sceneProps={{ ...text, tone, ground }}
        />
      ) : (
        // The same markup the host renders before it loads, so switching to it moves nothing.
        <div className="rc-scene rc-scene--fill" data-rc-scene="tombstone">
          <div className="rc-scene-still">{still}</div>
        </div>
      )}
    </div>
  );
}
