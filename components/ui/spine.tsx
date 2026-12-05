import type { ComponentPropsWithoutRef, ComponentPropsWithRef, CSSProperties, ElementType, ReactNode } from 'react';
import type { SurfaceKind } from '@/lib/flyover/types';
import { cn } from '@/lib/utils';
import './spine.css';

/**
 * The spine (Steel section 7): the system's one structural signature. A 1px line down the inline-start side of a
 * content column; items hang on it with a dot and section headings ("stations") with a hollow dot.
 *
 * Pure markup and CSS (P1): there are no hooks and no effects in this file, and nothing is measured. In RTL locales the
 * line moves to the right because every offset is a logical property (P5). What the spine means on each page is fixed by
 * the recipes in section 10 (P4); one spine per column, and the only nested spine is the replies to a reply (P2).
 *
 * ```tsx
 * <Spine role="feed" aria-label="Feed">
 *   <SpineItem as="article">…a post…</SpineItem>
 *   <SpineItem dot={false}>…a form…</SpineItem>
 * </Spine>
 * ```
 *
 * `flyover` marks the spine as a flyover surface (docs/flyover.md): it renders the `data-flyover-surface` attribute, and
 * `components/flyover/flyover.css` tilts the spine's rows at the edges of the screen from the scroll position alone.
 */
export function Spine({
  children,
  className,
  flyover,
  ...props
}: {
  children: ReactNode;
  className?: string;
  flyover?: SurfaceKind;
} & Omit<ComponentPropsWithoutRef<'div'>, 'children' | 'className'>) {
  return (
    <div className={cn('spine', className)} data-flyover-surface={flyover} {...props}>
      {children}
    </div>
  );
}

type SpineItemTag = 'div' | 'article' | 'section';

export type SpineItemProps<T extends SpineItemTag = 'div'> = {
  /** A discrete item (a post, a row, a message from someone else) has a dot; running prose and forms do not (P3). */
  dot?: boolean;
  /** The element: `article` for a post (so a `role="feed"` spine is a real feed), `div` otherwise. */
  as?: T;
} & Omit<ComponentPropsWithRef<T>, 'as'>;

export function SpineItem<T extends SpineItemTag = 'div'>({ dot = true, as, className, ...props }: SpineItemProps<T>) {
  const Tag = (as ?? 'div') as ElementType;
  return <Tag className={cn('spine-item', className)} data-dot={dot ? undefined : 'false'} {...props} />;
}

/** The constellation planes a gate flies through: three, staggered on the timeline so at most two are drawn at once. */
const GATE_PLANES = [0, 1, 2];

/**
 * A section heading on the spine, with a hollow dot. It renders a real `<h2>` so the page outline is correct for screen
 * readers (the page's `<h1>` is its title).
 *
 * `gate` opens the section with a flyover gate (docs/flyover.md): a screen-tall passage before the heading where the
 * reader flies through planes of the constellation and the section's name comes out of the depth, the way
 * shopify.com/editions opens a section. Decoration only (`aria-hidden`), drawn and moved entirely by
 * `components/flyover/flyover.css` on the scroll timeline, and not shown at all unless the section is on a flying page.
 */
export function SpineStation({
  children,
  className,
  gate,
}: {
  children: ReactNode;
  className?: string;
  gate?: boolean;
}) {
  return (
    <>
      {gate && (
        <div className="fly-gate" aria-hidden="true">
          {GATE_PLANES.map((k) => (
            <img
              key={k}
              className="fly-gate__plane"
              src="/flyover/gate-plane.webp"
              alt=""
              width={2000}
              height={1500}
              loading="lazy"
              decoding="async"
              style={{ '--k': k } as CSSProperties}
            />
          ))}
          <span className="fly-gate__word fly-gate__word--line">{children}</span>
          <span className="fly-gate__word fly-gate__word--solid">{children}</span>
        </div>
      )}
      <h2 className={cn('spine-station t-label', className)}>{children}</h2>
    </>
  );
}
