/**
 * PlotReticle: the hairline, the ring and the readout that read the model's points off the plot (spec
 * docs/superpowers/specs/2026-12-09-rmhcalculator-redesign.md section 5.4; Marble Imaging's pointer bracket and leader
 * lines, The Exponential Edition's tooltip flip, components/rmhcalculator/REFERENCES.md).
 *
 * An overlay above the plot's SVG, so moving it never repaints the curves. `GraphPlot` drives it through the handle:
 * it writes transforms straight to these elements in its `pointermove` and `keydown` handlers (pointer events are
 * frame-aligned, so there is no `requestAnimationFrame` and no React render per move). The readout is joined to the
 * ring by a leader and is at most 268px wide. It goes after the ring, or before it when it does not fit there, and on
 * a plot too narrow for either (a phone) it sits above the ring, or below it near the top, held inside the plot. Its
 * size is measured only when its words change.
 *
 * It reads only points the model returned: `GraphPlot` passes the nearest one, nothing is interpolated. The overlay is
 * `aria-hidden`; the plot's own polite status says the same reading for a keyboard or screen reader.
 */
import { useImperativeHandle, useRef, type Ref } from 'react';
import { clamp } from '@/lib/core/math';

/** The gap between the ring's centre and the readout, which the leader crosses. */
const READOUT_OFFSET = 14;

export interface ReticleAt {
  /** The hairline's x: the pointer's x, or the point's own under the keyboard. */
  hairX: number;
  /** The ring: the returned point, in the plot's pixels. */
  px: number;
  py: number;
  /** The reading, already translated. */
  text: string;
  /** The series (1 to 4), for the ring's pen. */
  pen: number;
  /** The plot area's size, which the readout stays inside. */
  areaW: number;
  areaH: number;
}

/** The readout's distance from the plot area's edges. */
const EDGE = 2;

export interface ReticleHandle {
  show: (at: ReticleAt) => void;
  hide: () => void;
}

export function PlotReticle({
  ref,
  top,
  height,
}: {
  ref: Ref<ReticleHandle>;
  /** The plot rectangle's top and height, which the hairline spans. */
  top: number;
  height: number;
}) {
  const rootRef = useRef<HTMLDivElement>(null);
  const hairRef = useRef<HTMLSpanElement>(null);
  const ringRef = useRef<HTMLSpanElement>(null);
  const readRef = useRef<HTMLSpanElement>(null);
  const textRef = useRef<HTMLSpanElement>(null);
  const box = useRef({ w: 0, h: 0 });

  useImperativeHandle(
    ref,
    () => ({
      show(at) {
        const root = rootRef.current;
        const hair = hairRef.current;
        const ring = ringRef.current;
        const read = readRef.current;
        const text = textRef.current;
        if (!root || !hair || !ring || !read || !text) return;
        hair.style.transform = `translateX(${at.hairX.toFixed(1)}px)`;
        ring.style.transform = `translate(${at.px.toFixed(1)}px, ${at.py.toFixed(1)}px)`;
        ring.dataset.pen = String(at.pen);
        if (text.textContent !== at.text) {
          text.textContent = at.text;
          box.current = { w: read.offsetWidth, h: read.offsetHeight };
        }
        const { w: rw, h: rh } = box.current;
        const after = at.px + READOUT_OFFSET;
        const before = at.px - READOUT_OFFSET - rw;
        let place: 'after' | 'before' | 'above' | 'below';
        let x: number;
        let y: number;
        if (after + rw <= at.areaW - EDGE || before >= EDGE) {
          place = after + rw <= at.areaW - EDGE ? 'after' : 'before';
          x = place === 'after' ? after : before;
          y = clamp(at.py - rh / 2, EDGE, Math.max(EDGE, at.areaH - rh - EDGE));
        } else {
          // Neither side fits: over the ring (under it near the top), as far along as the plot allows.
          const over = at.py - READOUT_OFFSET - rh;
          place = over >= EDGE ? 'above' : 'below';
          x = clamp(at.px - rw / 2, EDGE, Math.max(EDGE, at.areaW - rw - EDGE));
          y = over >= EDGE ? over : at.py + READOUT_OFFSET;
        }
        read.style.transform = `translate(${x.toFixed(1)}px, ${y.toFixed(1)}px)`;
        read.dataset.place = place;
        // The leader meets the ring: at its height beside it (even when the readout is held inside the plot's top or
        // bottom edge), or at its x over or under it.
        read.style.setProperty('--lead', `${(at.py - (y + rh / 2)).toFixed(1)}px`);
        read.style.setProperty('--lead-x', `${(at.px - x).toFixed(1)}px`);
        root.dataset.shown = '';
      },
      hide() {
        const root = rootRef.current;
        if (root) delete root.dataset.shown;
      },
    }),
    [],
  );

  return (
    <div ref={rootRef} className="rmhcalc-reticle" dir="ltr" aria-hidden="true">
      <span ref={hairRef} className="rmhcalc-reticle__hair" style={{ insetBlockStart: top, blockSize: height }} />
      <span ref={ringRef} className="rmhcalc-reticle__ring" />
      <span ref={readRef} className="rmhcalc-reticle__readout">
        <span className="rmhcalc-reticle__leader" />
        <span ref={textRef} className="rmhcalc-reticle__text rmhcalc-t-data" dir="auto" />
      </span>
    </div>
  );
}
