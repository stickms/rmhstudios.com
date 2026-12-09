/**
 * The globe, ready to place: `<Scene name="globe">` with its SVG still, the clock that moves the night side, and
 * the pointer that takes hold of it, pokes it and presses on it (the liquid globe's behaviour, in GlobeScene.tsx). Three-free: the scene loads lazily when the host nears the screen.
 *
 * ```tsx
 * <Globe office="london" className="rc-scene--square" />                  // faces London, London's pin lit
 * <Globe stackId="contact-offices" office={OFFICE_IDS[stack.current]} />  // turns with the stack's run
 * ```
 *
 * The office names and their times are not drawn: they stay in the page.
 */
import { useEffect, useMemo, useRef, useState } from 'react';
import type { PointerEvent as ReactPointerEvent } from 'react';
import { Scene } from '../Scene';
import { GlobeStill } from './GlobeStill';
import { createGlobeInput, officeFace } from './globe-math';
import type { OfficeId, PointerAt } from './globe-math';
import type { GlobeSceneProps } from './GlobeScene';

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

/** The pointer in pixels from the centre of `el`, x right, y up. */
function pointAt(e: ReactPointerEvent<HTMLDivElement>): PointerAt {
  const rect = e.currentTarget.getBoundingClientRect();
  return {
    ox: e.clientX - (rect.left + rect.width / 2),
    oy: -(e.clientY - (rect.top + rect.height / 2)),
    w: rect.width,
    h: rect.height,
  };
}

export function Globe({ office, lon, stackId, stops, className = '', label }: GlobeProps) {
  const time = useMinute();
  // Written by the pointer, read by the scene every frame (one object for the component's life).
  const input = useMemo(() => createGlobeInput(), []);
  const grab = useRef<number | null>(null);

  const onPointerDown = (e: ReactPointerEvent<HTMLDivElement>) => {
    // Only the live scene listens (it sets `wake`): over the still there is nothing to poke.
    if (!input.wake) return;
    // A finger's tap sends a wave, nothing more: no capture, nothing prevented, so the tape keeps the scroll.
    if (e.pointerType === 'touch') {
      input.pokes.push(pointAt(e));
      input.wake?.();
      return;
    }
    if (e.button !== 0) return;
    const at = pointAt(e);
    grab.current = e.pointerId;
    input.pokes.push(at);
    input.held = { start: at, now: at };
    e.currentTarget.setPointerCapture(e.pointerId);
    e.currentTarget.dataset.dragging = '';
    input.wake?.();
  };
  const onPointerMove = (e: ReactPointerEvent<HTMLDivElement>) => {
    if (grab.current !== e.pointerId || !input.held) return;
    input.held.now = pointAt(e);
    input.wake?.();
  };
  const onPointerEnd = (e: ReactPointerEvent<HTMLDivElement>) => {
    if (grab.current !== e.pointerId) return;
    grab.current = null;
    input.held = null;
    delete e.currentTarget.dataset.dragging;
    input.wake?.();
  };

  const sceneProps: GlobeSceneProps = { office, lon, stackId, stops, time, input };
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
