/**
 * Compose's diagram: populations as circles sized by cell count, projections as curves, edited in place. Drag a
 * circle to move it; drag from its small port to another circle (or back onto itself) to connect; select a circle or
 * a curve to edit it in the inspector. Excitatory projections end in an arrow and are solid; inhibitory ones end in a
 * bar and are dashed, so the sign never rests on colour. Every circle and curve is also a keyboard button, and the
 * inspector's "Connect to" does what the drag does.
 *
 * Live activity is written straight to the DOM by Compose (`setActivity`), at most four times a second.
 */
import { forwardRef, useCallback, useEffect, useImperativeHandle, useMemo, useRef, useState } from 'react';
import type { KeyboardEvent, PointerEvent as RPointerEvent } from 'react';
import { useTranslation } from 'react-i18next';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';
import { clamp } from '@/lib/core/math';
import type { Composition, Projection } from '@/lib/adaptive-intelligence/lab/types';
import { setText } from './text-node';

export type Selection = { kind: 'pop'; id: string } | { kind: 'proj'; id: string } | null;

export interface DiagramHandle {
  setActivity: (ids: readonly string[], hz: readonly number[]) => void;
}

const PAD = 48;

const radius = (size: number) => clamp(16 + 7 * Math.log10(Math.max(1, size)), 22, 46);

type Drag =
  | { kind: 'move'; id: string; ox: number; oy: number; sx: number; sy: number; moved: boolean }
  | { kind: 'wire'; from: string; x: number; y: number };

export const Diagram = forwardRef<
  DiagramHandle,
  {
    comp: Composition;
    sel: Selection;
    onSelect: (s: Selection) => void;
    onMove: (id: string, x: number, y: number) => void;
    onConnect: (from: string, to: string) => void;
  }
>(function Diagram({ comp, sel, onSelect, onMove, onConnect }, ref) {
  const { t } = useTranslation('c-rmhtech');
  const lf = useLocaleFormat();
  const wrap = useRef<HTMLDivElement>(null);
  const svg = useRef<SVGSVGElement>(null);
  const [size, setSize] = useState({ w: 960, h: 440 });
  const [drag, setDrag] = useState<Drag | null>(null);
  const live = useRef(new Map<string, { ring: SVGCircleElement | null; text: SVGTextElement | null }>());

  useEffect(() => {
    const el = wrap.current;
    if (!el || typeof ResizeObserver === 'undefined') return;
    const ro = new ResizeObserver(() => {
      const w = Math.max(280, el.clientWidth);
      setSize({ w, h: w < 600 ? 400 : 440 });
    });
    ro.observe(el);
    return () => ro.disconnect();
  }, []);

  useImperativeHandle(ref, () => ({
    setActivity(ids, hz) {
      ids.forEach((id, k) => {
        const n = live.current.get(id);
        if (!n) return;
        const v = hz[k] ?? 0;
        if (n.ring) n.ring.style.opacity = String(clamp(v / 40, 0, 1));
        const hzText = lf.number(v, { maximumFractionDigits: v < 10 ? 1 : 0 });
        const size = Number(n.text?.dataset.n ?? 0);
        setText(
          n.text,
          size === 1
            ? t('lab.diagram.one-cell-hz', { defaultValue: 'One cell, {{hz}} Hz', hz: hzText })
            : t('lab.diagram.cells-hz', { defaultValue: '{{n}} cells, {{hz}} Hz', n: lf.number(size), hz: hzText }),
        );
      });
    },
  }));

  const px = useCallback((x: number) => PAD + x * (size.w - 2 * PAD), [size.w]);
  const py = useCallback((y: number) => PAD + y * (size.h - 2 * PAD - 24), [size.h]);
  const pos = useMemo(() => {
    const m = new Map<string, { x: number; y: number; r: number }>();
    // smaller circles on a phone, so names and rates have room between them
    const k = size.w < 600 ? 0.72 : 1;
    for (const p of comp.populations) m.set(p.id, { x: px(p.x), y: py(p.y), r: radius(p.size) * k });
    return m;
  }, [comp.populations, px, py, size.w]);

  const toLocal = (e: { clientX: number; clientY: number }) => {
    const r = svg.current!.getBoundingClientRect();
    return { x: ((e.clientX - r.left) / r.width) * size.w, y: ((e.clientY - r.top) / r.height) * size.h };
  };

  const onNodeDown = (e: RPointerEvent, id: string) => {
    e.stopPropagation();
    // no text selection while dragging; focus moves by keyboard, and the node is selected on release
    e.preventDefault();
    const p = toLocal(e);
    const n = pos.get(id)!;
    svg.current?.setPointerCapture(e.pointerId);
    setDrag({ kind: 'move', id, ox: p.x - n.x, oy: p.y - n.y, sx: p.x, sy: p.y, moved: false });
  };
  const onPortDown = (e: RPointerEvent, id: string) => {
    e.stopPropagation();
    e.preventDefault();
    const p = toLocal(e);
    svg.current?.setPointerCapture(e.pointerId);
    setDrag({ kind: 'wire', from: id, x: p.x, y: p.y });
  };
  const onMoveEv = (e: RPointerEvent) => {
    if (!drag) return;
    const p = toLocal(e);
    if (drag.kind === 'move') {
      const moved = drag.moved || Math.hypot(p.x - drag.sx, p.y - drag.sy) > 4;
      if (moved) {
        onMove(
          drag.id,
          clamp((p.x - drag.ox - PAD) / (size.w - 2 * PAD), 0, 1),
          clamp((p.y - drag.oy - PAD) / (size.h - 2 * PAD - 24), 0, 1),
        );
      }
      if (moved !== drag.moved) setDrag({ ...drag, moved });
    } else setDrag({ ...drag, x: p.x, y: p.y });
  };
  const onUp = (e: RPointerEvent) => {
    if (!drag) return;
    if (drag.kind === 'move' && !drag.moved) onSelect({ kind: 'pop', id: drag.id });
    if (drag.kind === 'wire') {
      const p = toLocal(e);
      for (const [id, n] of pos) {
        if (Math.hypot(p.x - n.x, p.y - n.y) <= n.r + 8) {
          onConnect(drag.from, id);
          break;
        }
      }
    }
    setDrag(null);
  };

  const keyNode = (e: KeyboardEvent, id: string) => {
    const p = comp.populations.find((q) => q.id === id);
    if (!p) return;
    if (e.key === 'Enter' || e.key === ' ') {
      e.preventDefault();
      onSelect({ kind: 'pop', id });
      return;
    }
    const step = e.shiftKey ? 0.1 : 0.02;
    const moves: Record<string, [number, number]> = { ArrowLeft: [-step, 0], ArrowRight: [step, 0], ArrowUp: [0, -step], ArrowDown: [0, step] };
    const m = moves[e.key];
    if (m) {
      e.preventDefault();
      onMove(id, clamp(p.x + m[0], 0, 1), clamp(p.y + m[1], 0, 1));
    }
  };

  const reverse = new Set(comp.projections.map((p) => `${p.from}>${p.to}`));
  const kindOf = new Map(comp.populations.map((p) => [p.id, p.kind]));
  const nameOf = new Map(comp.populations.map((p) => [p.id, p.name]));

  const edgePath = (pr: Projection): { d: string; mx: number; my: number } => {
    const a = pos.get(pr.from)!;
    const b = pos.get(pr.to)!;
    if (pr.from === pr.to) {
      const r = a.r;
      const x0 = a.x - r * 0.55;
      const y0 = a.y - r * 0.8;
      const x1 = a.x + r * 0.55;
      return {
        d: `M${x0} ${y0} C${a.x - r * 1.6} ${a.y - r * 2.6} ${a.x + r * 1.6} ${a.y - r * 2.6} ${x1} ${y0 - 2}`,
        mx: a.x,
        my: a.y - r * 2.1,
      };
    }
    const dx = b.x - a.x;
    const dy = b.y - a.y;
    const len = Math.max(1, Math.hypot(dx, dy));
    const ux = dx / len;
    const uy = dy / len;
    const bend = reverse.has(`${pr.to}>${pr.from}`) ? 26 : 12;
    const cx = (a.x + b.x) / 2 - uy * bend;
    const cy = (a.y + b.y) / 2 + ux * bend;
    // trim each end to its circle, plus room for the marker at the target
    const sx = a.x + ux * a.r;
    const sy = a.y + uy * a.r;
    const ex = b.x - ux * (b.r + 6);
    const ey = b.y - uy * (b.r + 6);
    return { d: `M${sx} ${sy} Q${cx} ${cy} ${ex} ${ey}`, mx: (sx + 2 * cx + ex) / 4, my: (sy + 2 * cy + ey) / 4 };
  };

  const wireFrom = drag?.kind === 'wire' ? pos.get(drag.from) : undefined;

  return (
    <div ref={wrap} className="lb-diagram" dir="ltr">
      <svg
        ref={svg}
        className="lb-diagram-svg"
        viewBox={`0 0 ${size.w} ${size.h}`}
        width={size.w}
        height={size.h}
        role="group"
        aria-label={t('lab.diagram.label', { defaultValue: 'Populations and their connections' })}
        onPointerMove={onMoveEv}
        onPointerUp={onUp}
        onPointerCancel={() => setDrag(null)}
        onPointerDown={() => onSelect(null)}
      >
        <defs>
          <marker id="lb-arrow" viewBox="0 0 10 10" refX="8" refY="5" markerWidth="8" markerHeight="8" orient="auto-start-reverse">
            <path d="M0 0L10 5L0 10z" className="lb-mark-e" />
          </marker>
          <marker id="lb-bar" viewBox="0 0 10 10" refX="5" refY="5" markerWidth="9" markerHeight="9" orient="auto">
            <path d="M5 0V10" className="lb-mark-i" />
          </marker>
        </defs>
        {comp.projections.map((pr) => {
          if (!pos.has(pr.from) || !pos.has(pr.to)) return null;
          const { d, mx, my } = edgePath(pr);
          const inh = kindOf.get(pr.from) === 'inh';
          const on = sel?.kind === 'proj' && sel.id === pr.id;
          const label = t('lab.diagram.edge', {
            defaultValue: '{{from}} to {{to}}, {{sign}}, probability {{p}}, weight {{w}} mV',
            from: nameOf.get(pr.from),
            to: nameOf.get(pr.to),
            sign: inh
              ? t('lab.diagram.inhibitory', { defaultValue: 'inhibitory' })
              : t('lab.diagram.excitatory', { defaultValue: 'excitatory' }),
            p: pr.p,
            w: pr.weight,
          });
          return (
            <g
              key={pr.id}
              className="lb-edge"
              data-inh={inh ? '' : undefined}
              data-on={on ? '' : undefined}
              role="button"
              tabIndex={0}
              aria-pressed={on}
              aria-label={label}
              onPointerDown={(e) => {
                e.stopPropagation();
                onSelect({ kind: 'proj', id: pr.id });
              }}
              onKeyDown={(e) => {
                if (e.key === 'Enter' || e.key === ' ') {
                  e.preventDefault();
                  onSelect({ kind: 'proj', id: pr.id });
                }
              }}
            >
              <path d={d} className="lb-edge-hit" />
              <path d={d} className="lb-edge-line" markerEnd={inh ? 'url(#lb-bar)' : 'url(#lb-arrow)'} />
              {pr.plastic ? (
                <text x={mx} y={my - 6} className="lb-edge-tag" textAnchor="middle" aria-hidden="true">
                  {t('lab.diagram.stdp', { defaultValue: 'STDP' })}
                </text>
              ) : null}
            </g>
          );
        })}
        {wireFrom && drag?.kind === 'wire' ? (
          <line x1={wireFrom.x} y1={wireFrom.y} x2={drag.x} y2={drag.y} className="lb-wire" />
        ) : null}
        {comp.populations.map((p) => {
          const n = pos.get(p.id)!;
          const on = sel?.kind === 'pop' && sel.id === p.id;
          const inh = p.kind === 'inh';
          return (
            <g
              key={p.id}
              className="lb-node"
              data-inh={inh ? '' : undefined}
              data-on={on ? '' : undefined}
              role="button"
              tabIndex={0}
              aria-pressed={on}
              aria-label={t('lab.diagram.node', {
                defaultValue: '{{name}}, {{n}} cells, {{sign}}',
                name: p.name,
                n: p.size,
                sign: inh
                  ? t('lab.diagram.inhibitory', { defaultValue: 'inhibitory' })
                  : t('lab.diagram.excitatory', { defaultValue: 'excitatory' }),
              })}
              onKeyDown={(e) => keyNode(e, p.id)}
            >
              <circle
                cx={n.x}
                cy={n.y}
                r={n.r + 6}
                className="lb-node-glow"
                ref={(el) => {
                  const cur = live.current.get(p.id) ?? { ring: null, text: null };
                  cur.ring = el;
                  live.current.set(p.id, cur);
                }}
              />
              <circle cx={n.x} cy={n.y} r={n.r} className="lb-node-body" onPointerDown={(e) => onNodeDown(e, p.id)} />
              {inh ? (
                <path d={`M${n.x - n.r * 0.4} ${n.y}H${n.x + n.r * 0.4}`} className="lb-node-glyph" aria-hidden="true" />
              ) : (
                <path
                  d={`M${n.x - n.r * 0.4} ${n.y}H${n.x + n.r * 0.4}M${n.x} ${n.y - n.r * 0.4}V${n.y + n.r * 0.4}`}
                  className="lb-node-glyph"
                  aria-hidden="true"
                />
              )}
              <g className="lb-port" onPointerDown={(e) => onPortDown(e, p.id)} aria-hidden="true">
                <circle cx={n.x + n.r} cy={n.y} r={22} className="lb-port-hit" />
                <circle cx={n.x + n.r} cy={n.y} r={7} className="lb-port-dot" />
              </g>
              <text x={n.x} y={n.y + n.r + 18} textAnchor="middle" className="lb-node-name">
                {p.name}
              </text>
              <text
                x={n.x}
                y={n.y + n.r + 34}
                textAnchor="middle"
                className="lb-node-hz"
                data-n={p.size}
                ref={(el) => {
                  const cur = live.current.get(p.id) ?? { ring: null, text: null };
                  cur.text = el;
                  live.current.set(p.id, cur);
                }}
              >
                {p.size === 1
                  ? t('lab.diagram.one-cell', { defaultValue: 'One cell' })
                  : t('lab.diagram.cells', { defaultValue: '{{n}} cells', n: lf.number(p.size) })}
              </text>
            </g>
          );
        })}
      </svg>
    </div>
  );
});
