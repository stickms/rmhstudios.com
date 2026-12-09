/**
 * The globe, ready to place: `<Scene name="globe">` with its SVG still, the clock that moves the night side, and
 * the pointer drag that nudges it. Three-free: the scene loads lazily when the host nears the screen.
 *
 * ```tsx
 * <Globe office="london" className="rc-scene--square" />                  // faces London, London's pin lit
 * <Globe stackId="contact-offices" office={OFFICE_IDS[stack.current]} />  // turns with the stack's run
 * ```
 *
 * The office names and their times are not drawn: they stay in the page.
 */
import { useEffect, useRef, useState } from 'react';
import type { PointerEvent as ReactPointerEvent } from 'react';
import { Scene } from '../Scene';
import { GlobeStill } from './GlobeStill';
import { dragNudge, officeFace } from './globe-math';
import type { OfficeId } from './globe-math';
import type { GlobeNudge, GlobeSceneProps } from './GlobeScene';

const loadGlobe = () => import('./GlobeScene');

export type { OfficeId } from './globe-math';

export interface GlobeProps {
  /** The office whose pin is lit in signal orange and whose meridian faces the reader. */
  office?: OfficeId;
  /** The meridian to face instead, degrees east (-118 Los Angeles, -74 New York, 0 London, 104 Singapore, 140 Tokyo). */
  lon?: number;
  /** A stack on the tape: the live globe turns with its progress through `stops`. */
  stackId?: string;
  /** The meridians of the stack's items, in order. Default: the offices, west to east. */
  stops?: readonly number[];
  /** Sizing: `rc-scene--square` or `rc-scene--fill` (styles/scene.css), or the page's own class. */
  className?: string;
  /** The accessible name, when the globe stands for something the page does not say beside it. */
  label?: string;
}

/** Now, after mount, and again every minute (the night side moves a quarter of a degree a minute). */
function useMinute(): number | undefined {
  const [now, setNow] = useState<number | undefined>(undefined);
  useEffect(() => {
    setNow(Date.now());
    const id = window.setInterval(() => setNow(Date.now()), 60_000);
    return () => window.clearInterval(id);
  }, []);
  return now;
}

export function Globe({ office, lon, stackId, stops, className = '', label }: GlobeProps) {
  const time = useMinute();
  // Written by the drag, read by the scene every frame (one object for the component's life).
  const nudge = useRef<GlobeNudge>({ lon: 0, lat: 0 }).current;
  const drag = useRef<{ id: number; x: number; y: number; size: number } | null>(null);

  const onPointerDown = (e: ReactPointerEvent<HTMLDivElement>) => {
    // Mouse and pen only: a finger on the tape moves the tape.
    if (e.pointerType === 'touch' || e.button !== 0) return;
    const rect = e.currentTarget.getBoundingClientRect();
    drag.current = { id: e.pointerId, x: e.clientX, y: e.clientY, size: Math.min(rect.width, rect.height) };
    e.currentTarget.setPointerCapture(e.pointerId);
    e.currentTarget.dataset.dragging = '';
  };
  const onPointerMove = (e: ReactPointerEvent<HTMLDivElement>) => {
    const d = drag.current;
    if (!d || d.id !== e.pointerId) return;
    const n = dragNudge(e.clientX - d.x, e.clientY - d.y, d.size);
    nudge.lon = n.lon;
    nudge.lat = n.lat;
  };
  const onPointerEnd = (e: ReactPointerEvent<HTMLDivElement>) => {
    if (!drag.current || drag.current.id !== e.pointerId) return;
    drag.current = null;
    nudge.lon = 0;
    nudge.lat = 0;
    delete e.currentTarget.dataset.dragging;
  };

  const sceneProps: GlobeSceneProps = { office, lon, stackId, stops, time, nudge };
  return (
    <div
      className={`rc-globe ${className}`.trim()}
      onPointerDown={onPointerDown}
      onPointerMove={onPointerMove}
      onPointerUp={onPointerEnd}
      onPointerCancel={onPointerEnd}
      onLostPointerCapture={onPointerEnd}
    >
      <Scene
        name="globe"
        still={<GlobeStill lon={lon ?? officeFace(office)} office={office} time={time} />}
        load={loadGlobe}
        sceneProps={sceneProps}
        label={label}
      />
    </div>
  );
}
