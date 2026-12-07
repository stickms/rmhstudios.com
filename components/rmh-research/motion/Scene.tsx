/**
 * The academy's pinned scene: a section that holds still on screen while its
 * contents play out under the scroll (GSAP ScrollTrigger `pin` + `scrub`).
 *
 * Markup first. The server, a visitor without scripts, reduced motion and any
 * screen too small to hold a step all get FLOW MODE: an ordinary section with
 * every step stacked and every figure drawn in its end state (`--p: 1` in the
 * sheet). With motion allowed and room to fit, the scene arms itself:
 *
 *   - the section gains `.is-armed`, which stacks the steps in one cell and
 *     makes `.scene-pin` one viewport tall;
 *   - a scrubbed tween pins `.scene-pin` for `len - 1` viewports of scroll and
 *     writes its progress to `--p` (0 → 1) on the pin, which every CSS figure
 *     inside reads (`.sc-t` exposes `--t` for a step's own window, `--a`…`--b`);
 *   - the step whose window holds `--p` is `.is-current`; the others are
 *     `inert`, so a keyboard user only ever lands on what is visible;
 *   - progress dots (`[data-dot]`) light up to the current step.
 *
 * Reverting the scope (route change, unmount, or the screen leaving the query)
 * removes every class, attribute and property it added.
 */
import type { CSSProperties, HTMLAttributes, ReactNode } from 'react';
import { useGsapScope } from './useGsapScope';
import { PIN_ANY_QUERY, PIN_QUERY } from './prefers';

/** A CSS custom property in a `style` prop, without a cast at every call site. */
export function cssVars(vars: Record<`--${string}`, string | number>, base?: CSSProperties): CSSProperties {
  return { ...base, ...vars } as CSSProperties;
}

const r2 = (x: number) => Math.round(x * 100) / 100;

/** `--a`/`--b` (percent of the pinned span) for step `i` of `n`: steps tile the span. */
export function stepWindow(i: number, n: number): { a: number; b: number } {
  const s = 100 / Math.max(1, n);
  return { a: r2(i * s), b: r2(i * s + s) };
}

/** The step a progress `p` (0…1) falls in, for `n` steps. */
export function currentStep(p: number, n: number): number {
  if (n <= 1) return 0;
  return Math.max(0, Math.min(n - 1, Math.floor(p * n)));
}

export function Scene({
  len,
  steps = 1,
  className = '',
  pinClassName = '',
  pinSmall = false,
  id,
  children,
  ...rest
}: {
  /** Scroll length in viewports, the pinned screen included. */
  len: number;
  steps?: number;
  className?: string;
  pinClassName?: string;
  /** Pin on phones too: only for a scene written to fit a small screen. */
  pinSmall?: boolean;
  id?: string;
  children: ReactNode;
} & Omit<HTMLAttributes<HTMLElement>, 'className' | 'children' | 'id'>) {
  const ref = useGsapScope<HTMLElement>(
    ({ gsap, reduced }) => {
      const root = ref.current;
      const pin = root?.querySelector<HTMLElement>(':scope > .scene-pin');
      if (!root || !pin || reduced) return;
      const mm = gsap.matchMedia();
      mm.add(pinSmall ? PIN_ANY_QUERY : PIN_QUERY, () => {
        const stepEls = Array.from(pin.querySelectorAll<HTMLElement>('[data-step]'));
        const dots = Array.from(pin.querySelectorAll<HTMLElement>('[data-dot]'));
        root.classList.add('is-armed');
        pin.style.setProperty('--p', '0');
        let last = -1;
        const mark = (p: number) => {
          pin.style.setProperty('--p', p.toFixed(4));
          const idx = currentStep(p, steps);
          if (idx === last) return;
          last = idx;
          stepEls.forEach((el) => {
            const i = Number(el.dataset.step);
            const on = i === idx;
            el.classList.toggle('is-current', on);
            el.classList.toggle('is-past', i < idx);
            if (on) el.removeAttribute('inert');
            else el.setAttribute('inert', '');
          });
          dots.forEach((d) => {
            d.classList.toggle('is-on', Number(d.dataset.dot) <= idx);
            d.classList.toggle('is-now', Number(d.dataset.dot) === idx);
          });
        };
        mark(0);
        const proxy = { p: 0 };
        gsap.to(proxy, {
          p: 1,
          ease: 'none',
          onUpdate: () => mark(proxy.p),
          scrollTrigger: {
            trigger: root,
            start: 'top top',
            end: () => `+=${Math.max(0.5, len - 1) * window.innerHeight}`,
            pin,
            scrub: 0.6,
            anticipatePin: 1,
            invalidateOnRefresh: true,
          },
        });
        return () => {
          root.classList.remove('is-armed');
          pin.style.removeProperty('--p');
          stepEls.forEach((el) => {
            el.classList.remove('is-current', 'is-past');
            el.removeAttribute('inert');
          });
          dots.forEach((d) => d.classList.remove('is-on', 'is-now'));
        };
      });
      return () => mm.revert();
    },
    [len, steps, pinSmall],
  );

  return (
    <section ref={ref} id={id} className={`scene ${className}`.trim()} style={cssVars({ '--len': len, '--n': steps })} {...rest}>
      <div className={`scene-pin ${pinClassName}`.trim()}>{children}</div>
    </section>
  );
}

/** One step of a scene. Its window is `index`/`count` of the pinned span. */
export function Step({
  index,
  count,
  className = '',
  children,
  ...rest
}: {
  index: number;
  count: number;
  className?: string;
  children: ReactNode;
} & Omit<HTMLAttributes<HTMLDivElement>, 'className' | 'children'>) {
  const { a, b } = stepWindow(index, count);
  return (
    <div className={`sc-step ${className}`.trim()} data-step={index} style={cssVars({ '--a': a, '--b': b })} {...rest}>
      {children}
    </div>
  );
}

/** Progress dots, one per step; lit up to the current step while pinned. Hidden in flow mode. */
export function SceneDots({ count, className = '' }: { count: number; className?: string }) {
  return (
    <div className={`scene-dots ${className}`.trim()} aria-hidden="true">
      {Array.from({ length: count }, (_, i) => (
        <i key={i} className="sc-dot" data-dot={i} />
      ))}
    </div>
  );
}
