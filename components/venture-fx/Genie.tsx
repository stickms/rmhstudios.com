import { useEffect, useRef, useState } from 'react';
import type { CSSProperties, ReactNode } from 'react';
import { genieSlices, sliceTransform } from './genie-math';
import type { GenieSlice } from './genie-math';
import { ScrollTrigger } from './gsap';
import { isRtl, prefersReducedMotion } from './prefers';

export interface GenieProps {
  children: ReactNode;
  /** Warp in from below as it enters. Default true. */
  enter?: boolean;
  /** Warp out at the top as it leaves. Default true. */
  leave?: boolean;
  /** Where the bottle neck sits across the element, 0..1 from the inline start. Default 0.5. */
  origin?: number;
  /** Neck width as a fraction of the element's width. Default 0.08. */
  neck?: number;
  /** Number of slices. Default 16 (10 on phones). More is smoother and costs more DOM while warping. */
  slices?: number;
  /** Where the enter warp finishes, as a ScrollTrigger position for the element's top. Default `top 45%`. */
  enterEnd?: string;
  className?: string;
  style?: CSSProperties;
}

/**
 * Genie scroll (synchronized.studio): an element warps in from the bottom of the viewport and out at the top like the
 * macOS genie effect, scrubbed by scroll.
 *
 * The real content is always in the DOM and is what is shown at rest. While the element is warping, `slices` copies
 * of it (inert, `aria-hidden`, ids stripped) are laid over it, each clipped to a horizontal band and transformed by
 * `genie-math.ts`, and the real content is hidden from view (not from assistive tech). The copies are dropped as soon
 * as it is whole again. Use it on static content (cards, pictures, headings): copies do not carry live state such as a
 * playing video or a canvas. Server HTML, no JS and reduced motion: the content, flat, always.
 */
export function Genie({
  children,
  enter = true,
  leave = true,
  origin = 0.5,
  neck = 0.08,
  slices,
  enterEnd = 'top 45%',
  className = '',
  style,
}: GenieProps) {
  const root = useRef<HTMLDivElement>(null);
  const content = useRef<HTMLDivElement>(null);
  const overlay = useRef<HTMLDivElement>(null);
  const [armed, setArmed] = useState(false);

  useEffect(() => {
    setArmed(!prefersReducedMotion() && (enter || leave));
  }, [enter, leave]);

  useEffect(() => {
    const host = root.current;
    const real = content.current;
    const layer = overlay.current;
    if (!armed || !host || !real || !layer) return;
    const phone = typeof window.matchMedia === 'function' && window.matchMedia('(max-width: 768px)').matches;
    const n = Math.max(4, Math.min(40, slices ?? (phone ? 10 : 16)));
    const originX = isRtl(host) ? 1 - origin : origin;
    const layout: GenieSlice[] = [];
    let bands: HTMLElement[] = [];
    let width = 0;
    let height = 0;
    let qEnter = 0;
    let qLeave = 0;

    const build = () => {
      layer.textContent = '';
      bands = [];
      for (let i = 0; i < n; i++) {
        const band = document.createElement('div');
        band.className = 'vfx-genie-slice';
        const copy = real.cloneNode(true) as HTMLElement;
        copy.removeAttribute('id');
        copy.querySelectorAll('[id]').forEach((el) => el.removeAttribute('id'));
        copy.classList.remove('vfx-genie-hidden');
        band.appendChild(copy);
        layer.appendChild(band);
        bands.push(band);
      }
    };
    const clear = () => {
      if (!bands.length) return;
      layer.textContent = '';
      bands = [];
      real.classList.remove('vfx-genie-hidden');
      host.classList.remove('vfx-is-warping');
    };
    const render = () => {
      const leaving = qLeave > qEnter;
      const q = leaving ? qLeave : qEnter;
      if (q <= 0.001 || width < 1 || height < 1) {
        clear();
        return;
      }
      if (!bands.length) build();
      real.classList.add('vfx-genie-hidden');
      host.classList.add('vfx-is-warping');
      genieSlices(n, q, { height, width, from: leaving ? 'top' : 'bottom', originX, neck }, layout);
      for (let i = 0; i < n; i++) {
        const s = layout[i]!;
        const b = bands[i]!;
        b.style.clipPath = `inset(${(s.top * 100).toFixed(3)}% 0% ${((1 - s.bottom) * 100 - 0.05).toFixed(3)}% 0%)`;
        b.style.transformOrigin = `50% ${s.originY.toFixed(2)}px`;
        b.style.transform = sliceTransform(s);
        b.style.opacity = s.alpha.toFixed(3);
      }
    };
    const measure = () => {
      width = real.offsetWidth;
      height = real.offsetHeight;
      if (bands.length) build();
      render();
    };

    const triggers: ScrollTrigger[] = [];
    if (enter) {
      triggers.push(
        ScrollTrigger.create({
          trigger: host,
          start: 'top bottom',
          end: enterEnd,
          onUpdate: (self) => {
            qEnter = 1 - self.progress;
            render();
          },
          onRefresh: (self) => {
            qEnter = 1 - self.progress;
            render();
          },
        }),
      );
    }
    if (leave) {
      triggers.push(
        ScrollTrigger.create({
          trigger: host,
          start: 'bottom 55%',
          end: 'bottom top',
          onUpdate: (self) => {
            qLeave = self.progress;
            render();
          },
          onRefresh: (self) => {
            qLeave = self.progress;
            render();
          },
        }),
      );
    }
    const ro = new ResizeObserver(measure);
    ro.observe(real);
    measure();

    return () => {
      triggers.forEach((t) => t.kill());
      ro.disconnect();
      clear();
    };
  }, [armed, enter, leave, origin, neck, slices, enterEnd]);

  return (
    <div ref={root} className={`vfx-genie ${className}`.trim()} style={style} data-vfx="genie">
      <div ref={content} className="vfx-genie-content">
        {children}
      </div>
      <div ref={overlay} className="vfx-genie-slices" aria-hidden="true" inert />
    </div>
  );
}
