import { useEffect, useLayoutEffect, useRef } from 'react';
import type { ReactNode } from 'react';
import { gsap } from './gsap';
import { PIN_QUERY } from './prefers';

const useIsoLayoutEffect = typeof window !== 'undefined' ? useLayoutEffect : useEffect;

export interface Chapter {
  id: string;
  /** The rail's short label (a year, a step number). */
  mark: string;
  content: ReactNode;
}

/**
 * Chapters that turn like the pages of a coachbuilder's pattern book.
 *
 * Server HTML, small screens and reduced motion: the chapters stacked, each
 * complete. On a screen that can pin, the section holds and the chapters lie in
 * one frame: scrolling turns from one to the next (the leaving chapter lifts and
 * fades, the next rises into place) while the rail of marks fills in. Chapters
 * hold text only, so a chapter not yet turned to hides nothing: it is only transparent, never hidden from assistive tech.
 */
export function PinnedChapters({ chapters, label }: { chapters: Chapter[]; label: string }) {
  const ref = useRef<HTMLElement>(null);
  useIsoLayoutEffect(() => {
    const root = ref.current;
    if (!root) return;
    const mm = gsap.matchMedia(root);
    mm.add(PIN_QUERY, () => {
      const items = Array.from(root.querySelectorAll<HTMLElement>('.rmhc-chapter'));
      const marks = Array.from(root.querySelectorAll<HTMLElement>('.rmhc-chapter-mark'));
      if (items.length < 2) return;
      root.classList.add('is-pinned');
      // Stacked chapters overlap: only the one in view may take a click.
      gsap.set(items.slice(1), { opacity: 0, y: 60, pointerEvents: 'none' });
      gsap.set(marks.slice(1), { opacity: 0.4 });
      const tl = gsap.timeline({
        scrollTrigger: {
          trigger: root,
          start: 'top top',
          end: () => `+=${items.length * 70}%`,
          pin: true,
          scrub: 0.5,
          snap: { snapTo: 1 / (items.length - 1), duration: { min: 0.2, max: 0.5 }, ease: 'power1.inOut' },
        },
      });
      items.slice(1).forEach((item, i) => {
        tl.to(items[i]!, { opacity: 0, y: -60, duration: 0.5, ease: 'power2.in' }, i);
        tl.set(items[i]!, { pointerEvents: 'none' }, i + 0.4);
        tl.set(item, { pointerEvents: 'auto' }, i + 0.4);
        tl.to(item, { opacity: 1, y: 0, duration: 0.5, ease: 'power2.out' }, i + 0.4);
        tl.to(marks[i + 1]!, { opacity: 1, duration: 0.3 }, i + 0.4);
      });
      return () => root.classList.remove('is-pinned');
    });
    return () => mm.revert();
  }, [chapters.map((c) => c.id).join('|')]);

  return (
    <section ref={ref} className="rmhc-chapters" aria-label={label}>
      <div className="rmhc-wrap rmhc-chapters-inner">
        <ol className="rmhc-chapter-rail" aria-hidden="true">
          {chapters.map((c) => (
            <li key={c.id} className="rmhc-chapter-mark">
              {c.mark}
            </li>
          ))}
        </ol>
        <div className="rmhc-chapter-stack">
          {chapters.map((c) => (
            <article key={c.id} className="rmhc-chapter rmhc-frame">
              {c.content}
            </article>
          ))}
        </div>
      </div>
    </section>
  );
}
