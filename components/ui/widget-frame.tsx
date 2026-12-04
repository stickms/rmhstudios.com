import * as React from 'react';
import type { LucideIcon } from 'lucide-react';

import { cn } from '@/lib/utils';
import { EmptyState } from '@/components/ui/empty-state';
import { useTranslation } from 'react-i18next';
import { SkeletonText } from '@/components/ui/skeleton';
import { useArrival } from '@/components/ui/arrive';

/**
 * WidgetFrame (groundwork G3) — the shared modular-block surface used by both
 * the profile showcase modules (§12) and the home dashboard widgets (§15) in
 * `docs/plans/2026-07-20-parity-qol-customization-design.md`.
 *
 * It is a `Card` (Steel S1: no background and no border, so the block is a header
 * rule and its rows on the page) with a consistent header, loading skeleton, and
 * `EmptyState`-backed zero state, so every modular block across the site shares
 * one empty state and one skeleton instead of each feature reinventing them.
 *
 * ```tsx
 * <WidgetFrame title="Achievements" icon={Trophy} action={<Button size="xs" />}>
 * {items.length ? <Grid items={items} /> : null}
 * </WidgetFrame>
 * ```
 * Pass `loading` for the skeleton (and `skeleton` for one in the body's own shape: a grid of tiles, one big number,
 * a paragraph; the default is three lines of body text), or `empty` (+ optional `emptyIcon`/
 * `emptyDescription`) to render the zero state when the block has no content.
 */
export interface WidgetFrameProps {
  /** Block heading. */
  title: React.ReactNode;
  /** Optional heading icon (decorative). */
  icon?: LucideIcon;
  /** Right-aligned header slot (e.g. an "edit" / "see all" control). */
  action?: React.ReactNode;
  /** Show the loading skeleton instead of children. */
  loading?: boolean;
  /**
   * The first load's placeholder, in the body's own shape (built from `Skeleton` / `SkeletonText` and the body's
   * classes). Defaults to three lines of body text. Drawn inside a labelled status, so it needs no role of its own.
   */
  skeleton?: React.ReactNode;
  /** The status's name while loading. Defaults to "Loading". */
  loadingLabel?: string;
  /** Render the empty state instead of children. */
  empty?: boolean;
  emptyIcon?: LucideIcon;
  emptyTitle?: React.ReactNode;
  emptyDescription?: React.ReactNode;
  emptyAction?: React.ReactNode;
  className?: string;
  /** Body content (ignored when `loading` or `empty`). */
  children?: React.ReactNode;
}

export function WidgetFrame({
  title,
  icon: Icon,
  action,
  loading = false,
  skeleton,
  loadingLabel,
  empty = false,
  emptyIcon,
  emptyTitle,
  emptyDescription,
  emptyAction,
  className,
  children,
}: WidgetFrameProps) {
  // Once a widget has real content, background refreshes keep that subtree
  // mounted. This protects charts/media/local state from restarting just because
  // the widget is fetching a fresher snapshot.
  const hasResolved = React.useRef(!loading);
  if (!loading) hasResolved.current = true;
  const initialLoading = loading && !hasResolved.current;
  // Steel M9: the body replaces the first skeleton with a fade, opacity only.
  const arrival = useArrival(!initialLoading);
  const { t } = useTranslation('c-ui');

  return (
    <div data-slot="widget-frame" className={cn('flex flex-col overflow-hidden text-site-text', className)}>
      <div className="flex items-center justify-between gap-2 px-4 py-3 border-b border-site-border">
        <h3 className="flex items-center gap-2 text-sm font-semibold text-site-text">
          {Icon ? <Icon className="h-4 w-4 text-site-text-muted" aria-hidden /> : null}
          <span className="truncate">{title}</span>
        </h3>
        {action ? <div className="shrink-0">{action}</div> : null}
      </div>

      <div className="px-4 py-3" aria-busy={loading}>
        {initialLoading ? (
          <div role="status" aria-label={loadingLabel ?? t('widget-loading', { defaultValue: 'Loading' })}>
            <div aria-hidden>
              {skeleton ?? <SkeletonText variant="t-body" lines={3} widths={['75%', '50%', '66%']} />}
            </div>
          </div>
        ) : (
          <div
            className={cn(
              'transition-opacity duration-site-fast',
              loading && hasResolved.current && 'opacity-70',
              arrival,
            )}
          >
            {empty ? (
              <EmptyState
                icon={emptyIcon ?? Icon}
                title={emptyTitle}
                description={emptyDescription}
                action={emptyAction}
                className="py-8"
              />
            ) : (
              children
            )}
          </div>
        )}
      </div>
    </div>
  );
}
