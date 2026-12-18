/**
 * The library map: the member's papers and the works the connection lists name most, as an arc diagram drawn down the
 * sheet. Each paper is a row (a link, which is also the accessible form and the touch form), the rows are grouped by
 * OpenAlex subfield, and the links between them are arcs in a gutter at the rows' start edge: short inside a group,
 * long between groups. Lines are ink and differ by drawing, never by colour: solid with a head for a citation, long
 * dashes for shared references, dots for a related list; a kept paper has a filled mark, one not kept an open ring.
 * Under every row, in words, what links it, so the map has its list twin in the same page.
 *
 * References (docs/design-sources.md SR1): the arc diagram from From Data to Viz (order the nodes by group, so the
 * arcs show where the groups meet); "Never Just a Building" (trace each thing back to what supplies it, so each row
 * says what links it); "Shelter Dog Wait Times" (say what was counted before showing it, so the legend leads).
 *
 * Cost: the arcs are one SVG of at most 400 paths, laid out from the rows' measured positions once per resize.
 * Nothing paints every frame; a focused or pointed row only changes an attribute.
 */
import { useLayoutEffect, useMemo, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import type { LibraryMap as Map_, MapEdge } from '@/lib/rmh-research/cosci.contract';
import { useFig } from './fig';
import { PaperName } from './LibraryNotices';

const NS = 'c-rmh-research';

/** What each row says about its links on the map, counted from the edges. */
function useLinkWords(map: Map_) {
  const { t } = useTranslation(NS);
  const fig = useFig();
  return useMemo(() => {
    const counts = map.nodes.map(() => ({ cites: 0, cited: 0, shares: 0, related: 0 }));
    for (const e of map.edges) {
      if (e.kind === 'cites') {
        counts[e.a]!.cites++;
        counts[e.b]!.cited++;
      } else if (e.kind === 'shared-refs') {
        counts[e.a]!.shares++;
        counts[e.b]!.shares++;
      } else {
        counts[e.a]!.related++;
        counts[e.b]!.related++;
      }
    }
    return counts.map((c) => {
      const parts = [
        c.cites ? t('rr-map-w-cites', { defaultValue: 'cites {{n}}', n: fig(c.cites) }) : null,
        c.cited ? t('rr-map-w-cited', { defaultValue: 'cited by {{n}}', n: fig(c.cited) }) : null,
        c.shares ? t('rr-map-w-shares', { defaultValue: 'shares references with {{n}}', n: fig(c.shares) }) : null,
        c.related ? t('rr-map-w-related', { defaultValue: 'related to {{n}}', n: fig(c.related) }) : null,
      ].filter(Boolean);
      return parts.length ? parts.join(' · ') : t('rr-map-w-none', { defaultValue: 'No links on this map' });
    });
  }, [map, t, fig]);
}

/** One arc between two rows' anchors, bowing into the gutter by its span. */
function arcPath(x: number, y1: number, y2: number, gutter: number): string {
  const top = Math.min(y1, y2);
  const bottom = Math.max(y1, y2);
  const bow = Math.min(gutter - 6, 8 + (bottom - top) * 0.32);
  const c = x - bow * 1.33;
  return `M${x} ${top}C${c} ${top} ${c} ${bottom} ${x} ${bottom}`;
}

function Arcs({ edges, ys, width, height, active }: { edges: MapEdge[]; ys: number[]; width: number; height: number; active: number | null }) {
  const x = width - 2;
  return (
    <svg className="pp-map-arcs" width={width} height={height} viewBox={`0 0 ${width} ${height}`} aria-hidden="true" focusable="false">
      <defs>
        <marker id="pp-map-head" viewBox="0 0 6 6" refX="9" refY="3" markerWidth="4" markerHeight="4" orient="auto-start-reverse">
          <path d="M0 0L6 3L0 6" className="pp-map-head" />
        </marker>
      </defs>
      {edges.map((e, i) => {
        const y1 = ys[e.a];
        const y2 = ys[e.b];
        if (y1 == null || y2 == null) return null;
        const on = active == null ? undefined : e.a === active || e.b === active ? 'on' : 'off';
        return (
          <path
            key={i}
            d={arcPath(x, y1, y2, width)}
            className={`pp-map-arc pp-map-arc--${e.kind}`}
            data-state={on}
            style={e.kind === 'shared-refs' ? { strokeWidth: Math.min(2.5, 0.75 + Math.log2(e.n) / 3) } : undefined}
            markerEnd={e.kind === 'cites' && y2 > y1 ? 'url(#pp-map-head)' : undefined}
            markerStart={e.kind === 'cites' && y2 < y1 ? 'url(#pp-map-head)' : undefined}
          />
        );
      })}
    </svg>
  );
}

function Legend() {
  const { t } = useTranslation(NS);
  const sample = (kind: MapEdge['kind']) => (
    <svg className="pp-map-key" width="28" height="10" viewBox="0 0 28 10" aria-hidden="true" focusable="false">
      <path d="M2 5H26" className={`pp-map-arc pp-map-arc--${kind}`} />
    </svg>
  );
  return (
    <ul className="pp-map-legend" aria-label={t('rr-map-legend', { defaultValue: 'What the lines mean' })}>
      <li>
        {sample('cites')} {t('rr-map-key-cites', { defaultValue: 'A solid line points at the paper cited' })}
      </li>
      <li>
        {sample('shared-refs')} {t('rr-map-key-shared', { defaultValue: 'Long dashes join two that share three or more references, thicker for more' })}
      </li>
      <li>
        {sample('related')} {t('rr-map-key-related', { defaultValue: 'A dotted line joins a work OpenAlex lists as related to one of yours' })}
      </li>
      <li>
        <span className="pp-map-dot" data-mine="true" aria-hidden="true" /> {t('rr-map-key-yours', { defaultValue: 'A filled mark is yours' })}
      </li>
      <li>
        <span className="pp-map-dot" aria-hidden="true" /> {t('rr-map-key-not', { defaultValue: 'An open mark is not saved' })}
      </li>
    </ul>
  );
}

export function LibraryMapView({ map }: { map: Map_ }) {
  const { t } = useTranslation(NS);
  const fig = useFig();
  const words = useLinkWords(map);
  const body = useRef<HTMLDivElement>(null);
  const [frame, setFrame] = useState<{ ys: number[]; width: number; height: number } | null>(null);
  const [active, setActive] = useState<number | null>(null);

  // Measure each row's mark against the body, once on arrival and again whenever the body changes size.
  useLayoutEffect(() => {
    const el = body.current;
    if (!el) return;
    const measure = () => {
      const box = el.getBoundingClientRect();
      const gutter = el.querySelector<HTMLElement>('.pp-map-gutter');
      const width = gutter ? gutter.getBoundingClientRect().width : 64;
      const ys: number[] = [];
      for (const row of el.querySelectorAll<HTMLElement>('[data-map-i]')) {
        const r = row.querySelector('.pp-map-dot')?.getBoundingClientRect();
        if (r) ys[Number(row.dataset.mapI)] = r.top + r.height / 2 - box.top;
      }
      setFrame({ ys, width, height: box.height });
    };
    measure();
    const ro = new ResizeObserver(measure);
    ro.observe(el);
    return () => ro.disconnect();
  }, [map]);

  const byGroup = map.groups.map((g, gi) => ({ g, rows: map.nodes.map((n, i) => ({ n, i })).filter((x) => x.n.group === gi) }));
  return (
    <div className="pp-map">
      <p className="pp-lib-note" dir="auto">
        {t('rr-map-count', {
          defaultValue: '{{mine}} of your papers and {{others}} works the lists name most, in {{groups}} subfields, joined by {{links}} lines.',
          mine: fig(map.nodes.filter((n) => n.mine).length),
          others: fig(map.nodes.filter((n) => !n.mine).length),
          groups: fig(map.groups.length),
          links: fig(map.edges.length),
        })}
        {map.edgesCapped ? ` ${t('rr-map-capped', { defaultValue: 'The 400 strongest are drawn.' })}` : null}
        {map.citationShare < 0.2
          ? ` ${t('rr-map-thin', { defaultValue: "Few citation links are indexed for these papers. The map leans on OpenAlex's related lists." })}`
          : null}
      </p>
      <Legend />
      <div className="pp-map-body" ref={body} onPointerLeave={() => setActive(null)}>
        <div className="pp-map-gutter" aria-hidden="true">
          {frame ? <Arcs edges={map.edges} ys={frame.ys} width={frame.width} height={frame.height} active={active} /> : null}
        </div>
        <ol className="pp-map-groups">
          {byGroup.map(({ g, rows }, gi) => (
            <li key={g.name ?? `none-${gi}`} className="pp-map-group">
              <h3 className="pp-map-group-h">
                {g.name ? <bdi>{g.name}</bdi> : t('rr-map-no-topic', { defaultValue: 'No topic in OpenAlex' })}{' '}
                <span className="pp-map-group-n">{fig(g.size)}</span>
              </h3>
              <ol className="pp-map-rows">
                {rows.map(({ n, i }) => (
                  <li
                    key={n.id}
                    className="pp-map-row"
                    data-map-i={i}
                    data-mine={n.mine ? 'true' : undefined}
                    data-state={active === i ? 'on' : undefined}
                    onPointerEnter={() => setActive(i)}
                    onFocus={() => setActive(i)}
                    onBlur={() => setActive(null)}
                  >
                    <span className="pp-map-dot" data-mine={n.mine ? 'true' : undefined} aria-hidden="true" />
                    <span className="pp-map-row-main">
                      <PaperName id={n.id} className="pp-map-title">
                        <bdi>{n.title || n.label}</bdi>
                      </PaperName>
                      <span className="pp-map-meta">
                        {n.label}
                        {' · '}
                        {n.mine ? t('rr-map-yours', { defaultValue: 'Yours' }) : t('rr-map-not-saved', { defaultValue: 'Not saved' })}
                        {' · '}
                        {words[i]}
                      </span>
                    </span>
                  </li>
                ))}
              </ol>
            </li>
          ))}
        </ol>
      </div>
    </div>
  );
}
