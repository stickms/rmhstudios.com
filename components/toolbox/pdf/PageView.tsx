import { memo, useEffect, useMemo, useRef, useState, type KeyboardEvent, type PointerEvent } from 'react';
import { useTranslation } from 'react-i18next';
import { useArrival } from '@/components/ui/arrive';
import { Skeleton } from '@/components/ui/skeleton';
import { cn } from '@/lib/utils';
import { moved, type EditedPage, type Item } from '@/lib/toolbox/pdf/edits';
import type { Point, Rect } from '@/lib/toolbox/pdf/geometry';
import { paperColor } from '@/lib/toolbox/pdf/paper';
import { distanceTo, fromShown, nearest, outlineOf, resized, type Turn } from '@/lib/toolbox/pdf/place';
import { Fields } from './Fields';
import { InkView, ItemView } from './ItemView';
import { ReadNotice } from './ReadNotice';
import { readKey, type PageSize } from './facts';
import type { Drawing, Tool } from './tools';
import { useDrawnPage, useFacts, useNear } from './use-page';
import { linesFor, type Line, type Pdf } from './use-pdf';

const pointsOf = (corners: readonly Point[]) => corners.map((p) => `${p.x},${p.y}`).join(' ');

/** How far from a line or an item a finger may land and still mean it, in CSS pixels. */
const REACH = { mouse: 3, touch: 16 };
/** A press that moves less than this is a tap. */
const TAP = 4;

/** The colour of the page's paper around a shape, from what is on the screen. */
function paperOf(host: HTMLDivElement | null, corners: readonly Point[], frame: { width: number }): string {
  const canvas = host?.querySelector('canvas');
  const ctx = canvas?.getContext('2d', { willReadFrequently: true });
  if (!canvas || !ctx) return '#ffffff';
  const k = canvas.width / frame.width;
  const at = corners.map((p) => ({ x: p.x * k, y: p.y * k }));
  const [xs, ys] = [at.map((p) => p.x), at.map((p) => p.y)];
  const left = Math.max(0, Math.floor(Math.min(...xs)) - 8);
  const top = Math.max(0, Math.floor(Math.min(...ys)) - 8);
  const width = Math.min(canvas.width - left, Math.ceil(Math.max(...xs)) + 8 - left);
  const height = Math.min(canvas.height - top, Math.ceil(Math.max(...ys)) + 8 - top);
  if (width < 1 || height < 1) return '#ffffff';
  const { data } = ctx.getImageData(left, top, width, height);
  return paperColor({ width, height, data }, at.map((p) => ({ x: p.x - left, y: p.y - top })));
}

interface Gesture {
  kind: 'press' | 'move' | 'resize' | 'draw' | 'erase';
  from: Point;
  client: Point;
  item: Item | null;
  points: Point[];
}

export interface PageViewProps {
  pdf: Pdf;
  page: EditedPage;
  number: number;
  size: PageSize;
  /** CSS pixels for each point. */
  scale: number;
  tool: Tool;
  drawing: Drawing;
  blackOut: boolean;
  onText: (page: EditedPage, at: Point, turn: Turn) => void;
  onAdd: (page: EditedPage, item: Item) => void;
  /** Goes to the options of what is selected. */
  onOptions: () => void;
}

/** One page, drawn, with what can be changed on it over it. Its own points are the SVG's, so a zoom or a turn changes no numbers. */
export const PageView = memo(function PageView({ pdf, page, number, size, scale, tool, drawing, blackOut, onText, onAdd, onOptions }: PageViewProps) {
  const { t } = useTranslation('toolbox');
  const root = useRef<HTMLDivElement>(null);
  const near = useNear(root);
  const facts = useFacts(pdf, page, near);
  const { failed, host, drawn, key, items } = useDrawnPage(pdf, page, scale, near);
  const arrival = useArrival(drawn !== null);
  const read = pdf.session?.read.get(readKey(page));
  const lines = useMemo(() => (facts ? linesFor(facts, read ?? []) : []), [facts, read]);
  const taken = new Set(page.items.flatMap((i) => (i.kind === 'text' && i.line && (pdf.fresh.get(i.id) !== i || pdf.selected?.item.id === i.id) ? [i.line] : [])));
  const free = lines.filter((l) => !taken.has(l.key));
  const there = page.items.filter((i) => pdf.fresh.get(i.id) !== i && !(i.kind === 'text' && !i.text && i.id !== pdf.selected?.item.id));

  const turn = ((size.turn + page.turn) % 360) as Turn;
  const sideways = turn % 180 !== 0;
  const [width, height] = [size.width * scale, size.height * scale];
  const selected = pdf.selected?.page.id === page.id ? pdf.selected.item : null;

  const [hover, setHover] = useState<Line | null>(null);
  const [focused, setFocused] = useState(0);
  const [draft, setDraft] = useState<{ points: Point[] } | null>(null);
  const [busy, setBusy] = useState<string | null>(null);
  const gesture = useRef<Gesture | null>(null);
  const outline = (item: Item) => outlineOf(item, pdf.widthOf);

  // A finger that drags something must not scroll the page too, and only a listener of our own may say so.
  const surface = useRef<SVGSVGElement>(null);
  useEffect(() => {
    const hold = (e: TouchEvent) => {
      if (gesture.current && gesture.current.kind !== 'press' && e.cancelable) e.preventDefault();
    };
    const svg = surface.current!;
    svg.addEventListener('touchmove', hold, { passive: false });
    return () => svg.removeEventListener('touchmove', hold);
  }, []);

  const at = (e: { clientX: number; clientY: number }): Point => {
    const box = root.current!.getBoundingClientRect();
    return fromShown({ x: (e.clientX - box.x) / scale, y: (e.clientY - box.y) / scale }, turn, size);
  };
  const reach = (e: PointerEvent) => (e.pointerType === 'mouse' ? REACH.mouse : REACH.touch) / scale;

  const start = async (line: Line) => {
    setBusy(line.key);
    // What the line has already been made into is taken up again.
    const known = page.items.find((i) => i.kind === 'text' && i.line === line.key);
    if (known) pdf.select({ page: page.id, item: known.id });
    else await pdf.edit(page, line, lines);
    setBusy(null);
    setHover(null);
  };

  const onPointerDown = (e: PointerEvent<SVGSVGElement>) => {
    if (e.button !== 0 || !e.isPrimary) return;
    const from = at(e);
    const client = { x: e.clientX, y: e.clientY };
    const begin = (g: Omit<Gesture, 'from' | 'client'>) => {
      gesture.current = { ...g, from, client };
      if (g.kind !== 'press') e.currentTarget.setPointerCapture(e.pointerId);
    };
    if (tool === 'draw' || tool === 'erase') {
      begin({ kind: tool, item: null, points: [from] });
      return setDraft({ points: [from] });
    }
    if (tool === 'edit' && selected) {
      const corners = outline(selected);
      const handle = Math.hypot(from.x - corners[2]!.x, from.y - corners[2]!.y) <= (e.pointerType === 'mouse' ? 10 : 22) / scale;
      if (handle) return begin({ kind: 'resize', item: selected, points: [] });
      if (distanceTo(from, corners) <= reach(e)) return begin({ kind: 'move', item: selected, points: [] });
    }
    begin({ kind: 'press', item: null, points: [] });
  };

  const onPointerMove = (e: PointerEvent<SVGSVGElement>) => {
    const g = gesture.current;
    const p = at(e);
    if (!g) {
      if (e.pointerType === 'mouse' && tool === 'edit') setHover(nearest(p, there, outline, 0) ? null : nearest(p, free, (l) => l.corners, REACH.mouse / scale));
      return;
    }
    if (g.kind === 'press') return;
    if (g.kind === 'draw' || g.kind === 'erase') {
      const free = g.kind === 'draw' && (drawing.shape === 'pen' || drawing.shape === 'marker');
      const moves = free ? (e.nativeEvent.getCoalescedEvents?.() ?? []).map(at) : [];
      g.points = free ? [...g.points, ...(moves.length ? moves : [p])] : [g.from, p];
      return setDraft({ points: g.points });
    }
    if (Math.hypot(e.clientX - g.client.x, e.clientY - g.client.y) < TAP && !g.points.length) return;
    g.points = [p];
    const next = g.kind === 'move' ? moved(g.item!, p.x - g.from.x, p.y - g.from.y) : resized(g.item!, p, pdf.widthOf);
    pdf.put(page.id, next, `drag:${g.item!.id}:${e.pointerId}`);
  };

  const onPointerUp = (e: PointerEvent<SVGSVGElement>) => {
    const g = gesture.current;
    gesture.current = null;
    setDraft(null);
    if (!g) return;
    const p = at(e);
    const tap = Math.hypot(e.clientX - g.client.x, e.clientY - g.client.y) < TAP;
    if (g.kind === 'draw') {
      const { shape, color, width: stroke } = drawing;
      if (tap && shape !== 'pen') return;
      return onAdd(page, { id: crypto.randomUUID(), kind: 'ink', shape, strokes: [thinned(g.points, 0.6 / scale)], color, width: stroke });
    }
    if (g.kind === 'erase') {
      const box = between(g.from, p);
      if (box.width * scale < TAP || box.height * scale < TAP) return;
      return erase(box);
    }
    if (g.kind !== 'press' && !tap) return pdf.select({ page: page.id, item: g.item!.id });
    if (!tap) return;
    if (tool === 'text') return onText(page, p, turn);
    const item = nearest(p, there, outline, reach(e));
    if (item) return pdf.select({ page: page.id, item: item.id });
    const line = nearest(p, free, (l) => l.corners, reach(e));
    if (line) return void start(line);
    pdf.select(null);
  };

  const erase = (box: Rect) => {
    const item: Item = { id: crypto.randomUUID(), kind: 'erase', ...box, angle: 0, black: blackOut, paper: '#ffffff' };
    onAdd(page, { ...item, paper: paperOf(host.current, outline(item), size) });
  };

  const middle = (): Point => ({ x: size.width / 2, y: size.height / 2 });
  const onKeyDown = (e: KeyboardEvent<SVGSVGElement>) => {
    if (e.target !== e.currentTarget || (e.key !== 'Enter' && e.key !== ' ')) return;
    const c = middle();
    if (tool === 'text') onText(page, c, turn);
    else if (tool === 'erase') erase({ x: c.x - 60, y: c.y - 12, width: 120, height: 24 });
    else if (tool === 'draw') onAdd(page, { id: crypto.randomUUID(), kind: 'ink', shape: drawing.shape, color: drawing.color, width: drawing.width, strokes: [[{ x: c.x - 60, y: c.y }, { x: c.x + 60, y: drawing.shape === 'box' ? c.y + 40 : c.y }]] });
    else return;
    e.preventDefault();
  };

  const onLineKey = (e: KeyboardEvent<SVGGElement>, index: number) => {
    const by = { ArrowDown: 1, ArrowUp: -1 }[e.key];
    if (e.key === 'Enter' || e.key === ' ') void start(free[index]!).then(onOptions);
    else if (by !== undefined) {
      const next = Math.max(0, Math.min(free.length - 1, index + by));
      setFocused(next);
      e.currentTarget.parentElement?.querySelectorAll<SVGGElement>('[data-line]')[next]?.focus();
    } else return;
    e.preventDefault();
  };

  const onItemKey = (e: KeyboardEvent<SVGGElement>, item: Item) => {
    if (e.key === 'Enter' || e.key === ' ') {
      pdf.select({ page: page.id, item: item.id });
      onOptions();
      return e.preventDefault();
    }
    if (e.key === 'Delete' || e.key === 'Backspace') {
      pdf.remove(page.id, item.id);
      return e.preventDefault();
    }
    const arrow = ({ ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] } as const)[e.key as 'ArrowLeft'];
    if (!arrow) return;
    e.preventDefault();
    const step = e.altKey ? 10 : 2;
    const [zero, by] = [fromShown({ x: 0, y: 0 }, turn, size), fromShown({ x: arrow[0] * step, y: arrow[1] * step }, turn, size)];
    const [dx, dy] = [by.x - zero.x, by.y - zero.y];
    const corner = outline(item)[2]!;
    pdf.put(page.id, e.shiftKey ? resized(item, { x: corner.x + dx, y: corner.y + dy }, pdf.widthOf) : moved(item, dx, dy), `keys:${item.id}`);
  };

  const label = t('pdf-page', { defaultValue: 'Page {{number}}', number });
  const line = 1.5 / scale;
  const drawingTool = tool === 'draw' || tool === 'erase';
  return (
    <section aria-label={label} className="flex flex-col gap-2">
      <div className="flex items-baseline justify-between gap-3">
        <h3 className="t-meta">{label}</h3>
        {busy && (
          <span className="t-meta" role="status">
            {t('pdf-matching', { defaultValue: 'Matching the letters' })}
          </span>
        )}
      </div>
      {facts && <ReadNotice pdf={pdf} page={page} facts={facts} near={near} />}
      <div ref={root} dir="ltr" data-pdf-page={page.id} className="relative pdf-sheet outline-1 outline-site-border" style={{ width: sideways ? height : width, height: sideways ? width : height }}>
        <div className="absolute start-1/2 top-1/2" style={{ width, height, transform: `translate(-50%, -50%) rotate(${turn}deg)` }}>
          {!drawn && !failed && <Skeleton className="absolute inset-0" />}
          <div ref={host} className={cn('absolute inset-0', arrival)} />
          {failed && !drawn && <p className="t-body p-4">{t('pdf-page-damaged', { defaultValue: 'This page is damaged and cannot be drawn. It is saved as it was.' })}</p>}
          <svg
            ref={surface}
            viewBox={`0 0 ${size.width} ${size.height}`}
            role="group"
            aria-label={t('pdf-page-surface', { defaultValue: 'Contents of page {{number}}', number })}
            tabIndex={tool === 'edit' ? undefined : 0}
            data-gesture=""
            className={cn('absolute inset-0 size-full overflow-hidden select-none', drawingTool ? 'cursor-crosshair touch-none' : tool === 'text' ? 'cursor-text' : hover && 'cursor-text')}
            onPointerDown={onPointerDown}
            onPointerMove={onPointerMove}
            onPointerUp={onPointerUp}
            onPointerCancel={() => {
              gesture.current = null;
              setDraft(null);
            }}
            onPointerLeave={() => setHover(null)}
            onKeyDown={onKeyDown}
          >
            {/* What is taken off the page is covered until the page has been drawn without it. */}
            {drawn?.key !== key &&
              items.map((i) =>
                i.kind === 'text' && i.replaces && !drawn?.items.has(i.id) ? (
                  <Patch key={i.id} corners={i.replaces.areas.length ? i.replaces.areas : lines.filter((l) => l.key === i.line).map((l) => l.corners)} host={host.current} frame={size} />
                ) : i.kind === 'erase' ? (
                  <polygon key={i.id} points={pointsOf(outline(i))} fill={i.paper} />
                ) : null,
              )}
            {near && pdf.session && there.map((i) => <ItemView key={i.id} item={i} source={page.source} session={pdf.session!} />)}
            {hover && <polygon points={pointsOf(hover.corners)} fill="var(--pdf-select)" fillOpacity={0.14} stroke="var(--pdf-select)" strokeWidth={line / 1.5} />}
            {near && tool === 'edit' && (
              <g>
                {free.map((l, i) => (
                  <g key={l.key} data-line="" role="button" tabIndex={i === Math.min(focused, free.length - 1) ? 0 : -1} aria-label={t('pdf-change-line', { defaultValue: 'Change "{{text}}"', text: l.text })} onKeyDown={(e) => onLineKey(e, i)} className="pdf-mark pointer-events-none">
                    <polygon points={pointsOf(l.corners)} fill="none" />
                  </g>
                ))}
              </g>
            )}
            {there.map((i) => (
              <g key={i.id} role="button" tabIndex={0} aria-pressed={selected?.id === i.id} aria-label={nameOf(t, i)} onKeyDown={(e) => onItemKey(e, i)} className="pdf-mark pointer-events-none">
                <polygon points={pointsOf(outline(i))} fill="none" />
              </g>
            ))}
            {selected && tool === 'edit' && <Frame corners={outline(selected)} scale={scale} />}
            {draft && tool === 'draw' && <InkView item={{ ...drawing, strokes: [draft.points] }} />}
            {draft && tool === 'erase' && draft.points[1] && <rect {...between(draft.points[0]!, draft.points[1])} fill={blackOut ? '#000000' : 'var(--pdf-select)'} fillOpacity={blackOut ? 0.6 : 0.14} stroke="var(--pdf-select)" strokeWidth={line} />}
          </svg>
          {near && facts && tool === 'edit' && page.source === pdf.file?.id && facts.fields.length > 0 && <Fields pdf={pdf} fields={facts.fields} scale={scale} />}
        </div>
      </div>
    </section>
  );
});

function nameOf(t: (key: string, options: Record<string, string>) => string, item: Item): string {
  switch (item.kind) {
    case 'text':
      return t('pdf-item-text', { defaultValue: 'Text "{{text}}"', text: item.text });
    case 'picture':
      return t('pdf-item-picture', { defaultValue: 'Picture' });
    case 'ink':
      return t('pdf-item-ink', { defaultValue: 'Drawing' });
    case 'erase':
      return t('pdf-item-erase', { defaultValue: 'Erased area' });
  }
}

/** The box around what is selected, and the corner that resizes it. Both can be dragged, so neither scrolls the page. */
function Frame({ corners: tight, scale }: { corners: readonly Point[]; scale: number }) {
  const corners = widened(tight, 3 / scale);
  const far = corners[2]!;
  return (
    <g>
      <polygon points={pointsOf(corners)} fill="transparent" stroke="#ffffff" strokeWidth={4 / scale} className="cursor-move touch-none" />
      <polygon points={pointsOf(corners)} fill="none" stroke="var(--pdf-select)" strokeWidth={2 / scale} className="pointer-events-none" />
      <circle cx={far.x} cy={far.y} r={18 / scale} fill="transparent" className="cursor-nwse-resize touch-none" />
      <circle cx={far.x} cy={far.y} r={6 / scale} fill="#ffffff" stroke="var(--pdf-select)" strokeWidth={2 / scale} className="pointer-events-none" />
    </g>
  );
}

/** The box a little further out, so its line is not on the letters. */
function widened(corners: readonly Point[], by: number): Point[] {
  const [a, b, , d] = corners as [Point, Point, Point, Point];
  const unit = (p: Point, q: Point) => {
    const length = Math.hypot(q.x - p.x, q.y - p.y) || 1;
    return { x: ((q.x - p.x) / length) * by, y: ((q.y - p.y) / length) * by };
  };
  const [along, down] = [unit(a, b), unit(a, d)];
  return corners.map((p, i) => {
    const [i1, j1] = [i === 1 || i === 2 ? 1 : -1, i >= 2 ? 1 : -1];
    return { x: p.x + along.x * i1 + down.x * j1, y: p.y + along.y * i1 + down.y * j1 };
  });
}

/** Paper over what was replaced. */
function Patch({ corners, host, frame }: { corners: readonly (readonly Point[])[]; host: HTMLDivElement | null; frame: { width: number } }) {
  const [colors] = useState(() => corners.map((c) => paperOf(host, c, frame)));
  return corners.map((c, i) => <polygon key={i} points={pointsOf(c)} fill={colors[i] ?? '#ffffff'} />);
}

const between = (a: Point, b: Point): Rect => ({ x: Math.min(a.x, b.x), y: Math.min(a.y, b.y), width: Math.abs(a.x - b.x), height: Math.abs(a.y - b.y) });

/** Points closer together than `least` say nothing more about a stroke. */
const thinned = (points: readonly Point[], least: number): Point[] => {
  const out: Point[] = [];
  points.forEach((p, i) => {
    const last = out.at(-1);
    if (!last || i === points.length - 1 || Math.hypot(p.x - last.x, p.y - last.y) >= least) out.push(p);
  });
  return out;
};
