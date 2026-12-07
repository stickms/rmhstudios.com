import * as React from 'react';
import { Loader2 } from 'lucide-react';
import { cn } from '@/lib/utils';
import { Slot } from './slot';

/**
 * RMH Ladder's button: an engraved plate. `default` is a ruled paper plate, `primary` the one sanguine-inked action
 * per view, `ghost` a bare line of type, `danger` a destructive plate (the label names the action). 40px high on a
 * fine pointer, 44px on touch. The API matches the site primitive it replaced, so call sites did not change.
 */
export type ButtonVariant = 'default' | 'primary' | 'ghost' | 'danger';
export type ButtonSize =
  'default' | 'xs' | 'sm' | 'lg' | 'icon' | 'icon-xs' | 'icon-sm' | 'icon-lg' | 'compact' | 'icon-compact';

export type ButtonProps = React.ComponentProps<'button'> & {
  variant?: ButtonVariant | null;
  size?: ButtonSize | null;
  asChild?: boolean;
  /** Show a spinner, disable interaction and set `aria-busy`; both labels reserve their width. */
  loading?: boolean;
  loadingText?: React.ReactNode;
};

export function Button({
  className,
  variant = 'default',
  size = 'default',
  asChild = false,
  loading,
  loadingText,
  disabled,
  children,
  ...props
}: ButtonProps) {
  const shared = {
    'data-slot': 'lx-button',
    'data-variant': variant ?? 'default',
    'data-size': size ?? 'default',
    className: cn('lx-btn', className),
  };
  if (asChild) {
    return (
      <Slot {...shared} aria-disabled={disabled || undefined} {...(props as React.HTMLAttributes<HTMLElement>)}>
        {children}
      </Slot>
    );
  }
  const hasLoadingState = loading !== undefined;
  return (
    <button {...shared} disabled={disabled || loading} aria-busy={loading || undefined} {...props}>
      {hasLoadingState ? (
        <span className="lx-btn__stack">
          <span
            className={cn('lx-btn__face', loading && 'is-hidden')}
            aria-hidden={loading && loadingText ? true : undefined}
          >
            {children}
          </span>
          <span
            className={cn('lx-btn__face', !loading && 'is-invisible')}
            aria-hidden={!loading || !loadingText ? true : undefined}
          >
            <Loader2 className={loading ? 'lx-spin' : undefined} aria-hidden />
            {loadingText}
          </span>
        </span>
      ) : typeof children === 'string' || typeof children === 'number' ? (
        <span className="contents">{children}</span>
      ) : (
        children
      )}
    </button>
  );
}
