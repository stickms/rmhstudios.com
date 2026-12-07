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

/** An on/off lever (role="switch"): a ruled slot with a bolt that slides home. 44px hit area. */
export function Switch({ checked, onCheckedChange, disabled, className, ...rest }: SwitchProps) {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={checked}
      disabled={disabled}
      data-slot="lx-switch"
      onClick={() => onCheckedChange(!checked)}
      className={cn('lx-switch', className)}
      {...rest}
    >
      <span aria-hidden="true" className="lx-switch__bolt" />
    </button>
  );
}
