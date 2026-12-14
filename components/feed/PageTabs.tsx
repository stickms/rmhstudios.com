/**
 * PageTabs — where a page's tab strip sits, and what sits under it.
 *
 * `Tabs` already guarantees the strip itself looks the same everywhere
 * (one sheet, equal segments, full track — see its docblock). What it cannot
 * own is the *placement*: every tabbed page re-typed its own wrapper, and they
 * disagreed. Measured at 1600px, on a page column 800px wide:
 *
 *   Inbox, Communities, Store, Explore   strip 766px at x=384
 *   Create (`.cstudio-tabs` gutters)     strip 710px at x=412
 *   Library (inside the explorer card)   strip 694px at x=420
 *
 * Three different strip widths on six pages, plus two different sizes (`sm` on
 * Inbox and Explore, default on the rest) and `iconOnly` on two — so Create
 * showed "User B…" and "AI Pers…" where its neighbours showed labels. This
 * component is the one answer: same gutters, same size, labels always.
 *
 * ## The search slot
 *
 * Search goes **below** the strip, never above it. Explore and the library both
 * had it above — Explore inside a sticky capsule that read as the page header,
 * the library inside a card that also swallowed the tabs — so on those two
 * pages the first thing under the title was a field, and on the other four it
 * was the tabs. Tabs first: they say what you are looking at, and the field
 * filters within it. Pass `search` and it lands in a matching gutter directly
 * under the strip.
 *
 * A page whose search belongs to one tab's panel (the Inbox searches messages,
 * not notifications) renders its own field inside that panel instead — same
 * `SearchField`, same position, just owned by the panel that filters.
 */

import type { ReactNode } from 'react';
import { Tabs, type TabItem, type TabRenderProps } from '@/components/ui/tabs';
import { cn } from '@/lib/utils';

interface PageTabsProps {
  tabs: TabItem[];
  value: string;
  /** Tablist mode. Omit only in link mode, where the `<Link>` navigates. */
  onChange?: (id: string) => void;
  /**
   * ARIA panel wiring — with it, tabs get `${idBase}-tab-${id}` /
   * `aria-controls="${idBase}-panel-${id}"` and the page renders matching
   * `role="tabpanel"` elements. Pass it unless the tabs switch whole routes.
   */
  idBase?: string;
  /**
   * Link mode (§16.2) — render each tab as the caller's element, typically a
   * TanStack `<Link>`, so route tabs stay crawlable and prefetched.
   * `Tabs` still owns the sheet, capsule and morph; this component still
   * owns the gutter. Without the passthrough a page whose tabs switch routes
   * had to drop to `Tabs` directly and re-type the placement by hand,
   * which is the exact drift this component exists to end.
   */
  renderTab?: (tab: TabItem, props: TabRenderProps) => ReactNode;
  /** Accessible name for the tablist (already translated). */
  'aria-label'?: string;
  /** Optional search field, rendered in a matching gutter below the strip. */
  search?: ReactNode;
  /**
   * The page's one "New …" quiet pill, for a tab with no search or filter row of its own (a tab that has one puts
   * "New" at that row's end instead). It sits at the end of the strip's row, and drops under it, still at the end,
   * when the two cannot share the line (page-consistency, "The New action").
   */
  action?: ReactNode;
  /**
   * A route strip that every page of its section draws (`StudyTabs`, `StudioTabs`): the section's pending views draw it
   * too, so when a page replaces its pending view the strip stays put and takes no fade (`markRouteArrival('held')`).
   */
  held?: boolean;
  /** Warm a tab's data before it is picked (see `Tabs`' `prefetch`). */
  prefetch?: (id: string) => void;
}

export function PageTabs({
  tabs,
  value,
  onChange,
  idBase,
  renderTab,
  'aria-label': ariaLabel,
  search,
  action,
  held,
  prefetch,
}: PageTabsProps) {
  return (
    <div data-slot="page-controls" data-route-held={held ? '' : undefined} className="page-controls">
      <div className={cn(search ? 'mb-2' : 'mb-3', action && 'flex flex-wrap items-center gap-2 [&>:first-child]:min-w-0')}>
        <Tabs
          tabs={tabs}
          value={value}
          onChange={onChange}
          idBase={idBase}
          renderTab={renderTab}
          aria-label={ariaLabel}
          prefetch={prefetch}
        />
        {action && <div className="ms-auto shrink-0">{action}</div>}
      </div>
      {search && <div className="mb-3">{search}</div>}
    </div>
  );
}
