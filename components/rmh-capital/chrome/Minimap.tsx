/**
 * The rail's minimap: the whole tape to scale in one thin line, and a glass window over the part on screen.
 *
 * - One block per panel, filled with the ground it shows (paper, tint, deep), so a reader sees where the deep Deals
 *   chapter or the end panel lies before reaching it. A stack is drawn taller (it holds a vertical run), an axis
 *   break as a gap with its two slashes. A tick under the line for every stop, where the marker stands on arrival.
 *   On the journey, each chapter's start is marked and named.
 * - The window is where the screen is; its orange line is the marker. Drag it, or press anywhere on the line to
 *   bring the window there: the tape moves through the engine (`controls.to`), and the window follows the tape (it
 *   is drawn from `tapeStore`, never from the pointer), so the two never disagree.
 * - For assistive tech the window is the page's slider: `aria-valuenow` is the stop, `aria-valuetext` what the rail
 *   reads there. The arrows step a stop (forward is right, or left under RTL; up is forward), Home and End go to the
 *   ends. PageUp and PageDown keep the tape's own meaning.
 *
 * Built from the engine's measurements (`tapeStore.map`, re-measured with every resize and run change), so it is
 * empty in server HTML and drawn after hydration. Hidden under 480px wide, where the count says enough.
 */
import { useEffect, useRef } from 'react';
import type { KeyboardEvent, PointerEvent, RefObject } from 'react';
import { useTranslation } from 'react-i18next';
import { useGlass } from '../glass/useGlass';
import { dirSign, mapFractionAt, mapWindow, posFromMap, sliderMove } from '../tape/tape-math';
import { tapeStore, useTapeState } from '../tape/store';
import type { TapeState } from '../tape/store';
import type { TapeControls } from '../tape/useTape';

const pct = (v: number) => `${(v * 100).toFixed(3)}%`;

/** Where the window stands for this state: start and size as fractions of the map. */
function windowOf(s: TapeState): { start: number; size: number } {
  return mapWindow(s.pos, s.viewport || s.map?.viewport || 0, s.map?.length ?? 0);
}

export function Minimap({ controls }: { controls: RefObject<TapeControls | null> }) {
  const { t } = useTranslation('c-rmh-capital');
  const map = useTapeState((s) => s.map);
  const chapters = useTapeState((s) => s.chapters);
  const line = useRef<HTMLDivElement>(null);
  const win = useRef<HTMLDivElement>(null);
  const drag = useRef<{ grab: number; id: number } | null>(null);
  useGlass(win, 'chip');

  // The window and the slider's values follow the tape: written on every tape update, nothing re-renders.
  useEffect(() => {
    const el = win.current;
    if (!el) return;
    let x = '';
    let w = '';
    let now = '';
    let text = '';
    const paint = (s: TapeState) => {
      if (!s.map) return;
      const { start, size } = windowOf(s);
      const nx = start.toFixed(5);
      const nw = size.toFixed(5);
      if (nx !== x) el.style.setProperty('--mm-x', (x = nx));
      if (nw !== w) el.style.setProperty('--mm-w', (w = nw));
      const n = String(s.stop ?? 1);
      if (n !== now) el.setAttribute('aria-valuenow', (now = n));
      const v = s.readout ?? '';
      if (v && v !== text) el.setAttribute('aria-valuetext', (text = v));
    };
    paint(tapeStore.get());
    return tapeStore.subscribe(paint);
  }, [map]);

  const sign = () => dirSign(line.current ? getComputedStyle(line.current).direction : 'ltr');

  const fractionAt = (e: PointerEvent<HTMLElement>) => {
    const r = line.current!.getBoundingClientRect();
    return mapFractionAt(e.clientX, r.left, r.width, sign());
  };

  const onPointerDown = (e: PointerEvent<HTMLDivElement>) => {
    const s = tapeStore.get();
    const c = controls.current;
    if (e.button !== 0 || !c || !s.map || !line.current) return;
    e.preventDefault();
    const f = fractionAt(e);
    const { start, size } = windowOf(s);
    const inside = f >= start && f <= start + size;
    // Taken inside the window: it moves with the pointer from where it was taken. Pressed beside it: the window
    // comes to the pointer (eased), then follows it.
    const grab = inside ? f - start : size / 2;
    if (!inside) c.to(posFromMap(f, grab, s.map.length, s.max));
    drag.current = { grab, id: e.pointerId };
    e.currentTarget.setPointerCapture(e.pointerId);
    e.currentTarget.setAttribute('data-rc-dragging', '');
    win.current?.focus({ preventScroll: true });
  };

  const onPointerMove = (e: PointerEvent<HTMLDivElement>) => {
    const d = drag.current;
    const s = tapeStore.get();
    if (!d || d.id !== e.pointerId || !s.map) return;
    controls.current?.to(posFromMap(fractionAt(e), d.grab, s.map.length, s.max), true);
  };

  const onPointerEnd = (e: PointerEvent<HTMLDivElement>) => {
    if (!drag.current || drag.current.id !== e.pointerId) return;
    drag.current = null;
    e.currentTarget.removeAttribute('data-rc-dragging');
    if (e.currentTarget.hasPointerCapture(e.pointerId)) e.currentTarget.releasePointerCapture(e.pointerId);
  };

  const onKeyDown = (e: KeyboardEvent<HTMLDivElement>) => {
    if (e.altKey || e.ctrlKey || e.metaKey) return;
    const move = sliderMove(e.key, sign());
    if (!move || move.kind === 'by') return;
    e.preventDefault();
    controls.current?.step(move.kind);
  };

  const length = map?.length ?? 0;
  const at = (px: number) => (length > 0 ? px / length : 0);

  return (
    <div className="rc-mm" data-rc-minimap="" data-ready={map ? '' : undefined}>
      <div
        ref={line}
        className="rc-mm-line"
        onPointerDown={onPointerDown}
        onPointerMove={onPointerMove}
        onPointerUp={onPointerEnd}
        onPointerCancel={onPointerEnd}
      >
        {map ? (
          <>
            {chapters && chapters.length > 1 ? (
              <ol className="rc-mm-chapters" aria-hidden="true">
                {chapters.map((c) => (
                  <li
                    key={c.id}
                    className="rc-mm-chapter rc-t-axis"
                    style={{ insetInlineStart: pct(at(c.start)), inlineSize: pct(at(c.end - c.start)) }}
                  >
                    {c.label}
                  </li>
                ))}
              </ol>
            ) : null}
            <div className="rc-mm-blocks" aria-hidden="true">
              {map.blocks.map((b, i) => (
                <i
                  key={i}
                  className={`rc-mm-block rc-mm-block--${b.kind}`}
                  data-tone={b.tone}
                  style={{ insetInlineStart: pct(at(b.start)), inlineSize: pct(at(b.width)) }}
                />
              ))}
            </div>
            <div className="rc-mm-stops" aria-hidden="true">
              {map.stops.map((s, i) => (
                <i key={i} style={{ insetInlineStart: pct(at(s + map.mark)) }} />
              ))}
            </div>
          </>
        ) : null}
        <div
          ref={win}
          className="rc-mm-win rc-glass"
          role="slider"
          tabIndex={map ? 0 : -1}
          aria-label={t('ax-chrome-map-label', { defaultValue: 'Page map' })}
          aria-orientation="horizontal"
          aria-valuemin={1}
          aria-valuemax={Math.max(1, map?.stops.length ?? 1)}
          aria-valuenow={1}
          aria-hidden={map ? undefined : true}
          style={map ? { ['--mm-mark' as string]: pct(map.viewport > 0 ? map.mark / map.viewport : 0.3) } : undefined}
          onKeyDown={onKeyDown}
        >
          <i className="rc-mm-mark" aria-hidden="true" />
        </div>
      </div>
    </div>
  );
}
