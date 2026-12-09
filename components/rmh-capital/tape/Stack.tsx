/**
 * A stack: a pinned vertical block inside the tape. The tape stops moving sideways while the stack's column scrolls
 * up through its window, then moves on. One panel one screen wide plus a run (the column's overflow), with a frame
 * that sticks to the screen's inline start while the tape crosses the run.
 *
 * ```tsx
 * <Stack id="platform" tick={t('ax-firm-tick-platform', …)} labelledBy="platform-h"
 *   aside={<><Ink as="h2" id="platform-h" className="rc-t-display">…</Ink><p className="rc-t-body">…</p></>}>
 *   <StackItem id="record" tick={t('card1-title', …)}>…</StackItem>
 *   <StackItem id="risk" tick={t('card2-title', …)}>…</StackItem>
 * </Stack>
 * ```
 *
 * - The frame holds the `aside` (heading, lede, a figure or a scene), an index of the items generated from their
 *   ticks (the current one marked), a y-axis with a fill and a tick per item, and the window the column moves in.
 * - The window pages through the items: each stop heads the first item the one before it did not show whole (an item
 *   that is whole already has no stop of its own, so no press moves the column by one row), for Back, Forward, PageUp,
 *   PageDown and Space. The run is the column's travel plus half a screen of hold, where the current item moves on one
 *   after another; it never reserves a screen per item. A stack with a stage (a drawing in the aside) keeps a stop per
 *   item. The rail's readout names the item on the reading line (or interpolates the items' `x`), and the rail says y
 *   with the stack's `axis` label while pinned.
 * - `pace="rows"`: for a stage over a list of short rows, the last rows (which fit the window together) stop one row
 *   apart, not a screen apart.
 * - `hold="none"`: no hold at the run's end (the frame lets go as the column reaches its end); the trailing items share
 *   that stop and the last is current there.
 * - `variant`: `column` (default; the column moves one pixel per tape pixel), `cards` (one item at a time, swapped at
 *   the midpoints), `scenes` (a column, and the aside's visual follows `data-rc-current` on the stack).
 * - Pinned only for a fine pointer on a screen at least 820px wide and 31.25em tall, once the tape is live.
 *   Otherwise (touch, phones, short screens, before hydration, print) the stack is one screen wide and scrolls down
 *   natively, every item visible. CSS decides (styles/stack.css); useTape reads the frame's position.
 * - useTape writes `--rc-run` and `--rc-over` (px) and `--rc-sp` (0 to 1) on the stack, `data-rc-current` on the
 *   stack (an index) and on the current item, `aria-current="step"` on its index link, and `data-rc-seen` on items
 *   that have shown. In CSS the current item is in full ink and the others at 45% (`rc-stack-item--plain` opts an item
 *   out).
 */
import { Children, Fragment, isValidElement } from 'react';
import type { CSSProperties, ReactElement, ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import type { PanelTone } from './Panel';

export type StackVariant = 'column' | 'cards' | 'scenes';

export interface StackItemProps {
  /** The item's id: the index links to `#id`, and an address with it opens the stack at this item. */
  id: string;
  /** The item's name in the stack's index and on the rail while it is on the reading line. */
  tick: string;
  /** The axis value at this item; the readout interpolates between items' values through the run. */
  x?: number;
  /** The id of the item's heading. */
  labelledBy?: string;
  /** The item's name for a screen reader, for an item with no heading of its own. */
  ariaLabel?: string;
  as?: 'article' | 'section' | 'div';
  className?: string;
  children?: ReactNode;
}

export function StackItem({
  id,
  tick,
  x,
  labelledBy,
  ariaLabel,
  as: As = 'article',
  className = '',
  children,
}: StackItemProps) {
  return (
    <As
      id={id}
      className={`rc-stack-item ${className}`.trim()}
      data-rc-item=""
      data-tick={tick}
      data-x={x === undefined ? undefined : String(x)}
      aria-labelledby={labelledBy}
      aria-label={labelledBy ? undefined : ariaLabel}
    >
      {children}
    </As>
  );
}

export interface StackProps {
  id: string;
  /** The stack's tick on the axis and the rail's readout at its start. */
  tick: string;
  /** The axis value at the stack's start (items may carry their own). */
  x?: number;
  variant?: StackVariant;
  /** The id of the stack's heading (in the aside). */
  labelledBy: string;
  /** The pinned side: the heading, a lede, a figure or a scene. The index and the y-axis follow it. */
  aside: ReactNode;
  /** What y is while the stack is pinned, printed on the rail. Default: the tick. */
  axis?: string;
  /**
   * `rows`: a stage over a list of short rows. The last rows, which fit the window together, stop one row apart
   * instead of a screen apart, so the wheel passes every row at one pace. Default: a screen per trailing item.
   */
  pace?: 'rows';
  /**
   * `none`: the run is the column's travel and nothing more. The frame lets go the moment the column has scrolled to its
   * end: no half screen of hold, no screen per trailing item (those share the one stop at the run's end, where the last
   * of them is current). Default: the hold described above.
   */
  hold?: 'none';
  tone?: PanelTone;
  className?: string;
  children?: ReactNode;
}

/** The items passed to a stack, through fragments and arrays. */
export function stackItemsOf(children: ReactNode): StackItemProps[] {
  const out: StackItemProps[] = [];
  Children.forEach(children, (child) => {
    if (!isValidElement(child)) return;
    const el = child as ReactElement<StackItemProps & { children?: ReactNode }>;
    if (el.type === Fragment) out.push(...stackItemsOf(el.props.children));
    else if (el.type === StackItem) out.push(el.props);
  });
  return out;
}

export function Stack({
  id,
  tick,
  x,
  variant = 'column',
  labelledBy,
  aside,
  axis,
  pace,
  hold,
  tone = 'paper',
  className = '',
  children,
}: StackProps) {
  const { t } = useTranslation('c-rmh-capital');
  const items = stackItemsOf(children);
  const n = items.length;
  return (
    <section
      id={id}
      className={`rc-panel rc-stack rc-stack--${variant} rc-tone-${tone} ${className}`.trim()}
      data-rc-panel=""
      data-rc-stack={variant}
      data-stop="1"
      data-tick={tick}
      data-x={x === undefined ? undefined : String(x)}
      data-ylabel={axis ?? tick}
      data-rc-pace={pace}
      data-rc-hold={hold}
      aria-labelledby={labelledBy}
    >
      <div className="rc-stack-frame">
        <div className="rc-stack-aside">
          <div className="rc-stack-head">{aside}</div>
          {n > 1 ? (
            <nav
              className="rc-stack-index"
              aria-label={t('ax-chrome-stack-index', { defaultValue: 'Contents of {{name}}', name: tick })}
            >
              <ol>
                {items.map((it) => (
                  <li key={it.id}>
                    <a href={`#${it.id}`} className="rc-stack-link">
                      {it.tick}
                    </a>
                  </li>
                ))}
              </ol>
            </nav>
          ) : null}
        </div>
        <div className="rc-stack-y" aria-hidden="true">
          {items.map((it, i) => (
            <i key={it.id} style={{ '--f': n > 1 ? (i / (n - 1)).toFixed(4) : '0' } as CSSProperties} />
          ))}
        </div>
        <div className="rc-stack-window">
          <div className="rc-stack-col">{children}</div>
        </div>
        <span className="rc-tick rc-t-axis" aria-hidden="true">
          {tick}
        </span>
      </div>
    </section>
  );
}
