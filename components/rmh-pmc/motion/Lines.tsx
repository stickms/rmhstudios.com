import { useGsapScope } from './useGsapScope';
import { groupLines } from './lines-math';

type LinesTag = 'h1' | 'h2' | 'p';

const START_Y = 110;

/**
 * A heading whose wrapped lines rise out of a mask, once, when it is 88% into
 * the viewport. The server renders the plain text. On the client the text is
 * split into the lines the browser actually wrapped it into, and once the
 * reveal ends the plain text node is restored, so wrapping, selection,
 * translation and RTL stay native. Reduced motion changes nothing.
 */
export function Lines({ as: Tag, className, text }: { as: LinesTag; className?: string; text: string }) {
  const ref = useGsapScope<HTMLElement>(({ gsap, ScrollTrigger, reduced }) => {
    const el = ref.current;
    if (!el || reduced) return;

    let cancelled = false;
    let done = false;
    let started = false;
    let inners: HTMLElement[] = [];
    let tween: gsap.core.Tween | null = null;
    let trigger: ScrollTrigger | null = null;
    let observer: ResizeObserver | null = null;
    let timer = 0;
    let width = 0;

    const unsplit = () => {
      el.textContent = text;
      el.removeAttribute('aria-label');
      inners = [];
    };

    // Returns false (leaving plain text) when a word wraps inside itself, since line grouping works on whole words.
    const split = (): boolean => {
      const words = text.split(/\s+/).filter(Boolean);
      el.textContent = '';
      const spans = words.map((w, i) => {
        const span = document.createElement('span');
        span.textContent = w;
        el.appendChild(span);
        if (i < words.length - 1) el.appendChild(document.createTextNode(' '));
        return span;
      });
      if (spans.some((s) => s.getClientRects().length > 1)) {
        unsplit();
        return false;
      }
      const groups = groupLines(spans.map((s) => s.offsetTop));
      el.textContent = '';
      inners = groups.map((group) => {
        const mask = document.createElement('span');
        mask.className = 'rmhp-line';
        mask.setAttribute('aria-hidden', 'true');
        const inner = document.createElement('span');
        inner.className = 'rmhp-line-in';
        inner.textContent = group.map((i) => words[i]).join(' ');
        mask.appendChild(inner);
        el.appendChild(mask);
        return inner;
      });
      el.setAttribute('aria-label', text);
      gsap.set(inners, { yPercent: START_Y });
      return true;
    };

    const play = (progress = 0) => {
      started = true;
      tween = gsap.to(inners, {
        yPercent: 0,
        duration: 0.9,
        ease: 'power4.out',
        stagger: 0.08,
        onComplete: () => {
          done = true;
          unsplit();
        },
      });
      if (progress > 0) tween.progress(progress);
    };

    const setup = () => {
      if (cancelled) return;
      width = el.clientWidth;
      // Never blank and replay a heading the visitor can already see.
      if (el.getBoundingClientRect().top < window.innerHeight * 0.88) return;
      if (!split()) return;
      trigger = ScrollTrigger.create({ trigger: el, start: 'top 88%', once: true, onEnter: () => play() });
      if (typeof ResizeObserver === 'undefined') return;
      observer = new ResizeObserver(() => {
        if (done || el.clientWidth === width) return;
        window.clearTimeout(timer);
        timer = window.setTimeout(() => {
          if (done || el.clientWidth === width) return;
          width = el.clientWidth;
          const progress = tween ? tween.progress() : 0;
          tween?.kill();
          tween = null;
          if (!split()) {
            done = true;
            trigger?.kill();
            return;
          }
          if (started) play(progress);
        }, 150);
      });
      observer.observe(el);
    };

    if (typeof document === 'undefined' || !document.fonts || document.fonts.status === 'loaded') {
      setup();
    } else {
      void document.fonts.ready.then(setup);
    }

    return () => {
      cancelled = true;
      window.clearTimeout(timer);
      observer?.disconnect();
      trigger?.kill();
      tween?.kill();
      if (!done && inners.length) unsplit();
    };
  }, [text]);

  const El = Tag as 'h2';
  return (
    <El ref={ref as React.RefObject<HTMLHeadingElement>} className={className}>
      {text}
    </El>
  );
}
