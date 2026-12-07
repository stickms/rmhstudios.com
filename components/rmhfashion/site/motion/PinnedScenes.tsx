import { useState } from 'react';
import type { ReactNode } from 'react';
import { useGsapScope } from './useGsapScope';
import { PIN_QUERY } from './prefers';

export interface Scene {
  id: string;
  /** The picture side: a plate in a frame, a figure, a diagram. */
  visual: ReactNode;
  content: ReactNode;
}

/**
 * A pinned scene that holds still while it steps through its scenes: the stage stays put and the picture and the
 * copy change in place, with the gilt progress rail filling as you scroll.
 *
 * Server HTML, no JS, reduced motion and small screens: the scenes are stacked, each with its picture beside (or
 * above) its copy, all visible. With motion allowed and room to fit (`PIN_QUERY`), the root gains `.is-pinned`
 * (CSS overlays the scenes) and a scrubbed ScrollTrigger pins it for one viewport of scroll per scene.
 * Ornaments inside are left to this scene (`data-own-motion`): they render drawn.
 */
export function PinnedScenes({
  scenes,
  className = '',
  label,
  onProgress,
}: {
  scenes: Scene[];
  className?: string;
  /** The scene's accessible name. */
  label?: string;
  /** Scrubbed progress 0…1 through the whole scene, for a page that animates something alongside. */
  onProgress?: (p: number) => void;
}) {
  const [pinned, setPinned] = useState(false);
  const [current, setCurrent] = useState(0);
  const ref = useGsapScope<HTMLElement>(({ gsap, reduced }) => {
    const root = ref.current;
    if (!root || reduced || scenes.length < 2) return;
    const visuals = Array.from(root.querySelectorAll<HTMLElement>('.pscene-visual'));
    const copies = Array.from(root.querySelectorAll<HTMLElement>('.pscene-copy'));
    const bar = root.querySelector<HTMLElement>('.pscenes-rail-fill');
    const mm = gsap.matchMedia();
    mm.add(PIN_QUERY, () => {
      root.classList.add('is-pinned');
      setPinned(true);
      gsap.set([...visuals.slice(1), ...copies.slice(1)], { autoAlpha: 0 });
      let last = 0;
      const n = scenes.length;
      const tl = gsap.timeline({
        defaults: { ease: 'none' },
        scrollTrigger: {
          trigger: root,
          start: 'top top',
          end: () => `+=${(n - 1) * 100}%`,
          scrub: 0.6,
          pin: true,
          anticipatePin: 1,
          invalidateOnRefresh: true,
          onUpdate: (self) => {
            onProgress?.(self.progress);
            const idx = Math.min(n - 1, Math.round(self.progress * (n - 1)));
            if (idx !== last) {
              last = idx;
              setCurrent(idx);
            }
          },
        },
      });
      if (bar) tl.fromTo(bar, { scaleY: 0 }, { scaleY: 1, duration: n - 1 + 0.4 }, 0);
      for (let i = 1; i < n; i++) {
        const at = i - 0.45;
        tl.to(visuals[i - 1]!, { autoAlpha: 0, scale: 0.94, rotate: -1.5, duration: 0.4 }, at)
          .fromTo(visuals[i]!, { autoAlpha: 0, scale: 1.06, rotate: 1.5 }, { autoAlpha: 1, scale: 1, rotate: 0, duration: 0.4 }, at)
          .to(copies[i - 1]!, { autoAlpha: 0, y: -40, duration: 0.35 }, at)
          .fromTo(copies[i]!, { autoAlpha: 0, y: 40 }, { autoAlpha: 1, y: 0, duration: 0.35 }, at + 0.05);
      }
      tl.to({}, { duration: 0.4 });
      return () => {
        root.classList.remove('is-pinned');
        setPinned(false);
        setCurrent(0);
        gsap.set([...visuals, ...copies, ...(bar ? [bar] : [])], { clearProps: 'all' });
      };
    });
    return () => mm.revert();
  }, [scenes.map((s) => s.id).join('|')]);

  return (
    <section ref={ref} className={`pscenes ${className}`.trim()} aria-label={label} data-own-motion>
      <div className="pscenes-rail" aria-hidden="true">
        <span className="pscenes-rail-fill" />
      </div>
      {scenes.map((s, i) => {
        const hide = pinned && i !== current ? { inert: true, 'aria-hidden': true as const } : {};
        return (
          <div className="pscene" id={s.id} key={s.id}>
            <div className="pscene-visual" {...hide}>
              {s.visual}
            </div>
            <div className="pscene-copy" {...hide}>
              {s.content}
            </div>
          </div>
        );
      })}
    </section>
  );
}
