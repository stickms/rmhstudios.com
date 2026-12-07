/**
 * The academy's entrance reveals, declared in markup and wired once per page.
 *
 *   data-rv="rise"     the element rises 28px and fades in as it enters
 *   data-rv="stagger"  its children rise one after another
 *   data-rv="draw"     every `.orn-draw` stroke inside it (drawn with
 *                      `pathLength="1"`) is engraved in, line by line
 *   data-rv="seal"     the element is pressed in like a wax seal
 *
 * Server HTML and reduced motion show everything as it is: the start states are
 * applied by GSAP in a layout effect once the page's own markup has hydrated (a
 * lazy route hydrates after the layout, and styling its server HTML first would
 * make React report a mismatch), and only where motion is allowed. Elements inside an armed scene are left to the
 * scene, whose figures are drawn from `--p` in CSS.
 */
import { useRouterState } from '@tanstack/react-router';
import { useEffect, useState } from 'react';
import type { RefObject } from 'react';
import { useGsapScope } from './useGsapScope';

/** React tags a DOM node with `__reactProps$…` once it owns it, so an untagged node is still plain server HTML. */
const isHydrated = (el: Element | null) => !el || Object.keys(el).some((k) => k.startsWith('__reactProps$'));

export function useReveals<T extends HTMLElement>(): RefObject<T | null> {
  const pathname = useRouterState({ select: (s) => s.location.pathname });
  const [readyFor, setReadyFor] = useState<string | null>(null);
  const ready = readyFor === pathname;
  const ref = useGsapScope<T>(
    ({ gsap, ScrollTrigger, reduced }) => {
      const root = ref.current;
      if (!root || reduced || !ready) return;
      const els = Array.from(root.querySelectorAll<HTMLElement>('[data-rv]')).filter((el) => !el.closest('.scene.is-armed'));
      for (const el of els) {
        const kind = el.dataset.rv;
        const trigger = { trigger: el, start: 'top 88%', once: true };
        if (kind === 'rise') {
          gsap.from(el, { y: 28, opacity: 0, duration: 0.9, ease: 'power3.out', scrollTrigger: trigger });
        } else if (kind === 'stagger') {
          gsap.from(Array.from(el.children), { y: 22, opacity: 0, duration: 0.7, ease: 'power3.out', stagger: 0.07, scrollTrigger: trigger });
        } else if (kind === 'draw') {
          const strokes = Array.from(el.querySelectorAll<SVGElement>('.orn-draw'));
          if (strokes.length === 0) continue;
          gsap.fromTo(
            strokes,
            { strokeDasharray: 1, strokeDashoffset: 1 },
            { strokeDashoffset: 0, duration: 1.8, ease: 'power2.inOut', stagger: { each: 0.035, from: 'center' }, scrollTrigger: trigger },
          );
        } else if (kind === 'seal') {
          gsap.from(el, { scale: 1.7, rotate: -16, opacity: 0, duration: 0.75, ease: 'back.out(1.7)', scrollTrigger: { ...trigger, start: 'top 92%' } });
        }
      }
      // Pins created by the page's scenes moved everything below them.
      ScrollTrigger.refresh();
    },
    [pathname, ready],
  );
  useEffect(() => {
    let raf = 0;
    let tries = 0;
    const check = () => {
      const root = ref.current;
      const probe = root?.querySelector('[data-rv]') ?? null;
      if (isHydrated(probe) || ++tries > 300) setReadyFor(pathname);
      else raf = requestAnimationFrame(check);
    };
    check();
    return () => cancelAnimationFrame(raf);
  }, [pathname, ref]);
  return ref;
}
