import * as React from 'react';

import { cn } from '@/lib/utils';

/**
 * Steel M6: a skeleton is a still `--site-bg-subtle` block. No pulse, no shimmer, no sweep. It holds the shape of the
 * content that replaces it so nothing shifts when the content arrives.
 *
 * A skeleton stands in for CONTENT only. Chrome that does not need the data (a page title, a tab strip, a toolbar, a
 * dialog's frame, a form's controls, a column heading) renders for real from the first frame and the skeleton fills
 * only the part that is waiting.
 */
function Skeleton({ className, ...props }: React.ComponentProps<'div'>) {
  // The default radius only when the caller names none. `cn()` does not know `rounded-site-sm` is a radius (it is a
  // theme token, not one of tailwind-merge's sizes), so `rounded-full` beside it kept both and the stylesheet's order
  // won: every round placeholder (an avatar, a disc) drew as a rounded square.
  const radius = className && /(^|\s)rounded(-|\s|$)/.test(className) ? undefined : 'rounded-site-sm';
  return <div data-slot="skeleton" className={cn(radius, 'bg-site-bg-subtle', className)} {...props} />;
}

/** The Steel type roles a line of placeholder text can stand in for (app/styles/steel-type.css). */
type SkeletonTextRole = 't-title' | 't-heading' | 't-body' | 't-post' | 't-prose' | 't-label' | 't-meta';

/** Widths for successive lines when the caller gives none: full lines with a short last line, like a real paragraph. */
const DEFAULT_LINE_WIDTHS = ['100%', '92%', '96%', '88%', '94%', '64%'];

/**
 * Placeholder text that takes exactly the space the real text will. Each line is one LINE BOX of the given type role
 * (`1lh` of its font size and line height), with a glyph-height block centred inside it, so `lines={3}` of `t-post` is as
 * tall as three lines of a real post. A bare `<Skeleton className="h-3.5">` per line with `mt-2` gaps is shorter than
 * the text it stands for (three t-post lines are 67.5px; three 14px bars with 8px gaps are 58px) and the page jumps when
 * the text lands; this is the fix for that whole family.
 *
 * Widths are inline-size, so a short last line ends at the inline end in Arabic as it does in English.
 */
function SkeletonText({
  variant = 't-body',
  lines = 1,
  widths,
  className,
  lineClassName,
}: {
  /** The type class of the text this stands in for. */
  variant?: SkeletonTextRole;
  /** How many lines the real text usually takes. */
  lines?: number;
  /** Per-line inline sizes (any CSS length); the last entry repeats. Defaults to a paragraph's ragged edge. */
  widths?: Array<string | number>;
  className?: string;
  /** Extra classes on each line box (a margin between them, say). */
  lineClassName?: string;
}) {
  const ws = widths && widths.length > 0 ? widths : lines === 1 ? ['60%'] : DEFAULT_LINE_WIDTHS;
  return (
    <div data-slot="skeleton-text" aria-hidden className={className}>
      {Array.from({ length: lines }, (_, i) => {
        const w = ws[Math.min(i, ws.length - 1)];
        const isLast = lines > 1 && i === lines - 1 && !widths;
        return (
          <div key={i} className={cn(variant, 'flex h-[1lh] items-center', lineClassName)}>
            <Skeleton
              className="h-[0.72em] max-w-full"
              style={{ inlineSize: isLast ? DEFAULT_LINE_WIDTHS[DEFAULT_LINE_WIDTHS.length - 1] : typeof w === 'number' ? `${w}px` : w }}
            />
          </div>
        );
      })}
    </div>
  );
}

export { Skeleton, SkeletonText };
export type { SkeletonTextRole };
