/**
 * One stretch of the tape: full height, its own inline size, content on the shared grid (`--rc-pad` in, the same
 * top offset everywhere), and a tick at its foot on the axis.
 *
 * - `tick`: the label printed at the foot, under the panel's content start. Also the rail's readout while this
 *   panel is under the marker, unless the page's axis has a `readout` and the panel has an `x`. It is a visual
 *   echo of the panel's heading or position, so it is hidden from assistive tech: never put anything in a tick
 *   that the panel does not also say.
 * - `x`: the axis value at the tick. The rail interpolates between consecutive panels' `x` and prints `readout(x)`.
 * - `stop`: Back/Forward, PageUp/PageDown and Space move between stops. Default: true with an `id` or a `tick`.
 * - `rest`: where the panel's stop puts it. Default: its tick at the rail's marker. `edge`: its start at the screen's
 *   edge, so its content sits the page's padding in (a run of list columns that divide the screen).
 * - `tone`: `paper` (default), `tint` or `deep`. Deep re-maps the ink tokens, so everything inside follows.
 * - `size`: `lead` (at least 72vw, the opening), `read` (a reading column), `col` (a list column), `screen`
 *   (100vw), `auto` (default: as wide as its content; give text inside an explicit inline size).
 *
 * The panel runs the full height of the screen, under the top bar and the rail, so its ground (tone, a drawing, a
 * scene) shows through the glass bars; its block padding adds the bars' heights (`--rc-bt`, `--rc-bb`), so its
 * content box is the one between the bars, as before. Position anything absolute against those two properties.
 */
import type { AriaRole, CSSProperties, ReactNode } from 'react';

export type PanelTone = 'paper' | 'tint' | 'deep';
export type PanelSize = 'lead' | 'read' | 'col' | 'screen' | 'auto';

export interface PanelProps {
  id?: string;
  tick?: string;
  x?: number;
  stop?: boolean;
  rest?: 'edge';
  tone?: PanelTone;
  size?: PanelSize;
  className?: string;
  as?: 'section' | 'div' | 'article' | 'aside' | 'nav' | 'header' | 'footer';
  /** The tape's end panel (chrome/EndPanel): useTape keys `data-rc-end` and the hard end to it. One per tape. */
  end?: boolean;
  /** A landmark role the element does not carry on its own (a `<footer>` inside `<main>` is no landmark). */
  role?: AriaRole;
  /** The id of the panel's heading, for `aria-labelledby`. */
  labelledBy?: string;
  /** An accessible name when the panel has no heading of its own. */
  label?: string;
  style?: CSSProperties;
  children?: ReactNode;
}

export function Panel({
  id,
  tick,
  x,
  stop,
  rest,
  tone = 'paper',
  size = 'auto',
  className = '',
  as: As = 'section',
  labelledBy,
  label,
  role,
  end,
  style,
  children,
}: PanelProps) {
  const isStop = stop ?? Boolean(id || tick);
  return (
    <As
      id={id}
      className={`rc-panel rc-panel--${size} rc-tone-${tone} ${className}`.trim()}
      data-rc-panel=""
      data-tick={tick}
      data-x={x === undefined ? undefined : String(x)}
      data-stop={isStop ? '1' : undefined}
      data-rc-rest={rest}
      data-rc-end-panel={end ? '' : undefined}
      aria-labelledby={labelledBy}
      aria-label={labelledBy ? undefined : label}
      role={role}
      style={style}
    >
      {children}
      {tick ? (
        <span className="rc-tick rc-t-axis" aria-hidden="true">
          {tick}
        </span>
      ) : null}
    </As>
  );
}
