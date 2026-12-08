import { cn } from '@/lib/utils';

export interface FilterChip {
  id: string;
  label: React.ReactNode;
  count?: number;
}

/**
 * A second-level filter under a page's tabs (Meniscus, docs/page-consistency.md): text chips on the bare ground, the
 * chosen one a pool-2 droplet in 600 (weight and shape as well as tone, never colour alone). Quieter than the capsule
 * tabs on purpose, so a page that has both reads as two levels, not two equal bars. Toggle buttons with
 * `aria-pressed`; 44px tall; the row scrolls sideways, without a bar, when it outgrows the line.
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
  return (
    <div
      role="group"
      aria-label={ariaLabel}
      className={cn(
        'flex min-w-0 gap-1 overflow-x-auto overscroll-x-contain [scrollbar-width:none] [&::-webkit-scrollbar]:hidden',
        className,
      )}
    >
      {chips.map((chip) => {
        const on = chip.id === value;
        return (
          <button
            key={chip.id}
            type="button"
            aria-pressed={on}
            onClick={() => onChange(chip.id)}
            className={cn(
              'inline-flex min-h-11 min-w-11 shrink-0 items-center justify-center gap-1.5 rounded-full px-3.5 text-sm whitespace-nowrap transition-colors duration-(--m1) ease-[ease]',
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
