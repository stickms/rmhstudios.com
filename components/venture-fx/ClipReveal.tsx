import type { CSSProperties, ReactNode } from 'react';
import { isRtl } from './prefers';
import { useGsapScope } from './useGsapScope';

export type ClipShape = 'inset' | 'circle' | 'diamond' | 'wipe' | 'blinds' | { from: string; to: string; fromRtl?: string };

interface ClipPair {
  from: string;
  to: string;
  fromRtl?: string;
}

/** The closed and open `clip-path` for each named shape. Exported for tests and for sites composing their own. */
export function clipFor(shape: ClipShape): ClipPair {
  if (typeof shape === 'object') return shape;
  switch (shape) {
    case 'circle':
      return { from: 'circle(0% at 50% 50%)', to: 'circle(75% at 50% 50%)' };
    case 'diamond':
      return {
        from: 'polygon(50% 46%, 54% 50%, 50% 54%, 46% 50%)',
        to: 'polygon(50% -50%, 150% 50%, 50% 150%, -50% 50%)',
      };
    case 'wipe':
      // From the inline start: the left edge in LTR, the right edge in RTL.
      return { from: 'inset(0% 100% 0% 0%)', fromRtl: 'inset(0% 0% 0% 100%)', to: 'inset(0% 0% 0% 0%)' };
    case 'blinds':
      // A vertical slit from the centre outward (a door opening), the complement of the shutter.
      return { from: 'inset(0% 49% 0% 49%)', to: 'inset(0% 0% 0% 0%)' };
    case 'inset':
    default:
      return { from: 'inset(47% 0% 47% 0%)', to: 'inset(0% 0% 0% 0%)' };
  }
}

export interface ClipRevealProps {
  children: ReactNode;
  /** Named shape or a custom pair of `clip-path` values (same function and point count, so they interpolate). */
  shape?: ClipShape;
  /** Seconds for the opening. Default 0.9. Ignored when `scrub`. */
  duration?: number;
  /** Seconds to hold before opening. Default 0. */
  delay?: number;
  /** GSAP ease. Default `power4.inOut`. */
  ease?: string;
  /** Tie the opening to scroll (from entering at the bottom to 45% up the screen) instead of playing once. */
  scrub?: boolean;
  /** The picture inside settles from this scale to 1 as it opens. Default 1.12; 1 turns it off. */
  zoom?: number;
  /** Position the wrapper over its parent (`position: absolute; inset: 0`), for hero backgrounds. */
  fill?: boolean;
  className?: string;
  style?: CSSProperties;
}

/**
 * Clip-path reveal (metalab.com): pictures and sections open through an animated clip-path, never a fade.
 *
 * The closed state comes from the stylesheet (`venture-fx.css`) under `@media (scripting: enabled)` and motion
 * allowed, reading the shape from the `--vfx-clip-from` custom property this component writes into server HTML, so
 * the first paint is already closed and nothing flashes. No JS shows the children whole. On mount the frame is marked
 * `vfx-clip-armed` (cancelling a 3s CSS failsafe that opens it if the script never runs); when it has opened it is
 * marked `vfx-clip-open` and inline styles are cleared. Reduced motion: open at once, nothing clipped or scaled.
 */
export function ClipReveal({
  children,
  shape = 'inset',
  duration = 0.9,
  delay = 0,
  ease = 'power4.inOut',
  scrub = false,
  zoom = 1.12,
  fill = false,
  className = '',
  style,
}: ClipRevealProps) {
  const clip = clipFor(shape);
  const shapeKey = `${clip.from}|${clip.to}|${clip.fromRtl ?? ''}`;
  const ref = useGsapScope<HTMLDivElement>(
    ({ gsap, reduced }) => {
      const frame = ref.current;
      const inner = frame?.firstElementChild as HTMLElement | null;
      if (!frame || !inner) return;
      frame.classList.add('vfx-clip-armed');
      if (reduced) {
        frame.classList.add('vfx-clip-open');
        return;
      }
      const from = isRtl(frame) && clip.fromRtl ? clip.fromRtl : clip.from;
      const done = () => {
        frame.classList.add('vfx-clip-open');
        gsap.set([frame, inner], { clearProps: 'clipPath,scale,transform' });
      };
      const tl = gsap.timeline({
        delay: scrub ? 0 : delay,
        defaults: { duration: scrub ? 1 : duration, ease: scrub ? 'none' : ease },
        scrollTrigger: scrub
          ? { trigger: frame, start: 'top bottom', end: 'top 45%', scrub: 0.6 }
          : { trigger: frame, start: 'top 92%', once: true },
        onComplete: scrub ? undefined : done,
      });
      tl.fromTo(frame, { clipPath: from }, { clipPath: clip.to }, 0);
      if (zoom !== 1) tl.fromTo(inner, { scale: zoom }, { scale: 1 }, 0);
      return () => {
        frame.classList.remove('vfx-clip-armed', 'vfx-clip-open');
      };
    },
    [shapeKey, duration, delay, ease, scrub, zoom],
  );
  return (
    <div
      ref={ref}
      className={`vfx-clip${fill ? ' vfx-clip-fill' : ''} ${className}`.trim()}
      style={
        {
          '--vfx-clip-from': clip.from,
          ...(clip.fromRtl ? { '--vfx-clip-from-rtl': clip.fromRtl } : {}),
          '--vfx-clip-zoom': String(zoom),
          ...style,
        } as CSSProperties
      }
      data-vfx="clip"
    >
      <div className="vfx-clip-in">{children}</div>
    </div>
  );
}
