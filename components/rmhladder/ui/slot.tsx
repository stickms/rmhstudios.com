import * as React from 'react';
import { cn } from '@/lib/utils';

/**
 * The ladder kit's `asChild`: hands the props (class, handlers, aria) to the single child element instead of
 * rendering a wrapper, so a `<Link>` can wear a button's look. Handlers on both run, the child's first.
 */
export function Slot({
  children,
  className,
  ...props
}: React.HTMLAttributes<HTMLElement> & { children?: React.ReactNode; [key: `data-${string}`]: unknown }) {
  if (!React.isValidElement<Record<string, unknown>>(children)) return null;
  const childProps = children.props;
  const merged: Record<string, unknown> = { ...props, ...childProps };
  for (const key of Object.keys(props)) {
    const ours = (props as Record<string, unknown>)[key];
    const theirs = childProps[key];
    if (/^on[A-Z]/.test(key) && typeof ours === 'function' && typeof theirs === 'function') {
      merged[key] = (...args: unknown[]) => {
        (theirs as (...a: unknown[]) => void)(...args);
        (ours as (...a: unknown[]) => void)(...args);
      };
    }
  }
  merged.className = cn(className, childProps.className as string | undefined);
  return React.cloneElement(children, merged);
}
