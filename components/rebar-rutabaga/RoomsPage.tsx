/**
 * The rooms: the building as a drawing sheet. One plan at 1:100 in white on cyanotype, laid on the steel, a title block, a scale bar and a
 * live coordinate readout; choosing a room (a button under the sheet) glides the view to it, dims the rest and adds its
 * dimension lines. The four rooms' words sit under the sheet whether or not one is chosen, and the materials schedule
 * is a real table.
 *
 * The sheet is drawn fully in server HTML. Under reduced motion the view snaps instead of gliding and the layers are
 * not drawn on. The glide is one rAF loop that ends when it arrives.
 */
import { useCallback, useEffect, useRef, useState } from 'react';
import type { CSSProperties } from 'react';
import { useTranslation } from 'react-i18next';
import {
  PASS,
  PLATFORM,
  ROOMS,
  SHEET,
  SHOP_TABLE,
  TABLES,
  bulbs,
  hallChairs,
  metresPerPx,
  shopChairs,
  viewFor,
} from '@/lib/rebar-rutabaga/plan';
import type { Rect, RoomId } from '@/lib/rebar-rutabaga/plan';
import { materialText } from './copy';
import { RrLink } from './shared';
import { prefersReducedMotion } from './motion/prefers';

/** The drawing references, in schedule order. The words are in `copy.ts`. */
const MATERIAL_REFS = ['M-01', 'M-02', 'M-03', 'M-04', 'M-05', 'M-06', 'M-07', 'M-08', 'M-09'] as const;

const ease = (x: number) => (x < 0.5 ? 4 * x * x * x : 1 - (-2 * x + 2) ** 3 / 2);
const fmt = (n: number) => (Math.round(n * 10) / 10).toString();
const vb = (r: Rect) => `${r.x.toFixed(3)} ${r.y.toFixed(3)} ${r.w.toFixed(3)} ${r.h.toFixed(3)}`;

function Dim({
  x1,
  y1,
  x2,
  y2,
  label,
  side,
}: {
  x1: number;
  y1: number;
  x2: number;
  y2: number;
  label: string;
  side: 'h' | 'v';
}) {
  const mx = (x1 + x2) / 2;
  const my = (y1 + y2) / 2;
  return (
    <g className="rp-dim rp-draw rp-l3">
      <path d={`M${x1} ${y1}L${x2} ${y2}`} pathLength={1} />
      {side === 'h' ? (
        <>
          <path d={`M${x1} ${y1 - 0.5}V${y1 + 0.5}M${x2} ${y2 - 0.5}V${y2 + 0.5}`} />
          <path d={`M${x1} ${y1}l0.7 -0.28v0.56zM${x2} ${y2}l-0.7 -0.28v0.56z`} className="rp-dim-head" />
          <text x={mx} y={y1 - 0.45} textAnchor="middle">
            {label}
          </text>
        </>
      ) : (
        <>
          <path d={`M${x1 - 0.5} ${y1}H${x1 + 0.5}M${x2 - 0.5} ${y2}H${x2 + 0.5}`} />
          <path d={`M${x1} ${y1}l-0.28 0.7h0.56zM${x2} ${y2}l-0.28 -0.7h0.56z`} className="rp-dim-head" />
          <text x={x1 - 0.5} y={my} textAnchor="end" dominantBaseline="middle">
            {label}
          </text>
        </>
      )}
    </g>
  );
}

function Sheet({
  sel,
  view,
  svgRef,
}: {
  sel: RoomId | null;
  view: Rect;
  svgRef: React.RefObject<SVGSVGElement | null>;
}) {
  const { t } = useTranslation('c-rebar-rutabaga');
  const chairs = hallChairs();
  const shop = shopChairs();
  const lamps = bulbs();
  const gridX = Array.from({ length: Math.ceil(SHEET.w) + 1 }, (_, i) => Math.ceil(SHEET.x) + i).filter(
    (x) => x <= SHEET.x + SHEET.w,
  );
  const gridY = Array.from({ length: Math.ceil(SHEET.h) + 1 }, (_, i) => Math.ceil(SHEET.y) + i).filter(
    (y) => y <= SHEET.y + SHEET.h,
  );
  const on = (id: RoomId) => (sel === id ? 'true' : 'false');
  const hall = ROOMS.hall;
  const sw = ROOMS.weighbridge;
  const sp = ROOMS.patterns;
  const bath = ROOMS.bath;
  return (
    <svg
      ref={svgRef}
      className="rp-plan"
      data-sel={sel ?? ''}
      viewBox={vb(view)}
      style={{ '--k': 0.044 } as CSSProperties}
      role="img"
      aria-label={t('rooms.sheetLabel', {
        defaultValue:
          'Plan of the building at 1:100: the weighbridge lobby on the left, the foundry hall 31 by 14 metres with six tables and twenty-two chairs, the bath along its north wall, and the pattern shop on the right with one table for ten.',
      })}
    >
      <g className="rp-grid" aria-hidden="true">
        {gridX.map((x) => (
          <path key={`x${x}`} d={`M${x} ${SHEET.y}V${SHEET.y + SHEET.h}`} data-major={x % 5 === 0 ? 'true' : 'false'} />
        ))}
        {gridY.map((y) => (
          <path key={`y${y}`} d={`M${SHEET.x} ${y}H${SHEET.x + SHEET.w}`} data-major={y % 5 === 0 ? 'true' : 'false'} />
        ))}
      </g>

      {/* the weighbridge lobby */}
      <g className="rp-room-g" data-on={on('weighbridge')}>
        <rect className="rp-wall rp-draw rp-l1" x={sw.x} y={sw.y} width={sw.w} height={sw.h} pathLength={1} />
        <g className="rp-draw rp-l2">
          <rect
            x={PLATFORM.x}
            y={PLATFORM.y}
            width={PLATFORM.w}
            height={PLATFORM.h}
            pathLength={1}
            className="rp-furn"
          />
          <path
            d={`M${PLATFORM.x} ${PLATFORM.y}L${PLATFORM.x + PLATFORM.w} ${PLATFORM.y + PLATFORM.h}M${PLATFORM.x + PLATFORM.w} ${PLATFORM.y}L${PLATFORM.x} ${PLATFORM.y + PLATFORM.h}`}
            className="rp-hair"
          />
        </g>
        <text className="rp-label" x={sw.x} y={sw.y + sw.h + 0.9}>
          {t('rooms.bridgeTitle', { defaultValue: 'The weighbridge' })}
        </text>
        <text className="rp-note" x={sw.x + 0.5} y={sw.y + 1}>
          {t('rooms.sheetPlatform', { defaultValue: 'Platform scale, 20 t' })}
        </text>
      </g>

      {/* the foundry hall */}
      <g className="rp-room-g" data-on={on('hall')}>
        <rect className="rp-wall rp-draw rp-l1" x={hall.x} y={hall.y} width={hall.w} height={hall.h} pathLength={1} />
        <path d={`M${hall.x} 6V8`} className="rp-door" />
        <path d={`M${hall.x + hall.w} 6V8`} className="rp-door" />
        <g className="rp-crane" aria-hidden="true">
          <path d={`M0.4 3.4H${hall.w - 0.4}M0.4 10.6H${hall.w - 0.4}`} />
        </g>
        <g className="rp-draw rp-l2">
          {TABLES.map((tb, i) => (
            <g key={i}>
              <rect x={tb.x} y={tb.y} width={tb.w} height={tb.h} pathLength={1} className="rp-furn" />
              <circle cx={tb.x + tb.w / 2} cy={tb.y + tb.h / 2} r={0.17} className="rp-flame" />
            </g>
          ))}
          {chairs.map((c, i) => (
            <rect key={i} x={c.x - 0.25} y={c.y - 0.25} width={0.5} height={0.5} pathLength={1} className="rp-chair" />
          ))}
        </g>
        <g className="rp-lamps" aria-hidden="true">
          {lamps.map((l, i) => (
            <circle key={i} cx={l.x} cy={l.y} r={0.14} />
          ))}
        </g>
        <text className="rp-label" x={hall.x + 0.6} y={hall.y + hall.h - 0.5}>
          {t('rooms.hallTitle', { defaultValue: 'The foundry hall' })}
        </text>
      </g>

      {/* the bath and the pass, along the north wall */}
      <g className="rp-room-g" data-on={sel === 'bath' || sel === 'hall' ? 'true' : 'false'}>
        <rect
          className="rp-bathbox rp-draw rp-l2"
          x={bath.x}
          y={bath.y}
          width={bath.w}
          height={bath.h}
          pathLength={1}
        />
        <path
          d={`M${bath.x + 0.3} ${bath.y + 0.9}q0.6 -0.35 1.2 0t1.2 0t1.2 0t1.2 0t1.2 0t1.2 0t1.2 0`}
          className="rp-hair"
        />
        <rect className="rp-furn rp-draw rp-l2" x={PASS.x} y={PASS.y} width={PASS.w} height={PASS.h} pathLength={1} />
        <text className="rp-note" x={bath.x + 0.3} y={bath.y + bath.h + 1.15}>
          {t('rooms.sheetBath', { defaultValue: 'Calcium bath, 4 °C, behind glass' })}
        </text>
        <text className="rp-note" x={PASS.x} y={PASS.y + PASS.h + 0.7}>
          {t('rooms.sheetPass', { defaultValue: 'Pass, 4.8 m' })}
        </text>
      </g>

      {/* the pattern shop */}
      <g className="rp-room-g" data-on={on('patterns')}>
        <rect className="rp-wall rp-draw rp-l1" x={sp.x} y={sp.y} width={sp.w} height={sp.h} pathLength={1} />
        <rect
          className="rp-templates"
          x={sp.x + 0.35}
          y={sp.y + 0.35}
          width={sp.w - 0.7}
          height={sp.h - 0.7}
          aria-hidden="true"
        />
        <g className="rp-draw rp-l2">
          <rect
            x={SHOP_TABLE.x + 0.5}
            y={SHOP_TABLE.y}
            width={SHOP_TABLE.w}
            height={SHOP_TABLE.h}
            pathLength={1}
            className="rp-furn"
          />
          {shop.map((c, i) => (
            <rect
              key={i}
              x={c.x + 0.5 - 0.25}
              y={c.y - 0.25}
              width={0.5}
              height={0.5}
              pathLength={1}
              className="rp-chair"
            />
          ))}
          {[0, 1, 2].map((i) => (
            <circle
              key={i}
              cx={SHOP_TABLE.x + 0.5 + 0.9 + i * 1.8}
              cy={SHOP_TABLE.y + 0.5}
              r={0.17}
              className="rp-flame"
            />
          ))}
        </g>
        <text className="rp-label" x={sp.x + 0.6} y={sp.y + sp.h + 0.9}>
          {t('rooms.patternsTitle', { defaultValue: 'The pattern shop' })}
        </text>
        <text className="rp-note" x={sp.x} y={sp.y - 0.6}>
          {t('rooms.sheetTemplates', { defaultValue: '212 templates on the walls' })}
        </text>
      </g>

      {/* dimension lines for the chosen room */}
      {sel ? (
        <g aria-hidden="true">
          <Dim
            x1={ROOMS[sel].x}
            y1={ROOMS[sel].y + ROOMS[sel].h + (sel === 'bath' ? 2.6 : 2.4)}
            x2={ROOMS[sel].x + ROOMS[sel].w}
            y2={ROOMS[sel].y + ROOMS[sel].h + (sel === 'bath' ? 2.6 : 2.4)}
            label={`${fmt(ROOMS[sel].w)} m`}
            side="h"
          />
          <Dim
            x1={ROOMS[sel].x - 1.4}
            y1={ROOMS[sel].y}
            x2={ROOMS[sel].x - 1.4}
            y2={ROOMS[sel].y + ROOMS[sel].h}
            label={`${fmt(ROOMS[sel].h)} m`}
            side="v"
          />
        </g>
      ) : null}
    </svg>
  );
}

export function RoomsPage() {
  const { t } = useTranslation('c-rebar-rutabaga');
  const [sel, setSel] = useState<RoomId | null>(null);
  const svgRef = useRef<SVGSVGElement>(null);
  const readout = useRef<HTMLSpanElement>(null);
  const scaleBar = useRef<HTMLSpanElement>(null);
  const cur = useRef<Rect>(viewFor(null));
  const raf = useRef(0);
  const pan = useRef<HTMLDivElement>(null);
  // On a phone the sheet is not zoomed to a room: it keeps one legible scale inside a region you pan, and choosing a
  // room slides the region to it. (Zooming to fit the whole sheet in 390 px left every label on top of the next.)
  const [narrow, setNarrow] = useState(false);
  useEffect(() => {
    const mq = window.matchMedia('(max-width: 640px)');
    const on = () => setNarrow(mq.matches);
    on();
    mq.addEventListener('change', on);
    return () => mq.removeEventListener('change', on);
  }, []);

  const apply = useCallback((r: Rect) => {
    const svg = svgRef.current;
    if (!svg) return;
    cur.current = r;
    svg.setAttribute('viewBox', vb(r));
    const k = metresPerPx(r, svg.clientWidth);
    svg.style.setProperty('--k', k.toFixed(5));
    if (scaleBar.current) scaleBar.current.style.inlineSize = `${(10 / k).toFixed(1)}px`;
  }, []);

  // Glide the view to the chosen room. One rAF loop for 700 ms; it stops on arrival. Snaps under reduced motion.
  useEffect(() => {
    const target = viewFor(narrow ? null : sel);
    if (narrow) {
      apply(target);
      const box = pan.current;
      const svg = svgRef.current;
      if (box && svg) {
        const r = sel ? ROOMS[sel] : null;
        const rtl = getComputedStyle(box).direction === 'rtl';
        const w = svg.clientWidth;
        const left = r
          ? ((r.x + r.w / 2 - SHEET.x) / SHEET.w) * w - box.clientWidth / 2
          : Math.max(0, ((ROOMS.hall.x - SHEET.x) / SHEET.w) * w - 24);
        const clamped = Math.max(0, Math.min(w - box.clientWidth, left));
        box.scrollTo({
          left: rtl ? -(w - box.clientWidth - clamped) : clamped,
          behavior: prefersReducedMotion() ? 'auto' : 'smooth',
        });
      }
      return;
    }
    if (prefersReducedMotion()) {
      apply(target);
      return;
    }
    const from = { ...cur.current };
    const t0 = performance.now();
    cancelAnimationFrame(raf.current);
    const step = (now: number) => {
      const p = Math.min(1, (now - t0) / 700);
      const e = ease(p);
      apply({
        x: from.x + (target.x - from.x) * e,
        y: from.y + (target.y - from.y) * e,
        w: from.w + (target.w - from.w) * e,
        h: from.h + (target.h - from.h) * e,
      });
      if (p < 1) raf.current = requestAnimationFrame(step);
    };
    raf.current = requestAnimationFrame(step);
    return () => cancelAnimationFrame(raf.current);
  }, [sel, apply, narrow]);

  // Keep the stroke and type scale true to the pixel when the sheet is resized.
  useEffect(() => {
    const svg = svgRef.current;
    if (!svg || typeof ResizeObserver === 'undefined') return;
    const ro = new ResizeObserver(() => apply(cur.current));
    ro.observe(svg);
    apply(cur.current);
    return () => ro.disconnect();
  }, [apply]);

  const onMove = (e: React.PointerEvent<Element>) => {
    const svg = svgRef.current;
    const m = svg?.getScreenCTM();
    if (!svg || !m || !readout.current) return;
    const p = new DOMPoint(e.clientX, e.clientY).matrixTransform(m.inverse());
    readout.current.textContent = `x ${p.x.toFixed(2)} m   y ${p.y.toFixed(2)} m`;
  };
  const onLeave = () => {
    if (readout.current) readout.current.textContent = 'x —   y —';
  };

  const rooms: { id: RoomId; title: string; body: string; meta: string[] }[] = [
    {
      id: 'weighbridge',
      title: t('rooms.bridgeTitle', { defaultValue: 'The weighbridge' }),
      body: t('rooms.bridgeBody', {
        defaultValue:
          'You come in where the lorries did, across a twenty-tonne platform scale that still reads to ten kilograms. Coats are taken here, and a glass of cold birch sap is poured while the table is finished. Fifteen minutes, standing; the bench along the wall is for anyone who would rather not.',
      }),
      meta: [
        t('rooms.bridgeMeta1', { defaultValue: '15 minutes' }),
        t('rooms.bridgeMeta2', { defaultValue: 'Step-free from the street' }),
      ],
    },
    {
      id: 'hall',
      title: t('rooms.hallTitle', { defaultValue: 'The foundry hall' }),
      body: t('rooms.hallBody', {
        defaultValue:
          'Thirty-one metres by fourteen, under the original roof trusses and the crane rail. Six steel tables, twenty-two chairs, twenty-four bulbs at nine per cent, and one candle on each table, which is most of the light you will eat by. Felt baffles in the trusses mean you hear your own table and none of the others.',
      }),
      meta: [t('rooms.hallMeta1', { defaultValue: '22 covers' }), t('rooms.hallMeta2', { defaultValue: '31 × 14 m' })],
    },
    {
      id: 'bath',
      title: t('rooms.bathTitle', { defaultValue: 'The bath' }),
      body: t('rooms.bathBody', {
        defaultValue:
          'Along the north wall, behind glass, the calcium bath is held at 4 °C and every course starts in it. The pass is beside it, 4.8 metres of heated stainless steel, and both can be seen from every chair. This was not the original plan; guests kept getting up to watch.',
      }),
      meta: [
        t('rooms.bathMeta1', { defaultValue: '4 °C' }),
        t('rooms.bathMeta2', { defaultValue: 'In view of every chair' }),
      ],
    },
    {
      id: 'patterns',
      title: t('rooms.patternsTitle', { defaultValue: 'The pattern shop' }),
      body: t('rooms.patternsBody', {
        defaultValue:
          'The room where the foundry kept its bending templates, two hundred and twelve of them, still hung on the walls in the order they were last used. One steel table for up to ten, the same nine courses, its own candle and its own door to the bath.',
      }),
      meta: [
        t('rooms.patternsMeta1', { defaultValue: 'Up to 10 guests' }),
        t('rooms.patternsMeta2', { defaultValue: 'Private' }),
      ],
    },
  ];

  const refs = ['1', '2', '3', '4', '5', '6'];
  const rows = ['A', 'B', 'C', 'D'];

  return (
    <div className="rp-page rp-site rp-p-rooms">
      <header className="rp-rooms-head">
        <div>
          <div className="rp-rule" aria-hidden="true" />
          <p className="rp-kicker">{t('rooms.kicker', { defaultValue: 'The rooms' })}</p>
          <h1 className="rp-title">{t('rooms.title', { defaultValue: 'Four rooms, one candle each.' })}</h1>
        </div>
        <p className="rp-lede">
          {t('rooms.lede', {
            defaultValue:
              'A weighbridge, a hall, a bath and a pattern shop: the order a lorry of steel once moved through the building, and the order you will.',
          })}
        </p>
      </header>

      <section className="rp-sheetwrap" aria-label={t('rooms.sheetTitle', { defaultValue: 'Ground floor plan' })}>
        <div className="rp-sheet">
          <ol className="rp-refs rp-refs-top" aria-hidden="true">
            {refs.map((r) => (
              <li key={r}>{r}</li>
            ))}
          </ol>
          <ol className="rp-refs rp-refs-side" aria-hidden="true">
            {rows.map((r) => (
              <li key={r}>{r}</li>
            ))}
          </ol>
          <div
            className="rp-sheet-draw"
            ref={pan}
            onPointerMove={onMove}
            onPointerLeave={onLeave}
            {...(narrow
              ? {
                  role: 'region',
                  tabIndex: 0,
                  'aria-label': t('rooms.panLabel', {
                    defaultValue: 'Ground floor plan, wider than the screen. Drag or scroll sideways to move along it.',
                  }),
                }
              : {})}
          >
            <Sheet sel={sel} view={viewFor(null)} svgRef={svgRef} />
            {sel ? (
              <button type="button" className="rp-whole" onClick={() => setSel(null)}>
                {t('rooms.whole', { defaultValue: 'Whole sheet' })}
              </button>
            ) : null}
          </div>
          <p className="rp-pan-hint">
            <span aria-hidden="true" className="rp-pan-arrow" />
            {t('rooms.panHint', { defaultValue: 'Drag the plan to move it. The bar is ten metres.' })}
          </p>
          <div className="rp-titleblock">
            <div className="rp-scale">
              <span className="rp-scalebar" ref={scaleBar} aria-hidden="true" />
              <span>{t('rooms.scale10', { defaultValue: '10 m' })}</span>
            </div>
            <div className="rp-tb-cell">
              <span className="rp-tb-k">{t('rooms.tbSheet', { defaultValue: 'Sheet' })}</span>
              <span>{t('rooms.tbSheetVal', { defaultValue: 'A-01 · Ground floor · 1:100' })}</span>
            </div>
            <div className="rp-tb-cell">
              <span className="rp-tb-k">{t('rooms.tbNote', { defaultValue: 'Note' })}</span>
              <span>{t('rooms.tbNoteVal', { defaultValue: 'Hall as built; other rooms indicative' })}</span>
            </div>
            <div className="rp-tb-cell rp-tb-read" aria-hidden="true">
              <span className="rp-tb-k">{t('rooms.tbPointer', { defaultValue: 'Pointer' })}</span>
              <span ref={readout}>x — y —</span>
            </div>
          </div>
        </div>
      </section>

      <section className="rp-notes" aria-labelledby="rp-rooms-list">
        <h2 id="rp-rooms-list" className="rp-sr">
          {t('rooms.listTitle', { defaultValue: 'The four rooms' })}
        </h2>
        <ol className="rp-notes-grid">
          {rooms.map((room, i) => (
            <li key={room.id} className="rp-note-card" data-on={sel === room.id ? 'true' : 'false'}>
              <p className="rp-no">{t('rooms.roomNo', { defaultValue: 'Room {{n}} of four', n: i + 1 })}</p>
              <h3>
                <button
                  type="button"
                  className="rp-pick"
                  aria-pressed={sel === room.id}
                  onClick={() => setSel(sel === room.id ? null : room.id)}
                >
                  {room.title}
                  <span className="rp-pick-state" aria-hidden="true">
                    {sel === room.id ? '◉' : '○'}
                  </span>
                </button>
              </h3>
              <p className="rp-note-body">{room.body}</p>
              <p className="rp-meta">
                {room.meta.map((m) => (
                  <span key={m}>
                    <bdi>{m}</bdi>
                  </span>
                ))}
              </p>
            </li>
          ))}
        </ol>
      </section>

      <section className="rp-sched" aria-labelledby="rp-room">
        <div className="rp-sched-head">
          <p className="rp-kicker">
            {t('room.caption', { defaultValue: 'Materials schedule — foundry hall, rev. C' })}
          </p>
          <h2 id="rp-room" className="rp-h2">
            {t('room.title', { defaultValue: 'The room, scheduled.' })}
          </h2>
          <p className="rp-sched-lede">
            {t('room.lede', {
              defaultValue:
                'Everything in the hall was either here in 1963 or chosen to admit that it was not. Nothing is distressed and nothing pretends.',
            })}
          </p>
        </div>
        <table className="rp-sched-table">
          <caption className="rp-sr">
            {t('room.caption', { defaultValue: 'Materials schedule — foundry hall, rev. C' })}
          </caption>
          <thead>
            <tr>
              <th scope="col">{t('room.ref', { defaultValue: 'Ref' })}</th>
              <th scope="col">{t('room.element', { defaultValue: 'Element' })}</th>
              <th scope="col">{t('room.spec', { defaultValue: 'Specification' })}</th>
            </tr>
          </thead>
          <tbody>
            {MATERIAL_REFS.map((ref) => {
              const m = materialText(ref, t);
              return (
                <tr key={ref}>
                  <td className="rp-ref">{ref}</td>
                  <th scope="row">{m.element}</th>
                  <td>{m.spec}</td>
                </tr>
              );
            })}
          </tbody>
        </table>
      </section>

      <footer className="rp-rooms-foot">
        <p className="rp-closing">{t('rooms.closingLine', { defaultValue: 'The pattern shop seats ten.' })}</p>
        <div className="rp-foot-links">
          <RrLink to="/rebar-rutabaga/private-dining" className="rp-btn rp-btn-solid">
            {t('rooms.closingPrivate', { defaultValue: 'Private dining' })}
          </RrLink>
          <RrLink to="/rebar-rutabaga/reservations" className="rp-btn">
            {t('site.closing.reserve', { defaultValue: 'Take a table' })}
          </RrLink>
        </div>
      </footer>
    </div>
  );
}
