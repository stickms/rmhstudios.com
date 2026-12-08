/**
 * The route line: a climbing-guidebook topo drawn over the duotoned strata. One rope zig-zags up through seven
 * numbered stations; a diamond marker rides it to the station of the pitch note being read. Every station is real
 * text (the stage and the tool you carry there); the photograph is decoration. The marker eases between stations over
 * 600 ms and nothing loops; with reduced motion it jumps.
 *
 * Geometry is fixed (viewBox 1000 x 1300) and printed by the server, marker included, so the drawing is complete
 * before any script runs.
 */
import { useEffect, useRef } from 'react';
import { useTranslation } from 'react-i18next';
import { calm } from './calm';

export const STATIONS = [
  { x: 380, y: 1170, side: -1 },
  { x: 640, y: 1010, side: 1 },
  { x: 380, y: 850, side: -1 },
  { x: 640, y: 690, side: 1 },
  { x: 380, y: 530, side: -1 },
  { x: 640, y: 370, side: 1 },
  { x: 500, y: 190, side: 1 },
] as const;

/** A switchback: leave each station straight up, arrive at the next straight up. */
function segment(i: number): string {
  const a = STATIONS[i]!;
  const b = STATIONS[i + 1]!;
  const dy = b.y - a.y;
  return `M${a.x} ${a.y}C${a.x} ${a.y + dy * 0.5} ${b.x} ${b.y - dy * 0.5} ${b.x} ${b.y}`;
}
const SEGMENTS = STATIONS.slice(0, -1).map((_, i) => segment(i));

export function RouteDrawing({
  active,
  names,
  tools,
}: {
  active: number;
  names: string[];
  tools: string[];
}) {
  const { t } = useTranslation('c-rmhladder');
  const segs = useRef<(SVGPathElement | null)[]>([]);
  const marker = useRef<SVGGElement>(null);
  const at = useRef(0);

  const place = (p: number) => {
    const i = Math.min(SEGMENTS.length - 1, Math.max(0, Math.floor(p)));
    const el = segs.current[i];
    const g = marker.current;
    if (!el || !g) return;
    const local = Math.min(1, Math.max(0, p - i));
    const pt = el.getPointAtLength(el.getTotalLength() * local);
    g.setAttribute('transform', `translate(${pt.x.toFixed(1)} ${pt.y.toFixed(1)})`);
  };

  useEffect(() => {
    const target = active;
    if (calm()) {
      at.current = target;
      place(target);
      return;
    }
    const from = at.current;
    const t0 = performance.now();
    let raf = 0;
    const frame = (now: number) => {
      const k = Math.min(1, (now - t0) / 600);
      // cubic-bezier(0.2, 0.7, 0.2, 1) approximated by an ease-out quint
      const e = 1 - Math.pow(1 - k, 4);
      const p = from + (target - from) * e;
      at.current = p;
      place(p);
      if (k < 1 && !document.hidden) raf = requestAnimationFrame(frame);
      else {
        at.current = target;
        place(target);
      }
    };
    raf = requestAnimationFrame(frame);
    return () => cancelAnimationFrame(raf);
  }, [active]);

  const start = STATIONS[0]!;
  return (
    <svg
      className="lxr-drawing"
      viewBox="0 0 1000 1300"
      preserveAspectRatio="xMidYMid meet"
      role="img"
      aria-label={t('rungs.drawingLabel', {
        defaultValue: 'A topo of the seven rungs: one rope climbing through seven numbered stations',
      })}
    >
      {/* the foot of the climb */}
      <path className="lxr-ground" d={`M${start.x - 190} 1262H${start.x + 190}`} />
      <path className="lxr-ground-tick" d={`M${start.x} 1262V${start.y + 30}`} />

      {/* the rope: dark casing, then the line; ahead of the marker it is dashed */}
      {SEGMENTS.map((d, i) => (
        <g key={d} data-done={i < active ? '' : undefined}>
          <path className="lxr-rope-case" d={d} />
          <path
            className="lxr-rope"
            d={d}
            ref={(el) => {
              segs.current[i] = el;
            }}
          />
        </g>
      ))}

      {/* the descent: off the ladder, drawn dashed with its two ends in words */}
      <path className="lxr-descent" d="M350 900C290 925 200 930 150 940" />
      <path className="lxr-descent-end" d="M150 926V954" />
      <rect className="lxr-plate" x="20" y="962" width="244" height="150" />
      <text className="lxr-off-head" x="34" y="1000">
        {t('rungs.off.title', { defaultValue: 'Off the ladder' })}
      </text>
      <text className="lxr-offtxt" x="34" y="1052">
        {t('rungs.off.rejected', { defaultValue: 'Rejected' })}
      </text>
      <text className="lxr-offtxt" x="34" y="1092">
        {t('rungs.off.withdrawn', { defaultValue: 'Withdrawn' })}
      </text>

      {STATIONS.map((s, i) => {
        const left = s.side < 0;
        const w = 290;
        const x = left ? s.x - 52 - w : s.x + 52;
        return (
          <g key={i} className="lxr-station" data-state={i < active ? 'done' : i === active ? 'here' : 'ahead'}>
            <circle className="lxr-st-ring" cx={s.x} cy={s.y} r={44} />
            <circle className="lxr-st-disc" cx={s.x} cy={s.y} r={34} />
            <text className="lxr-st-n" x={s.x} y={s.y + 15} textAnchor="middle">
              {i + 1}
            </text>
            <rect className="lxr-tag" x={x} y={s.y - 34} width={w} height={68} />
            <text className="lxr-tag-name" x={x + 16} y={s.y - 6}>
              {names[i]}
            </text>
            <text className="lxr-tag-tool" x={x + 16} y={s.y + 24}>
              {tools[i]}
            </text>
          </g>
        );
      })}

      {/* you are here */}
      <g ref={marker} transform={`translate(${start.x} ${start.y})`} className="lxr-marker">
        <path className="lxr-diamond" d="M0 -24L24 0L0 24L-24 0Z" />
        <rect className="lxr-here-bg" x="-62" y="-80" width="124" height="38" />
        <text className="lxr-here" x="0" y="-54" textAnchor="middle">
          {t('rungs.here', { defaultValue: 'You are here' })}
        </text>
      </g>

      {/* the key */}
      <g className="lxr-key" transform="translate(640 1062)">
        <rect className="lxr-key-box" width="340" height="190" />
        <text className="lxr-key-head" x="18" y="34">
          {t('rungs.key.title', { defaultValue: 'Key' })}
        </text>
        <path className="lxr-key-case" d="M18 62H78" />
        <path className="lxr-key-ahead" d="M18 62H78" />
        <text className="lxr-key-t" x="96" y="68">
          {t('rungs.key.ahead', { defaultValue: 'Still to climb' })}
        </text>
        <path className="lxr-key-case" d="M18 96H78" />
        <path className="lxr-key-done" d="M18 96H78" />
        <text className="lxr-key-t" x="96" y="102">
          {t('rungs.key.done', { defaultValue: 'Climbed' })}
        </text>
        <path className="lxr-key-dash" d="M18 130H78" />
        <text className="lxr-key-t" x="96" y="136">
          {t('rungs.key.off', { defaultValue: 'Off the ladder' })}
        </text>
        <path className="lxr-key-diamond" d="M48 148L60 160L48 172L36 160Z" />
        <text className="lxr-key-t" x="96" y="168">
          {t('rungs.key.here', { defaultValue: 'You are here' })}
        </text>
      </g>
    </svg>
  );
}

/** The phone's strip: the current station, large, and seven dots on a line. */
export function RouteStrip({ active, names }: { active: number; names: string[] }) {
  return (
    <div className="lxr-strip" aria-hidden>
      <p className="lxr-strip__n">{active + 1}</p>
      <div className="lxr-strip__body">
        <p className="lxr-strip__name">{names[active]}</p>
        <ol className="lxr-strip__dots">
          {names.map((n, i) => (
            <li key={n} data-state={i < active ? 'done' : i === active ? 'here' : 'ahead'} />
          ))}
        </ol>
      </div>
    </div>
  );
}
