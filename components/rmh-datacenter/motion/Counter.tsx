import { useGsapScope } from './useGsapScope';

/**
 * A figure that counts up to `value` once on enter (1.4s), keeping `decimals` places. The server renders the final
 * value, and so does reduced motion; the count is decoration over a number that is always true.
 */
export function Counter({
  value,
  decimals = 0,
  prefix = '',
  suffix = '',
  className = '',
}: {
  value: number;
  decimals?: number;
  prefix?: string;
  suffix?: string;
  className?: string;
}) {
  const final = value.toFixed(decimals);
  const ref = useGsapScope<HTMLSpanElement>(({ gsap, reduced }) => {
    const el = ref.current?.querySelector<HTMLElement>('.dc-counter-n');
    if (!el || reduced) return;
    const state = { n: 0 };
    el.textContent = (0).toFixed(decimals);
    gsap.to(state, {
      n: value,
      duration: 1.4,
      ease: 'power2.out',
      onUpdate: () => {
        el.textContent = state.n.toFixed(decimals);
      },
      onComplete: () => {
        el.textContent = final;
      },
      scrollTrigger: { trigger: ref.current, start: 'top 92%', once: true },
    });
    return () => {
      el.textContent = final;
    };
  }, [value, decimals]);
  return (
    <span ref={ref} className={`dc-counter ${className}`.trim()}>
      {prefix}
      <span className="dc-counter-n">{final}</span>
      {suffix}
    </span>
  );
}
