import { useGsapScope } from './useGsapScope';

/** A number that ticks to `value` once on enter (1.2s). The server renders the final value. */
export function Counter({
  value,
  prefix = '',
  suffix = '',
  className = '',
}: {
  value: number;
  prefix?: string;
  suffix?: string;
  className?: string;
}) {
  const ref = useGsapScope<HTMLSpanElement>(({ gsap, reduced }) => {
    const el = ref.current?.querySelector<HTMLElement>('.counter-n');
    if (!el || reduced) return;
    const state = { n: 0 };
    el.textContent = '0';
    gsap.to(state, {
      n: value,
      duration: 1.2,
      ease: 'power2.out',
      onUpdate: () => {
        el.textContent = String(Math.round(state.n));
      },
      onComplete: () => {
        el.textContent = String(value);
      },
      scrollTrigger: { trigger: ref.current, start: 'top 90%', once: true },
    });
    return () => {
      el.textContent = String(value);
    };
  }, [value]);
  return (
    <span ref={ref} className={`counter ${className}`.trim()}>
      {prefix}
      <span className="counter-n">{value}</span>
      {suffix}
    </span>
  );
}
