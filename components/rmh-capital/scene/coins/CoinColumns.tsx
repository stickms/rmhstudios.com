/**
 * The Deals axis in depth, ready to place: each transaction as a column of coins standing at its amount, one coin per
 * power of ten, and the combined total as a glass column. Three-free (the scene loads lazily through `<Scene>`).
 *
 * The strip is as wide as the axis it sits under: the page places it (absolutely, inside the first decade stretch)
 * and says where each column stands as a fraction of the strip's width, with its OWN mapping from dollars to x, so
 * the columns stand under the tickets whatever the axis does (breaks included). Inside it a screen-wide window
 * sticks to the viewport and holds the canvas; the camera follows the window, at one pixel per unit along the floor.
 *
 * ```tsx
 * <CoinColumns
 *   className="rc-deals-coins"
 *   columns={[
 *     ...bySize.map((d) => ({ id: d.id, amount: DEAL_AMOUNT_USD[d.id], at: Math.log10(DEAL_AMOUNT_USD[d.id]) / DECADES })),
 *     { id: 'combined', amount: 6.4e12, at: Math.log10(6.4e12) / DECADES, ghost: true },
 *   ]}
 *   active={hovered}
 *   compared={pair}
 * />
 * ```
 */
import { useCallback, useMemo, useRef } from 'react';
import type { CSSProperties } from 'react';
import { Scene } from '../Scene';
import { CoinStill } from './CoinStill';
import type { CoinColumnSpec } from './coin-math';
import type { CoinView } from './CoinScene';

export type { CoinColumnSpec } from './coin-math';

const loadCoins = () => import('./CoinScene');

export interface CoinColumnsProps {
  /** The columns, any order: each deal at its amount, plus the total as `ghost`. `at` is 0 to 1 along the strip. */
  columns: readonly CoinColumnSpec[];
  /** The id of the deal under the reader's pointer or focus: its column rises a little and takes the mint ink. */
  active?: string | null;
  /** Two deal ids being compared: both columns pulse once when the pair changes. */
  compared?: readonly [string, string] | null;
  /** Places and sizes the strip (the page's own class). */
  className?: string;
  style?: CSSProperties;
}

export function CoinColumns({ columns, active = null, compared = null, className = '', style }: CoinColumnsProps) {
  const strip = useRef<HTMLDivElement>(null);
  const view = useCallback((): CoinView | null => {
    const el = strip.current;
    const win = el?.querySelector<HTMLElement>('.rc-coins-window');
    if (!el || !win) return null;
    const s = el.getBoundingClientRect();
    const w = win.getBoundingClientRect();
    return {
      left: w.left - s.left,
      width: w.width,
      height: w.height,
      strip: s.width,
      seenLeft: -s.left,
      seenWidth: document.documentElement.clientWidth,
      rtl: getComputedStyle(el).direction === 'rtl',
    };
  }, []);
  // Stable unless the columns change, so the scene re-renders only for what it shows.
  const key = JSON.stringify(columns.map(({ id, amount, at, ghost }) => ({ id, amount, at, ghost: !!ghost })));
  const cols = useMemo(() => JSON.parse(key) as CoinColumnSpec[], [key]);

  return (
    <div ref={strip} className={`rc-coins ${className}`.trim()} style={style} aria-hidden="true">
      <CoinStill columns={cols} active={active} />
      <div className="rc-coins-window">
        <Scene
          name="coins"
          className="rc-scene--fill"
          still={null}
          load={loadCoins}
          sceneProps={{ columns: cols, active, compared, view }}
        />
      </div>
    </div>
  );
}
