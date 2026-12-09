/**
 * GraphPlot: a graph the model computed, drawn on the plot sheet by a pen (spec docs/superpowers/specs/2026-12-09-
 * rmhcalculator-redesign.md sections 5.4 and 6.6).
 *
 * IMPORTANT: this component does no mathematics. It maps the model's coordinates to pixels (a linear transform in
 * `lib/rmhcalculator/plot-geometry.ts`) and draws the points, ticks and window DeepSeek returned. A series breaks
 * wherever the model marked a y as null (an asymptote, a gap), and the pen lifts there: every run of finite points is
 * its own path, and no path ever crosses a null.
 *
 *  - Paper. The `viewBox` is the plot's real pixel size (a `ResizeObserver`), so tick labels are a true 13px at every
 *    width. Minor rules at five parts between the model's ticks, then the major rules at the ticks, both opaque tones
 *    of the sheet (a crossing is one tone). Axes only where 0 is in view, with the mathematical italic x and y at their
 *    positive ends.
 *  - Pens. Series 1 to 4 in pens 1 to 4, solid, `8 5`, `2 4`, `10 4 2 4`, with an index tag at each series' last point
 *    in view, nudged at least 14px apart. Clipped to the plot rectangle.
 *  - The draw. When a graph lands, the grid fades in, the axes draw, and each series is drawn 200ms after the last
 *    through a mask: only the mask's copy of a run has `pathLength="1"` and the dash offset that draws it, so the
 *    visible path keeps its dash pattern in pixels. A single-run series draws over 2400ms on the expo-out curve; a
 *    series with breaks draws its runs across x on a linear clock over 1600ms. A pen head rides each run (SMIL
 *    `<animateMotion>`, started by `beginElementAt()` once the ink's CSS animation has started, on that animation's
 *    clock, because a declared SMIL `begin` counts from the document's start and the CSS draw starts a frame after the
 *    commit); a head is transparent until its run starts. The draw waits for the panel to be shown. Under Still (or reduce-motion) the curves are
 *    simply there, and SMIL never starts.
 *  - While a graph is computed over this one, pulses travel along the curves (`pulsing`), which stay at full ink.
 *  - Reading it. A pointer, a finger or the arrow keys move the reticle (`PlotReticle`) between the returned points. The
 *    plot is `role="application"` so a screen reader in browse mode passes the arrow keys through, and a polite status
 *    reads the focused point, 150ms after the last key.
 *
 * Cost: the draw repaints the plot's mask layer for at most about 3s once per answer, and the pen heads are four small
 * circles moved by SMIL; the pulses repaint their dashes along the curves only while a graph is being computed, and
 * pause off screen. The reticle writes three transforms per pointer event and never re-renders this component.
 */
import {
  useEffect,
  useEffectEvent,
  useId,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  type CSSProperties,
  type KeyboardEvent,
  type PointerEvent,
} from 'react';
import { useTranslation } from 'react-i18next';
import { GRAPH_SERIES_COLORS, GRAPH_SERIES_DASH, type GraphResult } from '@/lib/rmhcalculator/types';
import {
  fittingLabels,
  formatTick,
  formatValue,
  lastPointInView,
  minorTicks,
  nearestPoint,
  nudgeApart,
  placedPoints,
  plotScale,
  runPath,
  runTimings,
  seriesRuns,
  stepPoint,
  ticksInView,
  type PlacedPoint,
} from '@/lib/rmhcalculator/plot-geometry';
import { MathEcho } from '@/components/rmhcalculator/MathEcho';
import { PlotReticle, type ReticleHandle } from '@/components/rmhcalculator/PlotReticle';
import { useOnScreen } from '@/components/rmhcalculator/useOnScreen';
import {
  DRAW_MS,
  DRAW_RUNS_MS,
  KEY_SPLINES,
  PEN_STAGGER_MS,
  T_EXIT,
  calcStill,
  useCalcStill,
} from '@/components/rmhcalculator/motion';

/** Geist Mono's advance (600 of 1000 units), in ems: the width of one character of a tick label. */
const LABEL_ADVANCE = 0.6;
/** A tick label's line, in ems, for the x labels' band and the y labels' spacing. */
const LABEL_LEADING = 1.45;
/** `--calc-type-data` at the browser's default size, until the plot has read the real one. */
const FALLBACK_LABEL_PX = 13;
/** The index tags: a square of this size, kept at least this far apart. */
const TAG = 14;
/** Before the first series' pen starts, so the axes are on their way. */
const FIRST_PEN_MS = 150;
/** Until the plot has measured itself (it renders only on the client, after a result, so this is never seen long). */
const FALLBACK_SIZE = { w: 660, h: 440 };
/** The live reading waits for the keys to rest, so holding an arrow key does not queue a sentence per point. */
const ANNOUNCE_MS = 150;

/** Mathematical italic small x and y (U+1D465, U+1D466): STIX Two Math's own italic glyphs, never a synthetic slant. */
const AXIS_X = String.fromCodePoint(0x1d465);
const AXIS_Y = String.fromCodePoint(0x1d466);

const pen = (i: number) => GRAPH_SERIES_COLORS[i % GRAPH_SERIES_COLORS.length];
const dash = (i: number) => GRAPH_SERIES_DASH[i % GRAPH_SERIES_DASH.length];

/** A series' sample: its pen, its dash and its index, for the function rows, the legend and the points table. */
export function PenSample({ index, className }: { index: number; className?: string }) {
  return (
    <span className={className ? `rmhcalc-pen ${className}` : 'rmhcalc-pen'} aria-hidden="true">
      <span className="rmhcalc-pen__n rmhcalc-t-label">{index + 1}</span>
      <svg className="rmhcalc-pen__line" width="24" height="12" viewBox="0 0 24 12" focusable="false">
        <line x1="0" y1="6" x2="24" y2="6" strokeDasharray={dash(index)} style={{ stroke: pen(index) }} />
      </svg>
    </span>
  );
}

/**
 * The paper before the first plot: a pen parked at the centre on two guides. While the first graph is computed,
 * pulses travel along the guides (never under Still, where the chip's word and seconds carry the state).
 */
export function ParkedPen({ pulsing }: { pulsing: boolean }) {
  const still = useCalcStill();
  const ref = useRef<SVGSVGElement>(null);
  const live = pulsing && !still;
  const onScreen = useOnScreen(ref, live);
  return (
    <svg
      ref={ref}
      className="rmhcalc-parked"
      aria-hidden="true"
      focusable="false"
      data-offscreen={live && !onScreen ? '' : undefined}
    >
      <line className="rmhcalc-parked__guide" x1="0" y1="50%" x2="100%" y2="50%" />
      <line className="rmhcalc-parked__guide" x1="50%" y1="0" x2="50%" y2="100%" />
      {live ? (
        <>
          <line className="rmhcalc-pulse" x1="0" y1="50%" x2="100%" y2="50%" />
          <line className="rmhcalc-pulse" data-phase="b" x1="50%" y1="0" x2="50%" y2="100%" />
        </>
      ) : null}
      <svg x="50%" y="50%" overflow="visible">
        <circle className="rmhcalc-parked__ring" r="6" />
        <path className="rmhcalc-parked__cross" d="M-14 0H-8M8 0H14M0 -14V-8M0 8V14" />
      </svg>
    </svg>
  );
}

type Phase = 'pending' | 'drawing' | 'done';

export function GraphPlot({
  graph,
  visible = true,
  pulsing = false,
}: {
  graph: GraphResult;
  /** False while the Graphing panel is hidden: a graph that lands then is drawn when the panel is next shown. */
  visible?: boolean;
  /** True while a new graph is being computed over this one: pulses travel along the curves. */
  pulsing?: boolean;
}) {
  const { t } = useTranslation(['c-rmhcalculator', 'calc-graphs']);
  const uid = useId();
  const keysId = `${uid}-keys`;
  const still = useCalcStill();
  const areaRef = useRef<HTMLDivElement>(null);
  const svgRef = useRef<SVGSVGElement>(null);
  const reticleRef = useRef<ReticleHandle>(null);
  const ticksRef = useRef<SVGGElement>(null);
  const [size, setSize] = useState(FALLBACK_SIZE);
  // The tick labels' size as the page sets it (`--calc-type-data`, which follows the reader's root size): the margins
  // are worked out from it, so larger text never runs past them.
  const [labelPx, setLabelPx] = useState(FALLBACK_LABEL_PX);

  // The viewBox is the plot's real size, so a 13px label is 13px on a phone and on a desktop alike. The area's size is
  // in rems, so a change of the root size resizes it and the label size is read again with it.
  useLayoutEffect(() => {
    const el = areaRef.current;
    if (!el) return;
    const read = (w: number, h: number) => {
      if (w > 0 && h > 0) setSize((s) => (Math.abs(s.w - w) < 0.5 && Math.abs(s.h - h) < 0.5 ? s : { w, h }));
      const ticks = ticksRef.current;
      const px = ticks ? parseFloat(getComputedStyle(ticks).fontSize) : NaN;
      if (Number.isFinite(px) && px > 0) setLabelPx((p) => (Math.abs(p - px) < 0.05 ? p : px));
    };
    read(el.clientWidth, el.clientHeight);
    if (typeof ResizeObserver === 'undefined') return;
    const ro = new ResizeObserver((entries) => {
      const box = entries[entries.length - 1]?.contentRect;
      if (box) read(box.width, box.height);
    });
    ro.observe(el);
    return () => ro.disconnect();
  }, []);

  // The draw: a new graph is drawn when its panel is shown; under Still it is simply there.
  const [draw, setDraw] = useState<{ graph: GraphResult; phase: Phase }>(() => ({
    graph,
    phase: visible ? 'drawing' : 'pending',
  }));
  let phase = draw.phase;
  if (draw.graph !== graph) {
    phase = still ? 'done' : visible ? 'drawing' : 'pending';
    setDraw({ graph, phase });
  } else if (phase === 'pending' && visible) {
    phase = still ? 'done' : 'drawing';
    setDraw({ graph, phase });
  } else if (phase !== 'done' && still) {
    phase = 'done';
    setDraw({ graph, phase });
  }
  const drawing = phase !== 'done';

  const { w, h } = size;
  const view = graph.view;
  const xTicks = useMemo(() => ticksInView(graph.xTicks, view.xMin, view.xMax), [graph.xTicks, view]);
  const yTicks = useMemo(() => ticksInView(graph.yTicks, view.yMin, view.yMax), [graph.yTicks, view]);
  // Memoised, because the frame, the scale and every path below hang off them: a re-render (the live reading) must not
  // redraw the curves or move the reticle's points.
  const xLabels = useMemo(() => xTicks.map(formatTick), [xTicks]);
  const yLabels = useMemo(() => yTicks.map(formatTick), [yTicks]);

  const labelChar = LABEL_ADVANCE * labelPx;
  const labelLine = LABEL_LEADING * labelPx;

  // The plot rectangle leaves room for the y labels at the start, the x labels below, and half the last x label.
  const frame = useMemo(() => {
    const yChars = Math.max(1, ...yLabels.map((l) => l.length));
    const lastX = xLabels.length ? xLabels[xLabels.length - 1].length : 1;
    return {
      width: w,
      height: h,
      left: Math.ceil(yChars * labelChar + 14),
      right: Math.max(TAG + 4, Math.ceil((lastX * labelChar) / 2 + 4)),
      top: 12,
      bottom: Math.ceil(labelLine + 12),
    };
  }, [w, h, xLabels, yLabels, labelChar, labelLine]);
  const scale = useMemo(() => plotScale(view, frame), [view, frame]);
  const { x0, y0, w: pw, h: ph, sx, sy } = scale;
  const crisp = (v: number) => Math.round(v) + 0.5;

  const grid = useMemo(() => {
    const vx = (xs: number[]) => xs.map((x) => `M${crisp(sx(x))} ${y0}V${y0 + ph}`).join('');
    const hy = (ys: number[]) => ys.map((y) => `M${x0} ${crisp(sy(y))}H${x0 + pw}`).join('');
    return {
      minor: vx(minorTicks(graph.xTicks, view.xMin, view.xMax)) + hy(minorTicks(graph.yTicks, view.yMin, view.yMax)),
      major: vx(xTicks) + hy(yTicks),
    };
  }, [graph.xTicks, graph.yTicks, view, xTicks, yTicks, sx, sy, x0, y0, pw, ph]);

  const xKept = fittingLabels(
    xTicks.map(sx),
    xLabels.map((l) => l.length * labelChar),
  );
  const yKept = fittingLabels(
    yTicks.map(sy),
    yLabels.map(() => labelLine),
    2,
  );
  const showYAxis = view.xMin <= 0 && view.xMax >= 0;
  const showXAxis = view.yMin <= 0 && view.yMax >= 0;

  // Each series: its runs as paths, the pen's timing, and where its index tag goes.
  const series = useMemo(
    () =>
      graph.series.map((s, si) => {
        const runs = seriesRuns(s.points);
        const timing = runTimings(runs, view, { draw: DRAW_MS, drawRuns: DRAW_RUNS_MS });
        const start = FIRST_PEN_MS + si * PEN_STAGGER_MS;
        const end = start + Math.max(0, ...timing.runs.map((r) => r.delay + r.dur));
        return {
          runs,
          paths: runs.map((r) => runPath(r, scale)),
          timing,
          start,
          end,
          last: lastPointInView(s.points, view),
        };
      }),
    [graph.series, view, scale],
  );
  const drawEnd = Math.max(0, ...series.map((s) => s.end)) + T_EXIT;

  const tags = useMemo(() => {
    const items = series
      .map((s, si) => (s.last ? { si, px: sx(s.last.x), py: sy(s.last.y), end: s.end } : null))
      .filter((v): v is { si: number; px: number; py: number; end: number } => v !== null);
    const ys = nudgeApart(
      items.map((it) => it.py),
      TAG,
      y0 + TAG / 2,
      y0 + ph - TAG / 2,
    );
    return items.map((it, k) => {
      // The tag sits after the point, or before it when the point is near the plot's end edge.
      const after = it.px + 6 + TAG <= x0 + pw;
      return { ...it, tx: after ? it.px + 6 : it.px - 6 - TAG, ty: ys[k] - TAG / 2 };
    });
  }, [series, sx, sy, x0, y0, pw, ph]);

  // Start the pen heads on the CSS draw's clock. The ink's animation starts on the frame after this commit, which on a
  // slow frame is 100ms later; SMIL counts from now, so each head begins at its run's delay less the ink's elapsed time.
  useLayoutEffect(() => {
    if (phase !== 'drawing' || calcStill()) return;
    const svg = svgRef.current;
    if (!svg) return;
    const heads = svg.querySelectorAll<SVGAnimationElement>('animateMotion[data-at]');
    const begin = (elapsed: number) =>
      heads.forEach((el) => {
        try {
          el.beginElementAt((Number(el.dataset.at) - elapsed) / 1000);
        } catch {
          /* an engine without SMIL draws the curves without a pen head */
        }
      });
    const ink = svg.querySelector('.rmhcalc-plot__ink')?.getAnimations?.()[0];
    if (!ink) {
      begin(0);
      return;
    }
    let live = true;
    ink.ready
      .then(() => {
        if (live) begin(typeof ink.currentTime === 'number' ? ink.currentTime : 0);
      })
      .catch(() => {
        // The draw was cancelled (the plot re-rendered or the panel hid): its heads have nothing left to ride.
        live = false;
      });
    return () => {
      live = false;
    };
  }, [phase, graph]);

  // When the last pen lifts, the draw markup (masks, heads) goes, and the plot is plain paths.
  useEffect(() => {
    if (phase !== 'drawing') return;
    const id = window.setTimeout(
      () => setDraw((d) => (d.graph === graph ? { graph, phase: 'done' } : d)),
      drawEnd + 100,
    );
    return () => window.clearTimeout(id);
  }, [phase, graph, drawEnd]);

  const live = pulsing && !still;
  const onScreen = useOnScreen(areaRef, live);

  // ── Reading the points ────────────────────────────────────────────────────────────────────────────────────────────
  const placed = useMemo(() => placedPoints(graph.series, view, scale), [graph.series, view, scale]);
  const cursor = useRef<[number, number] | null>(null);
  const pointerInside = useRef(false);
  const [announce, setAnnounce] = useState('');
  const announceTimer = useRef<number | undefined>(undefined);
  const outsideOff = useRef<(() => void) | null>(null);

  useEffect(
    () => () => {
      window.clearTimeout(announceTimer.current);
      outsideOff.current?.();
    },
    [],
  );
  // A new graph: whatever the reticle pointed at is gone. A new size keeps the keyboard's point, moved with the paper.
  const placedFor = useRef(graph);
  const onPlacedMoved = useEffectEvent(() => {
    if (placedFor.current !== graph) {
      placedFor.current = graph;
      cursor.current = null;
    }
    hideIfIdle();
  });
  useEffect(() => onPlacedMoved(), [placed]);

  const reading = (p: PlacedPoint) =>
    t('point', {
      ns: 'calc-graphs',
      defaultValue: '{{fn}} at x {{x}}, y {{y}}',
      fn: `y${p.s + 1}`,
      x: formatValue(p.x),
      y: formatValue(p.y),
    });

  const showAt = (p: PlacedPoint, hairX = p.px) => {
    reticleRef.current?.show({
      hairX: Math.min(x0 + pw, Math.max(x0, hairX)),
      px: p.px,
      py: p.py,
      text: reading(p),
      pen: p.s + 1,
      areaW: w,
      areaH: h,
    });
  };

  /** The plot has the keyboard's focus (a click or a tap focuses it too, but leaves the reticle to the pointer). */
  const keyboardFocused = () => {
    const el = areaRef.current;
    if (!el || document.activeElement !== el) return false;
    try {
      return el.matches(':focus-visible');
    } catch {
      return true;
    }
  };

  const hideIfIdle = () => {
    const at = cursor.current;
    if (keyboardFocused() && at && placed[at[0]]?.[at[1]]) showAt(placed[at[0]][at[1]]);
    else reticleRef.current?.hide();
  };

  const fromPointer = (e: PointerEvent<HTMLDivElement>) => {
    const rect = e.currentTarget.getBoundingClientRect();
    const px = e.clientX - rect.left;
    const py = e.clientY - rect.top;
    const hit = nearestPoint(placed, px, py);
    if (!hit) return;
    showAt(placed[hit[0]][hit[1]], px);
  };

  const onPointerMove = (e: PointerEvent<HTMLDivElement>) => {
    // A finger reads only while it is down (a horizontal drag; a vertical swipe scrolls the page).
    if (e.pointerType === 'touch' && e.buttons === 0) return;
    pointerInside.current = true;
    fromPointer(e);
  };

  const onPointerDown = (e: PointerEvent<HTMLDivElement>) => {
    if (e.pointerType !== 'touch') return;
    fromPointer(e);
    // On touch the reticle stays where the finger lifted, and a tap anywhere outside the plot puts it away.
    if (outsideOff.current) return;
    const area = e.currentTarget;
    const onDown = (ev: globalThis.PointerEvent) => {
      if (ev.target instanceof Node && area.contains(ev.target)) return;
      reticleRef.current?.hide();
      outsideOff.current?.();
    };
    document.addEventListener('pointerdown', onDown, true);
    outsideOff.current = () => {
      document.removeEventListener('pointerdown', onDown, true);
      outsideOff.current = null;
    };
  };

  const onPointerLeave = (e: PointerEvent<HTMLDivElement>) => {
    if (e.pointerType === 'touch') return;
    pointerInside.current = false;
    hideIfIdle();
  };

  const firstPoint = (): [number, number] | null => {
    const s = placed.findIndex((list) => list.length > 0);
    return s === -1 ? null : [s, 0];
  };

  const onFocus = () => {
    if (!keyboardFocused()) return;
    const at = cursor.current ?? firstPoint();
    if (!at) return;
    cursor.current = at;
    showAt(placed[at[0]][at[1]]);
  };

  const onBlur = () => {
    if (!pointerInside.current) reticleRef.current?.hide();
  };

  const onKeyDown = (e: KeyboardEvent<HTMLDivElement>) => {
    const at = cursor.current ?? firstPoint();
    if (!at) return;
    const next = stepPoint(placed, at, e.key);
    if (!next) return;
    e.preventDefault();
    cursor.current = next;
    const p = placed[next[0]][next[1]];
    showAt(p);
    window.clearTimeout(announceTimer.current);
    announceTimer.current = window.setTimeout(() => setAnnounce(reading(p)), ANNOUNCE_MS);
  };

  const fns = graph.series.map((s) => s.expression).join(', ');

  return (
    <figure className="rmhcalc-plot" data-draw={phase === 'drawing' ? '' : undefined}>
      <div className="rmhcalc-plot__frame">
        <div
          ref={areaRef}
          className="rmhcalc-plot__area"
          // The application role is what lets a screen reader in browse mode pass the arrow keys to the plot.
          role="application"
          aria-roledescription={t('graph-role', { ns: 'calc-graphs', defaultValue: 'graph' })}
          aria-label={t('graph-aria', {
            defaultValue: 'Graph of {{fns}}',
            fns,
          })}
          aria-describedby={keysId}
          tabIndex={0}
          data-offscreen={live && !onScreen ? '' : undefined}
          onPointerMove={onPointerMove}
          onPointerDown={onPointerDown}
          onPointerLeave={onPointerLeave}
          onFocus={onFocus}
          onBlur={onBlur}
          onKeyDown={onKeyDown}
        >
          <svg
            ref={svgRef}
            className="rmhcalc-plot__svg"
            viewBox={`0 0 ${w} ${h}`}
            width={w}
            height={h}
            direction="ltr"
            aria-hidden="true"
            focusable="false"
          >
            <defs>
              <clipPath id={`${uid}-clip`}>
                <rect x={x0} y={y0} width={pw} height={ph} />
              </clipPath>
              {drawing
                ? series.map((s, si) => (
                    <mask key={si} id={`${uid}-mask-${si}`} maskUnits="userSpaceOnUse" x="0" y="0" width={w} height={h}>
                      {s.paths.map((d, k) => (
                        <path
                          key={k}
                          className="rmhcalc-plot__ink"
                          d={d}
                          pathLength={1}
                          data-eased={s.timing.eased ? '' : undefined}
                          style={
                            {
                              '--delay': `${s.start + s.timing.runs[k].delay}ms`,
                              '--dur': `${s.timing.runs[k].dur}ms`,
                            } as CSSProperties
                          }
                        />
                      ))}
                    </mask>
                  ))
                : null}
            </defs>

            {/* The paper: minor rules first, the major rules at the model's ticks over them, then the frame. */}
            <g className="rmhcalc-plot__grid">
              <path className="rmhcalc-plot__minor" d={grid.minor} />
              <path className="rmhcalc-plot__major" d={grid.major} />
              <rect className="rmhcalc-plot__edge" x={x0 + 0.5} y={y0 + 0.5} width={pw - 1} height={ph - 1} />
            </g>

            {showXAxis ? (
              <line className="rmhcalc-plot__axis" x1={x0} y1={sy(0)} x2={x0 + pw} y2={sy(0)} pathLength={1} />
            ) : null}
            {showYAxis ? (
              <line className="rmhcalc-plot__axis" x1={sx(0)} y1={y0 + ph} x2={sx(0)} y2={y0} pathLength={1} />
            ) : null}

            <g ref={ticksRef} className="rmhcalc-plot__ticks">
              {xKept.map((k) => (
                <text key={`x${k}`} x={sx(xTicks[k])} y={y0 + ph + labelLine} textAnchor="middle">
                  {xLabels[k]}
                </text>
              ))}
              {yKept.map((k) => (
                <text key={`y${k}`} x={x0 - 8} y={sy(yTicks[k])} textAnchor="end" dominantBaseline="central">
                  {yLabels[k]}
                </text>
              ))}
            </g>
            {showXAxis ? (
              // Past the axis' end, in the frame's margin, where no index tag goes.
              <text className="rmhcalc-plot__letter" x={x0 + pw + 4} y={sy(0)} dominantBaseline="central">
                {AXIS_X}
              </text>
            ) : null}
            {showYAxis ? (
              <text className="rmhcalc-plot__letter" x={sx(0) + 8} y={y0 + 16}>
                {AXIS_Y}
              </text>
            ) : null}

            <g clipPath={`url(#${uid}-clip)`}>
              {series.map((s, si) => (
                <g
                  key={si}
                  className="rmhcalc-plot__series"
                  data-dashed={si % GRAPH_SERIES_DASH.length !== 0 ? '' : undefined}
                  mask={drawing ? `url(#${uid}-mask-${si})` : undefined}
                >
                  {s.paths.map((d, k) => (
                    <path
                      key={k}
                      id={`${uid}-run-${si}-${k}`}
                      className="rmhcalc-plot__line"
                      d={d}
                      strokeDasharray={dash(si)}
                      style={{ stroke: pen(si) }}
                    />
                  ))}
                </g>
              ))}
              {live
                ? series.flatMap((s, si) =>
                    s.paths.map((d, k) => (
                      <path
                        key={`p${si}-${k}`}
                        className="rmhcalc-pulse"
                        data-phase={(si + k) % 2 ? 'b' : undefined}
                        d={d}
                      />
                    )),
                  )
                : null}
              {drawing && !still
                ? series.flatMap((s, si) =>
                    s.paths.map((_, k) => {
                      const run = s.timing.runs[k];
                      const at = s.start + run.delay;
                      return (
                        <circle
                          key={`h${si}-${k}`}
                          className="rmhcalc-plot__head"
                          r="3.5"
                          style={{ '--at': `${at}ms`, '--fade-at': `${at + run.dur}ms` } as CSSProperties}
                        >
                          <animateMotion
                            data-at={at}
                            dur={`${run.dur}ms`}
                            begin="indefinite"
                            fill="freeze"
                            calcMode={s.timing.eased ? 'spline' : 'linear'}
                            keyTimes="0;1"
                            keyPoints="0;1"
                            keySplines={s.timing.eased ? KEY_SPLINES : undefined}
                          >
                            <mpath href={`#${uid}-run-${si}-${k}`} />
                          </animateMotion>
                        </circle>
                      );
                    }),
                  )
                : null}
            </g>

            {tags.map((tag) => (
              <g key={tag.si} className="rmhcalc-plot__tag" style={{ '--tag-at': `${tag.end}ms` } as CSSProperties}>
                <rect
                  x={tag.tx + 0.5}
                  y={tag.ty + 0.5}
                  width={TAG - 1}
                  height={TAG - 1}
                  style={{ stroke: pen(tag.si) }}
                />
                <text x={tag.tx + TAG / 2} y={tag.ty + TAG / 2} textAnchor="middle" dominantBaseline="central">
                  {tag.si + 1}
                </text>
              </g>
            ))}
          </svg>
          <PlotReticle ref={reticleRef} top={y0} height={ph} />
        </div>
        <p id={keysId} className="sr-only">
          {t('plot-keys', {
            ns: 'calc-graphs',
            defaultValue: 'Arrow keys step through the points. Page Up and Page Down jump further.',
          })}
        </p>
        <p className="sr-only" role="status">
          {announce}
        </p>
      </div>

      {/* The legend, in the plot's order whatever the page's direction. */}
      <figcaption className="rmhcalc-plot__legend" dir="ltr">
        <ol className="rmhcalc-plot__keys">
          {graph.series.map((s, i) => (
            <li key={i} className="rmhcalc-plot__key">
              <PenSample index={i} />
              <MathEcho source={s.expression} fallback className="rmhcalc-plot__fn" />
            </li>
          ))}
        </ol>
      </figcaption>
    </figure>
  );
}

/** The model's window as the plot sheet's strip writes it: "x −6 to 6, y −2 to 40". */
export function windowParts(view: GraphResult['view']) {
  return {
    xMin: formatTick(view.xMin),
    xMax: formatTick(view.xMax),
    yMin: formatTick(view.yMin),
    yMax: formatTick(view.yMax),
  };
}
