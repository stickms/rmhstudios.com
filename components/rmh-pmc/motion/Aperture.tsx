import type { ReactNode } from 'react';
import { useGsapScope } from './useGsapScope';

/** The shutter's closed state: a 6%-high slit across the middle. */
export const APERTURE_SLIT = 'inset(47% 0% 47% 0%)';
const APERTURE_OPEN = 'inset(0% 0% 0% 0%)';

/**
 * Opens its children like a camera shutter: a hard-edged horizontal slit grows
 * to the full frame (`clip-path: inset`, 0.9s, `power4.inOut`) the first time it
 * enters the viewport, while the picture inside settles from 1.15x to 1x. No
 * fade, no rise.
 *
 * The server HTML (and a no-JS visit) shows the children whole: the slit is set
 * after hydration, in a layout effect, and only when reduced motion is off.
 * Under reduced motion nothing is clipped or scaled at all. When the tween ends
 * its inline styles are removed, so the settled DOM carries no motion state.
 *
 * Props: `fill` positions the wrapper over its parent (`position: absolute;
 * inset: 0`, for heroes and fill stills); `delay` holds the opening (seconds).
 */
export function Aperture({
  children,
  fill = false,
  delay = 0,
  className = '',
}: {
  children: ReactNode;
  fill?: boolean;
  delay?: number;
  className?: string;
}) {
  const ref = useGsapScope<HTMLDivElement>(({ gsap, reduced }) => {
    const frame = ref.current;
    const inner = frame?.firstElementChild;
    if (!frame || !inner || reduced) return;
    gsap.set(frame, { clipPath: APERTURE_SLIT });
    gsap.set(inner, { scale: 1.15 });
    const tl = gsap.timeline({
      delay,
      defaults: { duration: 0.9, ease: 'power4.inOut' },
      scrollTrigger: { trigger: frame, start: 'top 92%', once: true },
      onComplete: () => {
        gsap.set([frame, inner], { clearProps: 'clipPath,scale,transform' });
      },
    });
    tl.to(frame, { clipPath: APERTURE_OPEN }, 0).to(inner, { scale: 1 }, 0);
  }, [delay]);
  return (
    <div ref={ref} className={`ap${fill ? ' ap-fill' : ''} ${className}`.trim()}>
      <div className="ap-in">{children}</div>
    </div>
  );
}
