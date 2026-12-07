import type { LucideIcon } from 'lucide-react';
import { Button, type ButtonProps } from './button';

type IconButtonProps = ButtonProps & {
  /** Required: the accessible name and the hover title. */
  label: string;
  icon?: LucideIcon;
};

/** An icon-only button that cannot ship without a name. */
export function IconButton({
  label,
  icon: Icon,
  children,
  variant = 'ghost',
  size = 'icon-sm',
  ...props
}: IconButtonProps) {
  return (
    <Button variant={variant} size={size} aria-label={label} title={label} {...props}>
      {Icon ? <Icon aria-hidden /> : children}
    </Button>
  );
}
