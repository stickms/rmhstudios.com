/**
 * The motion every RMH Capital page shares, attached by data attributes so the
 * pages stay plain markup:
 *
 *   data-rise            rises 28px and fades in once, as it enters
 *   data-rise-group      its children rise one after another
 *   data-draw            every stroke inside draws itself in, scrubbed to the scroll
 *   data-rule            a gilt hairline that grows from the start edge
 *   data-strike          struck like a coin: from large and turned, with a little overshoot
 *   data-ink             a ledger: each body row is inked in from the start edge
 *   data-parallax="0.2"  drifts against the scroll by that fraction of its height
 *   data-sheen           a gilt light sweeps across it while it crosses the screen
 *   data-spin            turns slowly as the page scrolls past it (a medallion on its pin)
 *
 * Server HTML and reduced motion: nothing is hidden and nothing moves. With
 * motion allowed, start states are set in a layout effect (before paint) and
 * everything is reverted on unmount, so leaving a page never strands a pin or a
 * hidden element.
 */
import type { ReactNode } from 'react';
import { useGsapScope } from './useGsapScope';

const STROKES = 'path, line, polyline, circle, ellipse, rect, polygon';

export function Page({ children, className = '' }: { children: ReactNode; className?: string }) {
  const ref = useGsapScope<HTMLDivElement>(({ gsap, reduced }) => {
    const root = ref.current;
    if (!root || reduced) return;
    const rtl = document.documentElement.dir === 'rtl';
    const all = <T extends Element>(sel: string) => Array.from(root.querySelectorAll<T & HTMLElement>(sel));

    for (const el of all('[data-rise]')) {
      gsap.from(el, {
        y: 28,
        autoAlpha: 0,
        duration: 1.1,
        ease: 'power3.out',
        scrollTrigger: { trigger: el, start: 'top 90%', once: true },
      });
    }

    for (const group of all('[data-rise-group]')) {
      gsap.from(group.children, {
        y: 36,
        autoAlpha: 0,
        duration: 1,
        ease: 'power3.out',
        stagger: 0.12,
        scrollTrigger: { trigger: group, start: 'top 85%', once: true },
      });
    }

    for (const host of all('[data-draw]')) {
      const strokes = Array.from(host.querySelectorAll<SVGGeometryElement>(STROKES)).filter(
        (s) => typeof s.getTotalLength === 'function' && getComputedStyle(s).stroke !== 'none',
      );
      if (strokes.length === 0) continue;
      for (const s of strokes) {
        const len = Math.max(1, s.getTotalLength());
        gsap.set(s, { strokeDasharray: len, strokeDashoffset: len });
      }
      gsap.to(strokes, {
        strokeDashoffset: 0,
        ease: 'none',
        stagger: 0.04,
        scrollTrigger: { trigger: host, start: 'top 92%', end: 'top 45%', scrub: 0.8 },
      });
    }

    for (const el of all('[data-rule]')) {
      gsap.from(el, {
        scaleX: 0,
        transformOrigin: rtl ? 'right center' : 'left center',
        ease: 'none',
        scrollTrigger: { trigger: el, start: 'top 95%', end: 'top 60%', scrub: 0.6 },
      });
    }

    for (const el of all('[data-strike]')) {
      gsap.from(el, {
        scale: 1.35,
        rotation: -28,
        autoAlpha: 0,
        duration: 1.3,
        ease: 'back.out(1.7)',
        transformOrigin: '50% 50%',
        scrollTrigger: { trigger: el, start: 'top 88%', once: true },
      });
    }

    for (const table of all('[data-ink]')) {
      const rows = Array.from(table.querySelectorAll('tbody tr, [data-ink-row]'));
      if (rows.length === 0) continue;
      gsap.fromTo(
        rows,
        { clipPath: rtl ? 'inset(0 0 0 100%)' : 'inset(0 100% 0 0)' },
        {
          clipPath: 'inset(0 0% 0 0%)',
          duration: 0.9,
          ease: 'power2.inOut',
          stagger: 0.14,
          clearProps: 'clipPath',
          scrollTrigger: { trigger: table, start: 'top 82%', once: true },
        },
      );
    }

    for (const el of all('[data-parallax]')) {
      const f = Number(el.dataset.parallax) || 0.15;
      gsap.fromTo(
        el,
        { yPercent: -f * 50 },
        {
          yPercent: f * 50,
          ease: 'none',
          scrollTrigger: { trigger: el, start: 'top bottom', end: 'bottom top', scrub: true },
        },
      );
    }

    for (const el of all('[data-spin]')) {
      gsap.to(el, {
        rotation: rtl ? -200 : 200,
        ease: 'none',
        scrollTrigger: { trigger: el, start: 'top 70%', end: 'bottom top', scrub: 0.8 },
      });
    }

    for (const el of all('[data-sheen]')) {
      gsap.fromTo(
        el,
        { '--sheen': '-60%' },
        {
          '--sheen': '160%',
          ease: 'none',
          scrollTrigger: { trigger: el, start: 'top bottom', end: 'bottom top', scrub: true },
        },
      );
    }
  });

  return (
    <div ref={ref} className={`rc-page ${className}`.trim()}>
      {children}
    </div>
  );
}
