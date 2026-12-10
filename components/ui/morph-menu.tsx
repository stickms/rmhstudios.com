import * as React from 'react';
import { X } from 'lucide-react';

import { cn } from '@/lib/utils';

/**
 * A no-script morph panel: a folder (any box) is the trigger, and pressing it plays a morph from the folder's box into
 * a panel of cards.
 *
 * It is markup and CSS only (HTML `popover` and `popovertarget`, CSS anchor positioning, `@starting-style`), so it works
 * in a server-rendered document that ships no JavaScript (a `staticDocument` hub page) and, identically, inside the
 * hydrated app. Pure function components: no handlers, no state, no effects, no refs.
 *
 * The stylesheet is NOT imported here. A route links `components/ui/morph-menu.css` from its `head()` with `?url`
 * (as hubs link `components/hubs/hubs.css`), so it stays out of the site-wide entry. Every string arrives as a prop
 * (the consumer calls `t()`).
 *
 * The pieces, and what the consumer owes each:
 * - Host: the folder. `position: relative` (or sticky), `data-mp-host`, and `style={morphAnchorStyle(anchor)}`. Its
 *   transition list names `scale 320ms var(--lq-spring)`, so the press settles. `--mp-host-radius` is its corner.
 * - `MorphPanelTrigger`: a real button inside the host. Its `::after` is stretched over the whole host (the stretched
 *   link), so the host is the 44px target and a keyboard user has one stop per folder. Other links inside the host
 *   sit above it with `position: relative; z-index: 1`.
 * - `MorphPanel`: the popover, rendered right AFTER the host in the DOM, so when it closes the focus order continues
 *   from the folder. `anchor` is the same dashed ident as the host's. Closed, its box is the folder's top and bottom
 *   edges and the folder's width; open, it fills the window's height between its margins, so it grows out of the
 *   folder wherever the folder sits.
 *
 * Keyboard: the trigger opens the panel and focus lands on its close button (`autofocus`); Escape or the close button
 * closes it and focus returns to the trigger.
 */

type CssVars = React.CSSProperties & Record<`--${string}`, string | number>;

/** The style a host (the folder) wears so the panel can grow out of it. `anchor` is a dashed ident, e.g. `--mp-capital`. */
export function morphAnchorStyle(anchor: string): React.CSSProperties {
  return { anchorName: anchor } as React.CSSProperties;
}

export interface MorphPanelTriggerProps extends Omit<React.ComponentProps<'button'>, 'type'> {
  /** Id of the panel this opens. */
  panelId: string;
  /** The host's anchor ident; the trigger itself needs only the panel's id, it is accepted so a pair is declared once. */
  anchor?: string;
}

/** The folder's button. Its `::after` covers the host. Give it the text the folder already shows (it is its name). */
export function MorphPanelTrigger({ panelId, anchor: _anchor, className, children, ...rest }: MorphPanelTriggerProps) {
  return (
    <button
      type="button"
      {...rest}
      popoverTarget={panelId}
      aria-controls={panelId}
      data-slot="morph-panel-trigger"
      className={cn('mp-trigger', className)}
    >
      {children}
    </button>
  );
}

export interface MorphPanelProps {
  id: string;
  /** Accessible name of the panel. */
  label: string;
  closeLabel: string;
  /** The same dashed ident as the host's. */
  anchor: string;
  /** A `data-chip` value: the folder's own colour, which cross-fades into the sheet as the box grows. Optional. */
  tint?: string;
  className?: string;
  children: React.ReactNode;
}

export function MorphPanel({ id, label, closeLabel, anchor, tint, className, children }: MorphPanelProps) {
  const style: CssVars = { positionAnchor: anchor } as CssVars;
  return (
    <div
      id={id}
      popover="auto"
      role="dialog"
      aria-label={label}
      data-slot="morph-panel"
      className={cn('mp surface-overlay', className)}
      style={style}
    >
      <button type="button" popoverTarget={id} popoverTargetAction="hide" autoFocus className="lq-act mp-close">
        <X aria-hidden />
        <span className="mp-close__label">{closeLabel}</span>
      </button>
      {children}
      <span className="mp__tint" data-chip={tint} aria-hidden />
    </div>
  );
}

export interface MorphMenuCardProps extends React.ComponentProps<'div'> {
  /** Position in its panel: sets the arrival stagger. */
  index: number;
  variant: 'picture' | 'info';
}

/** A card in a panel. `picture`: a pool matting an image 8px in. `info`: a tinted pool (`data-chip` colours it). */
export function MorphMenuCard({ index, variant, className, style, children, ...rest }: MorphMenuCardProps) {
  return (
    <div
      data-slot="morph-menu-card"
      data-variant={variant}
      {...rest}
      className={cn('mp-card', className)}
      style={{ ...style, '--mp-card-i': index } as CssVars}
    >
      {children}
    </div>
  );
}
