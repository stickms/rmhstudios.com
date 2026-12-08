import { cn } from '@/lib/utils';

interface SwitchProps {
  checked: boolean;
  onCheckedChange: (checked: boolean) => void;
  disabled?: boolean;
  id?: string;
  className?: string;
  'aria-label'?: string;
  'aria-labelledby'?: string;
  'aria-describedby'?: string;
}

/**
 * An accessible on/off toggle (role="switch"). Track 44 x 20px, fully rounded, `--site-border` off and `--site-accent`
 * on; on the site tier (inside `.site-shell`, Meniscus spec 13: the one accent is for links, tags, the live dot and
 * focus) "on" is ink and the thumb is flat. The thumb is a plain 16px `--site-bg` circle that slides 24px toward the
 * inline end in 140 ms (M2), so it mirrors in RTL. The 44 x 44px hit area is the button's own `::after` (A3).
 */
export function Switch({ checked, onCheckedChange, disabled, className, ...rest }: SwitchProps) {
  return (
    <span className={cn('inline-flex shrink-0', className)}>
      <button
        type="button"
        role="switch"
        aria-checked={checked}
        disabled={disabled}
        data-slot="switch"
        onClick={() => onCheckedChange(!checked)}
        className={cn(
          "relative block h-5 w-11 shrink-0 rounded-full bg-site-border transition-[background-color] duration-(--m1) ease-[ease] after:absolute after:inset-x-0 after:-inset-y-3 after:content-['']",
          checked && 'bg-site-accent in-[.site-shell]:bg-site-text',
          disabled ? 'cursor-not-allowed opacity-50' : 'cursor-pointer',
        )}
        {...rest}
      >
        <span
          aria-hidden="true"
          className={cn(
            'absolute top-0.5 start-0.5 block size-4 rounded-full bg-site-bg shadow-sm transition-[translate] duration-(--m2) ease-[ease] in-[.site-shell]:shadow-none motion-reduce:transition-none',
            checked ? 'translate-x-6 rtl:-translate-x-6' : 'translate-x-0',
          )}
        />
      </button>
    </span>
  );
}
