import { chartVar } from './chartColors';

/** One destination of a school's flow: members who interviewed here also interviewed there. */
export interface FlowSankeyEdge {
  slug: string;
  name: string;
  people: number;
  pct: number;
}

export interface FlowBand {
  /** Height of the band at both ends; proportional to the edge's people. */
  h: number;
  /** Top of the band on the school (left) node, stacked from the top of the drawing. */
  leftY: number;
  /** Top of the band on its destination (right) node, spaced so nodes never touch. */
  rightY: number;
}

/** Drawn at about the size it is shown (a 600px viewport leaves ~540), so its text stays at 12px or more. */
const WIDTH = 540;
const LEFT_X = 0;
const NODE_W = 10;
const RIGHT_X = 190;
const LABEL_MAX = 36;
const GAP = 8;
const PAD = 4;

/**
 * Pure layout: bands stack on the left in the edges' order; on the right the same bands sit with a gap between them.
 * Total band height is the drawing's height less the gaps and padding, so nothing leaves the viewBox.
 */
export function flowLayout(edges: readonly FlowSankeyEdge[], height: number): FlowBand[] {
  const total = edges.reduce((a, e) => a + e.people, 0);
  if (edges.length === 0 || total === 0) return [];
  const avail = height - PAD * 2 - GAP * (edges.length - 1);
  let used = 0;
  return edges.map((e, i) => {
    const h = (e.people / total) * avail;
    const band = { h, leftY: PAD + used, rightY: PAD + used + i * GAP };
    used += h;
    return band;
  });
}

const bandPath = (b: FlowBand): string => {
  const x0 = LEFT_X + NODE_W;
  const x1 = RIGHT_X;
  const mid = (x0 + x1) / 2;
  return [
    `M${x0},${b.leftY}`,
    `C${mid},${b.leftY} ${mid},${b.rightY} ${x1},${b.rightY}`,
    `L${x1},${b.rightY + b.h}`,
    `C${mid},${b.rightY + b.h} ${mid},${b.leftY + b.h} ${x0},${b.leftY + b.h}`,
    'Z',
  ].join(' ');
};

/**
 * A school's interview flow as a Sankey: one node for the school on the left, one band per destination school
 * (width = how many reporting members), labelled with the destination and its share. Drawing only: the numbers are
 * also in the table beside it (`DataTable`), which is the text alternative.
 */
export function FlowSankey(p: { edges: readonly FlowSankeyEdge[]; label: string; pctText: (pct: number) => string }) {
  if (p.edges.length === 0) return null;
  const height = Math.max(120, p.edges.length * 36);
  const bands = flowLayout(p.edges, height);
  return (
    <svg
      className="medapp-flow"
      viewBox={`0 0 ${WIDTH} ${height}`}
      role="img"
      aria-label={p.label}
      preserveAspectRatio="xMinYMid meet"
    >
      <rect
        x={LEFT_X}
        y={PAD}
        width={NODE_W}
        height={Math.max(...bands.map((b) => b.leftY + b.h)) - PAD}
        fill="var(--app-text-muted)"
      />
      {p.edges.map((e, i) => {
        const b = bands[i]!;
        const color = chartVar(((i % 5) + 1) as 1 | 2 | 3 | 4 | 5);
        return (
          <g key={e.slug}>
            <path d={bandPath(b)} fill={color} fillOpacity={0.35} stroke={color} strokeWidth={1} />
            <rect x={RIGHT_X} y={b.rightY} width={NODE_W} height={b.h} fill={color} />
            <text x={RIGHT_X + NODE_W + 8} y={b.rightY + b.h / 2} dy="0.32em" fontSize={13} fill="var(--app-text)">
              {`${e.name.length > LABEL_MAX ? `${e.name.slice(0, LABEL_MAX - 1)}…` : e.name} · ${p.pctText(e.pct)}`}
            </text>
          </g>
        );
      })}
    </svg>
  );
}
