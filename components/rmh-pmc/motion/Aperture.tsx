import { createContext, useContext } from 'react';
import type { ReactNode } from 'react';
import { useGsapScope } from './useGsapScope';

/** The shutter's closed state: a 6%-high slit across the middle. */
export const APERTURE_SLIT = 'inset(47% 0% 47% 0%)';
const APERTURE_OPEN = 'inset(0% 0% 0% 0%)';

/** True inside a container that turns its pictures away from the reader (the ring): the shutter is simply open. */
export const ApertureOpen = createContext(false);

/**
 * Opens its children like a camera shutter: a hard-edged horizontal slit grows
 * to the full frame (`clip-path: inset`, 0.9s, `power4.inOut`) the first time it
 * enters the viewport, while the picture inside settles from 1.15x to 1x. No
 * fade, no rise.
 *
 * The closed shutter comes from the stylesheet, under `@media (scripting:
 * enabled)`, so the first paint is already closed and nothing flashes; a no-JS
 * visit shows the children whole. On mount the frame is marked `ap-armed`
 * (which cancels the CSS failsafe); when the opening ends it is marked
 * `ap-open` and the tween's inline styles are removed. Under reduced motion it
 * is marked open at once: nothing is clipped or scaled.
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
  const forced = useContext(ApertureOpen);
  const ref = useGsapScope<HTMLDivElement>(({ gsap, reduced }) => {
    const frame = ref.current;
    const inner = frame?.firstElementChild;
    if (!frame || !inner) return;
    // The stylesheet closes the shutter before hydration (see rmh-pmc.css);
    // from here the script owns it.
    frame.classList.add('ap-armed');
    if (reduced || forced || frame.classList.contains('ap-open')) {
      frame.classList.add('ap-open');
      return;
    }
    const tl = gsap.timeline({
      delay,
      defaults: { duration: 0.9, ease: 'power4.inOut' },
      scrollTrigger: { trigger: frame, start: 'top 92%', once: true },
      onComplete: () => {
        frame.classList.add('ap-open');
        gsap.set([frame, inner], { clearProps: 'clipPath,scale,transform' });
      },
    });
    tl.fromTo(frame, { clipPath: APERTURE_SLIT }, { clipPath: APERTURE_OPEN }, 0).fromTo(
      inner,
      { scale: 1.15 },
      { scale: 1 },
      0,
    );
  }, [delay, forced]);
  return (
    <div ref={ref} className={`ap${fill ? ' ap-fill' : ''} ${className}`.trim()}>
      <div className="ap-in">{children}</div>
    </div>
  );
}
