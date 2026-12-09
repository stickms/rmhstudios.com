import { useRef } from 'react';
import { cn } from '@/lib/utils';
import { GlideIndicator, useTabGlide } from '@/components/ui/use-tab-glide';

export interface FilterChip {
  id: string;
  label: React.ReactNode;
  count?: number;
}

/**
 * A second-level filter under a page's tabs (Meniscus, docs/page-consistency.md): text chips on the bare ground, the
 * chosen one a pool-2 droplet in 600 (weight and shape as well as tone, never colour alone). Quieter than the capsule
 * tabs on purpose, so a page that has both reads as two levels, not two equal bars. Toggle buttons with
 * `aria-pressed`; 44px tall; the row scrolls sideways, without a bar, when it outgrows the line. The droplet glides
 * from chip to chip (M8, components/ui/use-tab-glide.tsx; drawn in components/ui/liquid.css).
 */
export function FilterChips({
  chips,
  value,
  onChange,
  className,
  'aria-label': ariaLabel,
}: {
  chips: FilterChip[];
  value: string;
  onChange: (id: string) => void;
  className?: string;
  'aria-label': string;
}) {
  const rowRef = useRef<HTMLDivElement | null>(null);
  const indicatorRef = useRef<HTMLSpanElement | null>(null);
  useTabGlide(rowRef, indicatorRef, value, ":scope > [aria-pressed='true']");
  return (
    <div
      ref={rowRef}
      role="group"
      aria-label={ariaLabel}
      data-slot="filter-chips"
      className={cn(
        'relative flex min-w-0 gap-1 overflow-x-auto overscroll-x-contain [scrollbar-width:none] [&::-webkit-scrollbar]:hidden',
        className,
      )}
    >
      <GlideIndicator ref={indicatorRef} />
      {chips.map((chip) => {
        const on = chip.id === value;
        // Only the ink fades, in step with the glide; the droplet is the glide's, so a fading fill here would flash
        // in as the indicator hands it back.
        return (
          <button
            key={chip.id}
            type="button"
            aria-pressed={on}
            onClick={() => onChange(chip.id)}
            className={cn(
              'inline-flex min-h-11 min-w-11 shrink-0 items-center justify-center gap-1.5 rounded-full px-3.5 text-sm whitespace-nowrap transition-[color] duration-(--m8) ease-(--m4-curve)',
              on
                ? 'bg-(--lq-pool-2) font-semibold text-site-text'
                : 'font-medium text-site-text-muted hover:text-site-text',
            )}
          >
            {chip.label}
            {chip.count !== undefined ? (
              <span className="font-normal text-site-text-muted tabular-nums">{chip.count}</span>
            ) : null}
          </button>
        );
      })}
    </div>
  );
}
