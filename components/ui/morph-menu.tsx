import * as React from 'react';
import { ArrowLeft, Menu, X } from 'lucide-react';

import { cn } from '@/lib/utils';

/**
 * A no-script morph menu: a round button that grows into a tall panel of destinations in groups; choosing a row opens
 * a second panel beside the list, out of a round marker level with that row, holding cards.
 *
 * It is markup and CSS only (HTML `popover` and `popovertarget`, CSS anchor positioning, `@starting-style`), so it works
 * in a server-rendered document that ships no JavaScript (a `staticDocument` hub page) and, identically, inside the
 * hydrated app. A pure function component: no handlers, no state, no effects, no refs.
 *
 * The stylesheet is NOT imported here. A route links `components/ui/morph-menu.css` from its `head()` with `?url`
 * (as hubs link `components/hubs/hubs.css`), so it stays out of the site-wide entry. Every string arrives as a prop
 * (the consumer calls `t()`).
 *
 * Geometry is owned here: the CSS lays rows out at the constants below, and each row carries its centre (`--mm-row-y`,
 * px from the menu's top) so its panel can grow out of that point. Keep a row's label to one line.
 *
 * Keyboard: the trigger opens the menu and focus lands on its close button (`autofocus`); a row opens its panel and
 * focus lands on the panel's back button; Escape closes the panel, then the menu; closing returns focus to the opener.
 */

/** px. The fixed geometry morph-menu.css lays out; `morphMenuLayout` and the stylesheet must agree. */
export const MORPH_MENU = {
  /** Inline size of the list panel. */
  width: 360,
  /** Padding of the list panel. */
  padding: 12,
  /** The panel's 1px (transparent, rim-painted) border: rows are measured from its outer top edge. */
  border: 1,
  /** Height of the close row at the top. */
  closeRow: 44,
  /** Height of a group heading. */
  heading: 36,
  /** Minimum height of a row (a label is one line, so exactly this). */
  row: 52,
  /** Space between groups. */
  groupGap: 8,
  /** Space above the footer slot. */
  footerGap: 12,
  /** Most rows the marker can follow (the stylesheet carries one rule set per row index). */
  maxRows: 24,
} as const;

export interface MorphMenuItem {
  id: string;
  /** Plain name, for aria. */
  name: string;
  /** The row's content. */
  label: React.ReactNode;
  /** Cards. */
  panel: React.ReactNode;
}

export interface MorphMenuGroup {
  id: string;
  label: string;
  items: MorphMenuItem[];
}

export interface MorphMenuProps {
  /** Id of the menu panel; each second panel is `${id}-${item.id}`. */
  id: string;
  /** Accessible name of the trigger and of the panel. */
  label: string;
  closeLabel: string;
  backLabel: string;
  groups: MorphMenuGroup[];
  footer?: React.ReactNode;
  className?: string;
}

export interface MorphMenuLayoutRow {
  groupId: string;
  itemId: string;
  /** Row ordinal across all groups. */
  k: number;
  /** Arrival step: the first group's rows 0..n-1, every later row and heading n. */
  step: number;
  /** Row centre, px from the menu's top (outer) edge. */
  y: number;
}

export interface MorphMenuLayout {
  rows: MorphMenuLayoutRow[];
  /** Step of each group's heading, by group index. */
  headingSteps: number[];
}

/** Steps and row centres for `groups`, from the fixed geometry. Pure, so a test can pin it. */
export function morphMenuLayout(groups: readonly MorphMenuGroup[]): MorphMenuLayout {
  const g = MORPH_MENU;
  const firstCount = groups[0]?.items.length ?? 0;
  const rows: MorphMenuLayoutRow[] = [];
  const headingSteps: number[] = [];
  let top = g.border + g.padding + g.closeRow;
  let k = 0;
  groups.forEach((group, gi) => {
    if (gi > 0) top += g.groupGap;
    headingSteps.push(gi === 0 ? 0 : firstCount);
    top += g.heading;
    group.items.forEach((item, ri) => {
      rows.push({
        groupId: group.id,
        itemId: item.id,
        k: k++,
        step: gi === 0 ? ri : firstCount,
        y: top + g.row / 2,
      });
      top += g.row;
    });
  });
  return { rows, headingSteps };
}

type CssVars = React.CSSProperties & Record<`--${string}`, string | number>;

export function MorphMenu({ id, label, closeLabel, backLabel, groups, footer, className }: MorphMenuProps) {
  const layout = morphMenuLayout(groups);
  const rootStyle: CssVars = {};
  for (const row of layout.rows) rootStyle[`--mm-y-${row.k}`] = `${row.y}px`;
  let k = 0;

  return (
    <>
      <button
        type="button"
        popoverTarget={id}
        aria-controls={id}
        aria-label={label}
        data-slot="morph-menu-trigger"
        className="lq-act mm-trigger"
      >
        <Menu aria-hidden />
      </button>
      <div
        id={id}
        popover="auto"
        role="dialog"
        aria-label={label}
        data-slot="morph-menu"
        className={cn('mm surface-overlay', className)}
        style={rootStyle}
      >
        <button
          type="button"
          popoverTarget={id}
          popoverTargetAction="hide"
          autoFocus
          className="lq-act mm-close"
        >
          <X aria-hidden />
          <span className="mm-close__label">{closeLabel}</span>
        </button>
        <span className="mm-marker" aria-hidden />
        {groups.map((group, gi) => {
          const headingId = `${id}-${group.id}-heading`;
          return (
            <div key={group.id} role="group" aria-labelledby={headingId} className="mm-group">
              <p id={headingId} className="mm-heading t-meta" style={{ '--mm-step': layout.headingSteps[gi] } as CssVars}>
                {group.label}
              </p>
              {group.items.map((item) => {
                const row = layout.rows[k++]!;
                const panelId = `${id}-${item.id}`;
                const y = `${row.y}px`;
                return (
                  <React.Fragment key={item.id}>
                    <button
                      type="button"
                      popoverTarget={panelId}
                      aria-controls={panelId}
                      data-mm-k={row.k}
                      className="mm-row"
                      style={{ '--mm-step': row.step, '--mm-row-y': y } as CssVars}
                    >
                      {item.label}
                    </button>
                    <div
                      id={panelId}
                      popover="auto"
                      role="group"
                      aria-label={item.name}
                      data-slot="morph-menu-panel"
                      className="mm-panel surface-overlay"
                      style={{ '--mm-origin-y': y } as CssVars}
                    >
                      <button
                        type="button"
                        popoverTarget={panelId}
                        popoverTargetAction="hide"
                        autoFocus
                        className="lq-act mm-back"
                      >
                        <ArrowLeft aria-hidden />
                        <span>{backLabel}</span>
                      </button>
                      {item.panel}
                    </div>
                  </React.Fragment>
                );
              })}
            </div>
          );
        })}
        {footer ? <div className="mm-footer">{footer}</div> : null}
      </div>
    </>
  );
}

export interface MorphMenuCardProps extends React.ComponentProps<'div'> {
  /** Position in its panel: sets the arrival stagger. */
  index: number;
  variant: 'picture' | 'info';
}

/** A card in a second panel. `picture`: a pool matting an image 8px in. `info`: a tinted pool (`data-chip` colours it). */
export function MorphMenuCard({ index, variant, className, style, children, ...rest }: MorphMenuCardProps) {
  return (
    <div
      data-slot="morph-menu-card"
      data-variant={variant}
      {...rest}
      className={cn('mm-card', className)}
      style={{ ...style, '--mm-card-i': index } as CssVars}
    >
      {children}
    </div>
  );
}
