import * as React from 'react';

type AnyProps = Record<string, unknown>;

function setRef<T>(ref: React.Ref<T> | undefined, node: T | null) {
  if (typeof ref === 'function') ref(node);
  else if (ref) (ref as React.RefObject<T | null>).current = node;
}

/** Merge the props `<Slot>` was given into its one child's: handlers both run (the child's first), `style` and `className` combine, anything else is the child's unless the slot sets it. */
function mergeProps(slotProps: AnyProps, childProps: AnyProps): AnyProps {
  const merged: AnyProps = { ...slotProps, ...childProps };
  for (const key of Object.keys(childProps)) {
    const slotValue = slotProps[key];
    const childValue = childProps[key];
    if (/^on[A-Z]/.test(key) && typeof slotValue === 'function' && typeof childValue === 'function') {
      merged[key] = (...args: unknown[]) => {
        childValue(...args);
        slotValue(...args);
      };
    } else if (key === 'style') {
      merged[key] = { ...(slotValue as object), ...(childValue as object) };
    } else if (key === 'className') {
      merged[key] = [slotValue, childValue].filter(Boolean).join(' ');
    }
  }
  return merged;
}

/**
 * Renders its single child element with this component's props merged in — the `asChild` mechanism: `<Button asChild>
 * <Link/></Button>` is a link that looks and behaves like a button. Replaces `@radix-ui/react-slot`, whose
 * `Slottable` and lazy-child handling nothing here uses.
 */
export function Slot({
  children,
  ref,
  ...slotProps
}: React.HTMLAttributes<HTMLElement> & { ref?: React.Ref<HTMLElement>; children?: React.ReactNode }) {
  if (!React.isValidElement(children)) return React.Children.count(children) > 1 ? React.Children.only(null) : null;
  const child = children as React.ReactElement<AnyProps & { ref?: React.Ref<HTMLElement> }>;
  const childRef = child.props.ref;
  return React.cloneElement(child, {
    ...mergeProps(slotProps as AnyProps, child.props),
    ref: (node: HTMLElement | null) => {
      setRef(ref, node);
      setRef(childRef, node);
    },
  } as AnyProps);
}
