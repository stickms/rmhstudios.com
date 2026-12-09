/**
 * PointsTable: "Show points", the model's points as a table (spec docs/superpowers/specs/2026-12-09-rmhcalculator-
 * redesign.md section 5.4).
 *
 * The equivalent of the reticle for anyone who cannot point or step through the plot, and for anyone who wants the
 * numbers. One row per x the model returned, a column per series (y1 to y4, headed by the series' pen), in the mono
 * face so the columns align. A lifted pen (a `null` y, an asymptote or a gap) is an empty cell. Closed by default; the
 * table is built only while it is open. It scrolls inside a box of at most 20rem, which takes focus so the keyboard can
 * scroll it.
 */
import { useId, useMemo, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { ChevronDown } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { formatValue } from '@/lib/rmhcalculator/plot-geometry';
import type { GraphResult } from '@/lib/rmhcalculator/types';
import { PenSample } from '@/components/rmhcalculator/GraphPlot';
import { Caps } from '@/components/rmhcalculator/Caps';

/** One row per x the model returned, in x order; each holds every series' y at that x (undefined where it has none). */
function toRows(graph: GraphResult): Array<{ x: number; ys: Array<number | null | undefined> }> {
  const byX = new Map<number, Array<number | null | undefined>>();
  const order: number[] = [];
  graph.series.forEach((s, si) => {
    for (const [x, y] of s.points) {
      let ys = byX.get(x);
      if (!ys) {
        ys = new Array(graph.series.length).fill(undefined);
        byX.set(x, ys);
        order.push(x);
      }
      ys[si] = y;
    }
  });
  return order.sort((a, b) => a - b).map((x) => ({ x, ys: byX.get(x) ?? [] }));
}

function Table({ graph, captionId }: { graph: GraphResult; captionId: string }) {
  const { t } = useTranslation('calc-graphs');
  const rows = useMemo(() => toRows(graph), [graph]);
  return (
    // A scroll box with its own name, focusable so the keyboard can scroll it (it holds no control of its own).
    <div className="rmhcalc-points__scroll" role="region" aria-labelledby={captionId} tabIndex={0}>
      <table className="rmhcalc-points__table" dir="ltr">
        <caption id={captionId} className="rmhcalc-points__caption rmhcalc-t-label">
          <Caps>{t('points', { defaultValue: 'Points' })}</Caps>
        </caption>
        <thead>
          <tr>
            <th scope="col">x</th>
            {graph.series.map((_, si) => (
              <th key={si} scope="col">
                <span className="rmhcalc-points__head">
                  <PenSample index={si} />
                  <span>{`y${si + 1}`}</span>
                </span>
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {rows.map((row) => (
            <tr key={row.x}>
              <th scope="row">{formatValue(row.x)}</th>
              {row.ys.map((y, si) => (
                <td key={si}>{y === null || y === undefined || !Number.isFinite(y) ? '' : formatValue(y)}</td>
              ))}
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

export function PointsTable({ graph }: { graph: GraphResult }) {
  const { t } = useTranslation('calc-graphs');
  const [open, setOpen] = useState(false);
  const bodyId = useId();
  const captionId = useId();
  return (
    <div className="rmhcalc-points" data-open={open ? '' : undefined}>
      <Button
        variant="ghost"
        className="rmhcalc-points__toggle"
        aria-expanded={open}
        aria-controls={bodyId}
        onClick={() => setOpen((o) => !o)}
      >
        <ChevronDown aria-hidden="true" />
        {open ? t('points-hide', { defaultValue: 'Hide points' }) : t('points-show', { defaultValue: 'Show points' })}
      </Button>
      <div id={bodyId} className="rmhcalc-points__body" hidden={!open}>
        {open ? <Table graph={graph} captionId={captionId} /> : null}
      </div>
    </div>
  );
}
