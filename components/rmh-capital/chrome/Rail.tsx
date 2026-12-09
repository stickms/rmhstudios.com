/**
 * The bottom bar: a glass capsule floating at the foot of the screen over the tape. Back and Forward are 44px round
 * glass buttons at its two ends. Between them, one line of text over a 2px track.
 *
 * - The text names the place: on the journey the chapter in a quieter ink, then what is under the reader now in the
 *   main ink. On a phone it is the place alone. It wraps, and is never cut with an ellipsis. A hover over the track
 *   previews the chapter under the pointer. The place's value is isolated (`<bdi>`), so a figure such as "$100 million"
 *   reads in order inside Arabic.
 * - The track is cut into cells (chrome/track.ts): one per chapter on the journey (at least 32px each), one per rest
 *   stop on any other page (at least 12px each). The travelled part is drawn in the ink gradient (emerald to cobalt),
 *   the rest in the muted line colour, and an 8px dot in the signal colour stands at the reader's place. The dot and
 *   the travelled part are written from the tape's store on every scroll (no frame loop, no lag of their own).
 * - A press on the track ends on a rest stop, never between stops: the rest nearest the pressed place (on the
 *   journey too: the chapter's first rest is for PageUp, PageDown and the top bar's links, not for a press). The dot is dragged free
 *   while it is held and settles on the nearest stop when it is let go.
 * - That middle part is the page's one slider for assistive tech (the ARIA APG slider pattern) at every width:
 *   `aria-valuenow` is the stop, `aria-valuemax` the stop count (both left out until the tape has measured, so the
 *   server never prints a number the client then changes), `aria-valuetext` "{readout}, n of m". The arrows step a
 *   stop (forward is right, or left under RTL; up is forward), Home and End go to the ends, PageUp and PageDown
 *   take the larger step (the previous or next chapter on the journey, three stops elsewhere).
 *
 * `.rc-rail` is the band the bar has always held (its height is `--rc-bb`); it paints nothing and takes the ground
 * under the middle of the screen (`data-rc-ground`, written by useTape, first set by the server) so the capsule's ink
 * and glass follow it, and the top bar follows it too. The hooks useTape writes stay: `[data-rc-readout]` (the text
 * under the marker), `[data-rc-count]` (kept for the engine and the walkers, hidden), `[data-rc-back]` and
 * `[data-rc-forward]` (`aria-disabled`) and `[data-rc-mark]` (an empty, invisible stand-in for the marker: useTape
 * measures where the reading line is from it).
 *
 * References (SR1, from SPEC D8, all applied before; this pass only changes the track's cells, the dot and the ink):
 * Fluid Glass (the centred capsule), Journalist House (one name over one thin rule), Eightythree Design (a station
 * line with named nodes: here a cell per stop), the ARIA APG slider pattern (the one slider, its keys and its value
 * text). design.md sections 1 (nothing cut, nothing under the bar), 3 (one weight set) and 8 (sources) apply.
 */
import { useEffect, useMemo, useRef, useState } from 'react';
import type { CSSProperties, KeyboardEvent, PointerEvent, RefObject } from 'react';
import { useTranslation } from 'react-i18next';
import { useGlass } from '../glass/useGlass';
import { dirSign, sliderMove } from '../tape/tape-math';
import { tapeStore, useTapeState } from '../tape/store';
import type { TapeControls } from '../tape/useTape';
import {
  CHAPTER_MIN,
  STOP_MIN,
  bigStep,
  cellAtX,
  cellsOfStops,
  firstStopOf,
  fractionOfX,
  layoutCells,
  xOfFraction,
} from './track';
import type { Cell } from './track';

export interface RailProps {
  /** What x means on the page. The capsule does not print it; kept so existing callers compile. */
  label?: string;
  /** What is under the reader at first (the server's guess; useTape rewrites it on scroll). */
  readout: string;
  /** The stop count as the server prints it ("1 / 22"); useTape rewrites it. Hidden. */
  count: string;
  onBack: () => void;
  onForward: () => void;
  /** The tape's controls. Without them the track does not respond to the pointer. */
  controls?: RefObject<TapeControls | null>;
  /** The ground the rail starts on (the server's guess; useTape keeps it true from then on). */
  ground?: 'paper' | 'deep';
}

/** A press that moves less than this many px is a press, not a drag. */
const DRAG_SLOP = 4;
/** A press this close to the dot (px) takes the dot; a finger gets more room. */
const DOT_REACH = 14;
const DOT_REACH_TOUCH = 22;

function Chevron({ back }: { back?: boolean }) {
  return (
    <svg className="rc-rail-icon" viewBox="0 0 16 16" aria-hidden="true" focusable="false">
      <path d={back ? 'M10 3 5 8l5 5' : 'M6 3l5 5-5 5'} fill="none" stroke="currentColor" strokeWidth="1.6" />
    </svg>
  );
}

/** The first two whole numbers of the server's count ("3 / 22" gives 3 and 22), or 1 and 1. */
function firstTwo(count: string): [number, number] {
  const nums = count.match(/\d+/g) ?? [];
  const n = Number(nums[0] ?? 1) || 1;
  const m = Number(nums[1] ?? n) || n;
  return [n, Math.max(n, m)];
}

/**
 * The chapters as one cell each, from their "id, label, start" rows (one string, so a scroll never re-renders). A
 * chapter begins on the track where the reader's reading line reaches it, `lead` px before its start.
 */
function chapterCells(key: string, max: number, lead: number): Cell[] {
  if (!key || !(max > 0)) return [];
  const rows = key.split('\n').map((r) => {
    const [id = '', label = '', start = '0'] = r.split('\t');
    return { id, label, start: Number(start) || 0 };
  });
  const at = (px: number) => Math.min(1, Math.max(0, (px - lead) / max));
  return rows.map((r, i) => ({
    id: r.id,
    label: r.label,
    a: i === 0 ? 0 : at(r.start),
    b: i === rows.length - 1 ? 1 : at(rows[i + 1]!.start),
  }));
}

export function Rail({ readout, count, onBack, onForward, controls, ground = 'paper' }: RailProps) {
  const { t } = useTranslation('c-rmh-capital');
  const cap = useRef<HTMLDivElement>(null);
  const back = useRef<HTMLButtonElement>(null);
  const fwd = useRef<HTMLButtonElement>(null);
  const track = useRef<HTMLDivElement>(null);
  const drag = useRef<{ id: number; x: number; moved: boolean } | null>(null);
  const [peek, setPeek] = useState(-1);
  const [box, setBox] = useState({ w: 0, rtl: false });
  useGlass(cap, 'control');
  useGlass(back, 'control');
  useGlass(fwd, 'control');

  const stop = useTapeState((s) => s.stop ?? 1);
  const stopCount = useTapeState((s) => s.stopCount ?? 0);
  const live = useTapeState((s) => s.readout ?? '');
  const max = useTapeState((s) => s.max);
  const lead = useTapeState((s) => s.map?.mark ?? s.viewport * 0.3);
  const chapterId = useTapeState((s) => s.chapter ?? '');
  const atEnd = useTapeState((s) => s.atEnd);
  const key = useTapeState((s) =>
    (s.chapters ?? []).length > 1 ? (s.chapters ?? []).map((c) => `${c.id}\t${c.label}\t${c.start}`).join('\n') : '',
  );
  const stopKey = useTapeState((s) => (s.map?.stops ?? []).map(Math.round).join(','));
  const journey = key !== '';

  // The track's width, measured, so the cells can be given their floors in px.
  useEffect(() => {
    const el = track.current;
    if (!el) return;
    const measure = () => setBox({ w: el.clientWidth, rtl: getComputedStyle(el).direction === 'rtl' });
    measure();
    if (typeof ResizeObserver === 'undefined') return;
    const ro = new ResizeObserver(measure);
    ro.observe(el);
    return () => ro.disconnect();
  }, []);

  const cells = useMemo(
    () => (journey ? chapterCells(key, max, lead) : cellsOfStops(stopKey ? stopKey.split(',').map(Number) : [], max)),
    [journey, key, stopKey, max, lead],
  );
  const laid = useMemo(
    () => (cells.length ? layoutCells(cells, box.w, journey ? CHAPTER_MIN : STOP_MIN) : []),
    [cells, box.w, journey],
  );
  const laidRef = useRef(laid);
  laidRef.current = laid;

  // The dot and the travelled part follow the tape's progress through the cells' map. Written straight onto the
  // track from the store, which useTape updates on every scroll: no React render, no frame loop.
  useEffect(() => {
    const el = track.current;
    if (!el) return;
    const put = (p: number) =>
      el.style.setProperty(
        '--rc-cap-x',
        laid.length ? `${xOfFraction(laid, p).toFixed(2)}px` : `${(p * 100).toFixed(3)}%`,
      );
    put(tapeStore.get().progress);
    return tapeStore.subscribe((s) => put(s.progress));
  }, [laid]);

  const chapter = atEnd ? '' : (cells.find((c) => c.id === chapterId)?.label ?? '');
  const measured = stopCount > 0;
  const [n0, m0] = firstTwo(count);
  const total = measured ? stopCount : m0;
  const now = Math.min(total, measured ? stop : n0);
  const said = live || readout;
  const same = chapter === '' || chapter === said;

  const sign = () => dirSign(track.current ? getComputedStyle(track.current).direction : 'ltr');
  /** Where along the track (from its inline start) a screen x falls. */
  const trackX = (clientX: number) => {
    const r = track.current!.getBoundingClientRect();
    return sign() > 0 ? clientX - r.left : r.right - clientX;
  };
  const dotX = () => {
    const r = track.current!.getBoundingClientRect();
    const p = tapeStore.get().progress;
    const x = laid.length ? xOfFraction(laid, p) : p * r.width;
    return sign() > 0 ? r.left + x : r.right - x;
  };
  /** The tape's position now, px from its start. */
  const nowAt = () => Math.abs(controls?.current?.position() ?? tapeStore.get().pos);
  const stopsNow = () => tapeStore.get().map?.stops ?? [];
  const settle = () => {
    const c = controls?.current;
    if (c) c.to(c.nearest(nowAt()));
  };

  const onPointerDown = (e: PointerEvent<HTMLDivElement>) => {
    const c = controls?.current;
    const s = tapeStore.get();
    if (e.button !== 0 || !c || !track.current || !(s.max > 0)) return;
    e.preventDefault();
    // Focus for the keys, but no ring: the ring is for the keyboard (chrome.css reads data-rc-pointer).
    e.currentTarget.setAttribute('data-rc-pointer', '');
    e.currentTarget.focus({ preventScroll: true });
    const onDot = Math.abs(e.clientX - dotX()) <= (e.pointerType === 'touch' ? DOT_REACH_TOUCH : DOT_REACH);
    if (!onDot) {
      // Any press, on the journey too, goes to the rest nearest the pressed place: a press inside a chapter can reach a
      // rest inside it (a ticket), and one near the end lands near the end.
      const at = fractionOfX(laid, trackX(e.clientX)) * s.max;
      c.to(c.nearest(at));
    }
    drag.current = { id: e.pointerId, x: e.clientX, moved: onDot };
    e.currentTarget.setPointerCapture(e.pointerId);
    e.currentTarget.setAttribute('data-rc-dragging', '');
  };

  const onPointerMove = (e: PointerEvent<HTMLDivElement>) => {
    const d = drag.current;
    if (!d) {
      // A mouse over the track previews the chapter under it.
      if (e.pointerType === 'mouse' && track.current && journey) {
        const i = cellAtX(laid, trackX(e.clientX));
        if (i !== peek) setPeek(i);
      }
      return;
    }
    const s = tapeStore.get();
    if (d.id !== e.pointerId || !(s.max > 0)) return;
    if (!d.moved && Math.abs(e.clientX - d.x) < DRAG_SLOP) return;
    d.moved = true;
    controls?.current?.to(fractionOfX(laid, trackX(e.clientX)) * s.max, true);
  };

  const onPointerEnd = (e: PointerEvent<HTMLDivElement>) => {
    const d = drag.current;
    if (!d || d.id !== e.pointerId) return;
    drag.current = null;
    e.currentTarget.removeAttribute('data-rc-dragging');
    if (e.currentTarget.hasPointerCapture(e.pointerId)) e.currentTarget.releasePointerCapture(e.pointerId);
    // A drag held the tape wherever the pointer was: it comes to rest on the nearest stop.
    if (d.moved) settle();
  };

  /** PageUp and PageDown: the previous or next chapter on the journey, three stops elsewhere. */
  const bigMove = (dir: 1 | -1) => {
    const c = controls?.current;
    if (!c) return;
    const s = tapeStore.get();
    const stops = stopsNow();
    if (journey && stops.length) {
      const list = s.chapters ?? [];
      const next = list[list.findIndex((ch) => ch.id === s.chapter) + dir];
      if (next) c.to(firstStopOf(stops, next.start, s.map?.mark ?? s.viewport * 0.3));
      else c.step(dir > 0 ? 'end' : 'start');
      return;
    }
    if (stops.length) c.to(bigStep(stops, nowAt(), dir));
    else c.step(dir > 0 ? 'next' : 'previous');
  };

  const onKeyDown = (e: KeyboardEvent<HTMLDivElement>) => {
    e.currentTarget.removeAttribute('data-rc-pointer');
    if (e.altKey || e.ctrlKey || e.metaKey || e.shiftKey) return;
    if (e.key === 'PageUp' || e.key === 'PageDown') {
      e.preventDefault();
      bigMove(e.key === 'PageDown' ? 1 : -1);
      return;
    }
    const move = sliderMove(e.key, sign());
    if (!move || move.kind === 'by') return;
    e.preventDefault();
    controls?.current?.step(move.kind);
  };

  const peeked = peek >= 0 ? laid[peek]?.label : undefined;

  /** One drawn row of cells: the muted line, or (with `ink`) the travelled part in the ink gradient. */
  const row = (ink: boolean) =>
    (laid.length ? laid : [null]).map((c, i) => {
      const style: CSSProperties = c
        ? { insetInlineStart: `${c.x.toFixed(2)}px`, inlineSize: `${c.w.toFixed(2)}px` }
        : { insetInlineStart: 0, inlineSize: '100%' };
      if (ink && c && box.w > 0) {
        // The one gradient runs the whole track: each cell shows its own stretch of it.
        const left = box.rtl ? box.w - c.x - c.w : c.x;
        style.backgroundSize = `${box.w}px 100%`;
        style.backgroundPosition = `${(-left).toFixed(2)}px 0`;
      }
      return <i key={c?.id || i} className="rc-cap-seg" data-hot={!ink && i === peek ? '' : undefined} style={style} />;
    });

  return (
    <div className="rc-rail" data-rc-ground={ground}>
      <div className="rc-rail-mark" data-rc-mark="" aria-hidden="true" />
      <div ref={cap} className="rc-cap rc-glass rc-glass--capsule">
        <button
          ref={back}
          type="button"
          className="rc-rail-btn rc-glass rc-glass--round"
          data-rc-back=""
          aria-disabled="true"
          aria-label={t('ax-chrome-rail-back', { defaultValue: 'Back' })}
          onClick={onBack}
        >
          <Chevron back />
        </button>
        <div
          className="rc-cap-mid"
          role="slider"
          tabIndex={0}
          aria-label={t('ax-chrome-rail-label', { defaultValue: 'Page position' })}
          aria-orientation="horizontal"
          aria-valuemin={1}
          aria-valuemax={measured ? total : undefined}
          aria-valuenow={measured ? now : undefined}
          aria-busy={measured ? undefined : true}
          aria-valuetext={
            measured
              ? t('ax-chrome-slider-text', {
                  defaultValue: '{{readout}}, {{n}} of {{m}}',
                  readout: said,
                  n: now,
                  m: total,
                })
              : said
          }
          onPointerDown={onPointerDown}
          onPointerMove={onPointerMove}
          onPointerUp={onPointerEnd}
          onPointerCancel={onPointerEnd}
          onPointerLeave={() => {
            if (!drag.current) setPeek(-1);
          }}
          onBlur={(e) => e.currentTarget.removeAttribute('data-rc-pointer')}
          onKeyDown={onKeyDown}
        >
          <span className="rc-cap-text rc-t-axis" aria-hidden="true" data-peeking={peeked ? '' : undefined}>
            <span className="rc-cap-chap" hidden={same}>
              {chapter}
            </span>
            <span className="rc-cap-read">
              <bdi data-rc-readout="">{readout}</bdi>
            </span>
          </span>
          <span className="rc-cap-peek rc-t-axis" aria-hidden="true" data-on={peeked ? '' : undefined}>
            <bdi>{peeked}</bdi>
          </span>
          <div ref={track} className="rc-cap-track" aria-hidden="true">
            <div className="rc-cap-line">{row(false)}</div>
            <div className="rc-cap-fill">{row(true)}</div>
            <i className="rc-cap-dot" />
          </div>
        </div>
        <button
          ref={fwd}
          type="button"
          className="rc-rail-btn rc-glass rc-glass--round"
          data-rc-forward=""
          aria-disabled="false"
          aria-label={t('ax-chrome-rail-forward', { defaultValue: 'Forward' })}
          onClick={onForward}
        >
          <Chevron />
        </button>
      </div>
      <span className="rc-visually-hidden" data-rc-count="" aria-hidden="true">
        {count}
      </span>
    </div>
  );
}
