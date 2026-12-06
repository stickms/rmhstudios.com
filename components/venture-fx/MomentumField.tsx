import { useMemo, useRef } from 'react';
import type { CSSProperties, ReactNode } from 'react';
import { parseRgb } from './color';
import { hasFinePointer } from './prefers';
import { useWebglEffect } from './useWebglEffect';
import type { MomentumParams, MomentumShape } from './webgl/momentum';

export type { MomentumShape } from './webgl/momentum';

export interface MomentumBody {
  shape: MomentumShape;
  /** Base colour (hex or rgb()). With `texture`, it tints the picture. */
  color: string;
  /** Same-origin picture wrapped round the object. */
  texture?: string;
  /** Radius as a fraction of the field's smaller half-extent. Default 0.16. */
  size?: number;
  /** 0..1. Default 0.2 (raise toward 1 for gilt, brass, chrome). */
  metalness?: number;
  /** 0..1. Default 0.35. */
  roughness?: number;
  /** 0..1 lacquer layer. Default 0.4. */
  clearcoat?: number;
  /** Name of the object, listed for assistive tech and in the static fallback. */
  label?: string;
  /** Where a tap/click on the object goes (when `onBodyTap` is not given). Also a real link in the list. */
  href?: string;
}

export interface MomentumFieldProps {
  bodies: readonly MomentumBody[];
  /** Accessible name for the field (it is a decorative toy; anything important must also be in text). */
  label: string;
  /** 0 floats (default), 1 falls like a dropped object onto the field's floor. */
  gravity?: number;
  /** Pull back toward each object's home, so the composition re-forms. Default 1.6 floating, 0 with gravity. */
  tether?: number;
  /** Bounciness 0..1. Default 0.62. */
  bounciness?: number;
  /** Linear drag per second. Default 1.1. */
  drag?: number;
  /** Gentle bob, as a fraction of the field height (e.g. 0.03). Default 0: the field comes to rest. */
  float?: number;
  /** The cursor shoves objects it passes (fine pointers). Default true. */
  pointerForce?: boolean;
  /** Light colours (hex or rgb()) and an overall intensity multiplier. */
  lights?: { sky?: string; ground?: string; key?: string; intensity?: number };
  /** Studio reflections (metals need them). Default true. */
  environment?: boolean;
  /** Seed for the starting layout. Default 7. */
  seed?: number;
  /** Called with the body's index when it is tapped or clicked (not dragged). */
  onBodyTap?: (index: number, body: MomentumBody) => void;
  /** The static picture for server HTML, reduced motion and no WebGL (a still render, an SVG). Default: the list. */
  fallback?: ReactNode;
  /** Overlay content above the field. Only its links and buttons take the pointer; the rest lets it through. */
  children?: ReactNode;
  className?: string;
  style?: CSSProperties;
}

/**
 * Object click momentum (lusion.co): 3D objects to click, drag and throw, with inertia and collisions (three.js and a
 * small rigid-body step in `webgl/momentum-math.ts`; no physics dependency).
 *
 * Server HTML, reduced motion, no WebGL or a failed texture: `fallback` (or, without one, the list of the bodies'
 * labels as styled chips). When live, the canvas fills the root (size it with `className`/`style`; default
 * `min-height: var(--vfx-mom-min, 70svh)`), the list stays for assistive tech (visually hidden) and the fallback goes.
 * The loop stops off screen, in a hidden tab, and when everything has come to rest.
 */
export function MomentumField({
  bodies,
  label,
  gravity = 0,
  tether,
  bounciness = 0.62,
  drag = 1.1,
  float = 0,
  pointerForce = true,
  lights,
  environment = true,
  seed = 7,
  onBodyTap,
  fallback,
  children,
  className = '',
  style,
}: MomentumFieldProps) {
  const root = useRef<HTMLDivElement>(null);
  const stage = useRef<HTMLDivElement>(null);
  const tapRef = useRef(onBodyTap);
  tapRef.current = onBodyTap;
  const bodiesRef = useRef(bodies);
  bodiesRef.current = bodies;

  const key = JSON.stringify([bodies.map((b) => [b.shape, b.color, b.texture, b.size, b.metalness, b.roughness, b.clearcoat]), gravity, tether, bounciness, drag, float, pointerForce, lights, environment, seed]);
  const params = useMemo<MomentumParams>(
    () => ({
      bodies: bodies.map((b) => ({
        shape: b.shape,
        color: parseRgb(b.color),
        texture: b.texture,
        size: b.size ?? 0.16,
        metalness: b.metalness ?? 0.2,
        roughness: b.roughness ?? 0.35,
        clearcoat: b.clearcoat ?? 0.4,
      })),
      gravity,
      tether: tether ?? (gravity > 0 ? 0 : 1.6),
      restitution: bounciness,
      drag,
      float,
      pointerForce,
      lights: {
        sky: parseRgb(lights?.sky ?? '#fff6e8'),
        ground: parseRgb(lights?.ground ?? '#2a2030'),
        key: parseRgb(lights?.key ?? '#ffffff'),
        intensity: lights?.intensity ?? 1,
      },
      environment,
      seed,
      finePointer: false,
      onTap: (i: number) => {
        const body = bodiesRef.current[i];
        if (!body) return;
        if (tapRef.current) tapRef.current(i, body);
        else if (body.href) window.location.assign(body.href);
      },
    }),
    // eslint-disable-next-line react-hooks/exhaustive-deps -- key captures every input
    [key],
  );

  const status = useWebglEffect<MomentumParams>({
    host: stage,
    watch: root,
    load: () => {
      params.finePointer = hasFinePointer();
      return import('./webgl/momentum');
    },
    params,
    resetKey: key,
    enabled: bodies.length > 0,
    rootMargin: '250px 0px',
    className: 'vfx-mom-canvas',
  });
  const live = status === 'live';
  const labelled = bodies.filter((b) => b.label);

  return (
    <div
      ref={root}
      className={`vfx-mom${live ? ' vfx-is-live' : ''} ${className}`.trim()}
      style={style}
      role="group"
      aria-label={label}
      data-vfx="momentum"
    >
      <div ref={stage} className="vfx-mom-stage">
        {!live && fallback !== undefined && <div className="vfx-mom-fallback">{fallback}</div>}
      </div>
      {labelled.length > 0 && (
        <ul className={`vfx-mom-legend${live || fallback !== undefined ? ' vfx-sr-only' : ''}`}>
          {labelled.map((b, i) => (
            <li key={`${i}-${b.label}`} style={{ '--vfx-mom-c': b.color } as CSSProperties}>
              {b.href ? <a href={b.href}>{b.label}</a> : b.label}
            </li>
          ))}
        </ul>
      )}
      {children !== undefined && <div className="vfx-mom-over">{children}</div>}
    </div>
  );
}
