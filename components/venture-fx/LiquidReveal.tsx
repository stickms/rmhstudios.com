import { useMemo, useRef } from 'react';
import type { CSSProperties, ReactNode } from 'react';
import { parseColor } from './color';
import { hasFinePointer } from './prefers';
import { useWebglEffect } from './useWebglEffect';
import type { LiquidParams } from './webgl/liquid';

export interface LiquidRevealProps {
  /** The picture on top (same-origin URL). Server HTML and every fallback show it as a plain `<img>`. */
  base: string;
  /** The picture the trail uncovers (same-origin URL). Decorative: describe anything important in `alt` or text. */
  reveal: string;
  /** Alt text for the base picture; `''` when it is decoration. */
  alt: string;
  /** Brush radius as a fraction of the section's height. Default 0.085. */
  radius?: number;
  /** Seconds for a stroke to fade. Default 1.2. */
  decay?: number;
  /** CSS colour (hex or rgb()) washed into the band where the two pictures meet, e.g. gilt. Default none. */
  tint?: string;
  /** Strength of `tint`, 0..1. Default 0.6 when `tint` is set. */
  tintStrength?: number;
  /** Drift a slow stroke when no pointer leads (touch screens, idle mice). Default true. */
  drift?: boolean;
  /** Overlay content (headline, call to action), drawn above the pictures. */
  children?: ReactNode;
  className?: string;
  style?: CSSProperties;
}

/**
 * Liquid cursor reveal (landonorris.com): a decaying fluid trail under the pointer uncovers a second picture.
 *
 * Server HTML, no JS, reduced motion, no WebGL, a failed picture or a lost context: the base picture as a plain
 * `<img>` with the overlay on top, nothing else. When the effect is ready a canvas covering the same box (drawing the
 * same base picture, `object-fit: cover`, centred) is faded in over the `<img>` and under the overlay. Size the root
 * with `className`/`style` (it defaults to `min-height: var(--vfx-liquid-min, 60svh)`).
 */
export function LiquidReveal({
  base,
  reveal,
  alt,
  radius = 0.085,
  decay = 1.2,
  tint,
  tintStrength = 0.6,
  drift = true,
  children,
  className = '',
  style,
}: LiquidRevealProps) {
  const root = useRef<HTMLDivElement>(null);
  const stage = useRef<HTMLDivElement>(null);

  // One stable params object per pair of pictures; the scalar props are written into it on every render.
  const params = useMemo<LiquidParams>(
    () => ({
      base,
      reveal,
      pointerTarget: null as unknown as HTMLElement,
      finePointer: false,
      radius,
      decay,
      tint: [0, 0, 0, 0],
      drift,
    }),
    // eslint-disable-next-line react-hooks/exhaustive-deps -- scalars are written below without remounting
    [base, reveal],
  );
  params.radius = radius;
  params.decay = decay;
  params.drift = drift;
  if (tint) {
    const [r, g, b] = parseColor(tint);
    params.tint = [r, g, b, Math.min(1, Math.max(0, tintStrength))];
  } else {
    params.tint = [0, 0, 0, 0];
  }

  const status = useWebglEffect<LiquidParams>({
    host: stage,
    watch: root,
    load: () => {
      params.pointerTarget = root.current ?? (stage.current as HTMLElement);
      params.finePointer = hasFinePointer();
      return import('./webgl/liquid');
    },
    params,
    resetKey: `${base}|${reveal}`,
    rootMargin: '200px 0px',
    className: 'vfx-liquid-canvas',
  });

  return (
    <div
      ref={root}
      className={`vfx-liquid${status === 'live' ? ' vfx-is-live' : ''} ${className}`.trim()}
      style={style}
      data-vfx="liquid"
    >
      <div ref={stage} className="vfx-liquid-stage">
        <img className="vfx-liquid-base" suppressHydrationWarning src={base} alt={alt} decoding="async" />
      </div>
      {children !== undefined && <div className="vfx-liquid-over">{children}</div>}
    </div>
  );
}
