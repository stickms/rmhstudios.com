/**
 * The deal toy, flat: the same acrylic block seen face on, in the DOM. It is what phones, coarse pointers, reduced
 * motion, Still, no-WebGL and low-end devices see, and what shows before the 3D block has drawn. It sits exactly
 * where the block's face is drawn (`faceInsets`), with the same layout as the engraving (`faceLayout`, measured
 * here by an estimate, since the server has no fonts to measure).
 */
import { useLayoutEffect, useRef } from 'react';
import type { CSSProperties } from 'react';
import { BLOCK, FACE_H, FIGURE, TYPE, faceInsets, faceLayout } from './tombstone-math';
import type { FaceText, Measure } from './tombstone-math';
import { motionStill } from '@/lib/appearance/prefs';

export interface TombstoneStillProps extends FaceText {
  tone?: 'paper' | 'deep';
  /** The date as ISO 8601, for `<time dateTime>`. */
  iso?: string;
  /** Hide the card's text from assistive tech when the page already says it beside the toy. */
  decorative?: boolean;
}

const INSETS = faceInsets();

/** Mona Sans's advance, roughly: capitals wider, spaces narrow. Only for sizing the still. `wide` is the figure width. */
export const estimateMeasure: Measure = (text, size, weight, wide) => {
  let em = 0;
  for (const ch of text) {
    if (ch === ' ') em += 0.26;
    else if (/[0-9$]/.test(ch)) em += 0.66;
    else if (/[A-Z]/.test(ch)) em += 0.66;
    else if (/[il.,'’:;|!]/.test(ch)) em += 0.27;
    else if (/[mwMW]/.test(ch)) em += 0.84;
    else em += 0.55;
  }
  // The figure width is 112.5% of the text width, tracked at -0.03em.
  const k = wide ? 1.125 : 1;
  return (em * k + (wide ? FIGURE.tracking * [...text].length : 0)) * size * (weight >= 600 ? 1.04 : 1);
};

const r2 = (n: number) => Math.round(n * 100) / 100;

/**
 * The deal's dot runs from $1 to its place the first time the card comes into view. The card is armed (the dot
 * parked at $1) before the client's first paint, and only when motion is allowed: without JS, under reduced
 * motion and under Still the dot simply stands at its place.
 */
function useArrival() {
  const ref = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    const el = ref.current;
    if (!el || typeof IntersectionObserver === 'undefined' || typeof window.matchMedia !== 'function') return;
    if (motionStill()) return;
    if (document.documentElement.dataset.jellyMotion === 'still') return;
    el.setAttribute('data-rc-armed', '');
    // The observer reports after the parked position has painted, so the release always transitions.
    const io = new IntersectionObserver(
      (entries) => {
        if (!entries.some((e) => e.isIntersecting)) return;
        el.setAttribute('data-rc-shown', '');
        io.disconnect();
      },
      { threshold: 0.35 },
    );
    io.observe(el);
    return () => io.disconnect();
  }, []);
  return ref;
}

export function TombstoneStill({
  tone = 'paper',
  iso,
  decorative = false,
  title,
  amount,
  unit,
  what,
  firm,
  role,
  date,
  scale,
}: TombstoneStillProps) {
  const ref = useArrival();
  const layout = faceLayout({ title, amount, unit, what, firm, role, date, scale }, estimateMeasure);
  const size = (kind: string) => layout.runs.find((r) => r.kind === kind)?.size ?? TYPE.line;
  const amountRun = layout.runs.find((r) => r.kind === 'amount');
  const unitRun = layout.runs.find((r) => r.kind === 'unit');
  const unitBeside = Boolean(amountRun && unitRun && unitRun.y === amountRun.y);
  const style = {
    '--rc-tomb-l': `${INSETS.left}%`,
    '--rc-tomb-t': `${INSETS.top}%`,
    '--rc-tomb-r': `${INSETS.right}%`,
    '--rc-tomb-b': `${INSETS.bottom}%`,
    '--rc-tomb-cx': `${r2((BLOCK.chamfer / BLOCK.w) * 100)}%`,
    '--rc-tomb-cy': `${r2((BLOCK.chamfer / BLOCK.h) * 100)}%`,
    '--rc-tomb-face-h': r2(FACE_H),
    '--rc-tomb-title': r2(size('title')),
    '--rc-tomb-amount': r2(size('amount')),
    '--rc-tomb-what': r2(size('what')),
    '--rc-tomb-unit': r2(size('unit')),
    '--rc-tomb-k': layout.shrink,
    '--rc-tomb-line': r2(Math.min(size('firm'), size('role'), size('date'))),
  } as CSSProperties;

  return (
    <div ref={ref} className="rc-tomb-still" data-tone={tone} style={style} aria-hidden={decorative || undefined}>
      <span className="rc-tomb-shadow" aria-hidden="true" />
      <div className="rc-tomb-card">
        <div className="rc-tomb-face">
          <div className="rc-tomb-in">
            <svg className="rc-tomb-mark" viewBox="0 0 100 100" aria-hidden="true" focusable="false">
              <path
                className="rc-tomb-mark-ring"
                d="M50 4 90 27v46L50 96 10 73V27Zm0 20L27.5 37v26L50 76l22.5-13V37Z"
                fillRule="evenodd"
              />
              <circle className="rc-tomb-mark-dot" cx="50" cy="50" r="7" />
            </svg>
            <p className="rc-tomb-title">{title}</p>
            <p className="rc-tomb-amount" data-beside={unitBeside ? '' : undefined}>
              <bdi>
                <span className="rc-tomb-n">{amount}</span>
                {unit ? (
                  <>
                    {' '}
                    <span className="rc-tomb-unit">{unit}</span>
                  </>
                ) : null}
              </bdi>
            </p>
            {what ? <p className="rc-tomb-what">{what}</p> : null}
            <div className="rc-tomb-foot">
              {firm ? <p className="rc-tomb-firm">{firm}</p> : null}
              <p className="rc-tomb-role">{role}</p>
              <p className="rc-tomb-date">{iso ? <time dateTime={iso}>{date}</time> : date}</p>
              {scale ? (
                <div className="rc-tomb-scale">
                  <span className="rc-tomb-scale-axis" aria-hidden="true">
                    {Array.from({ length: 14 }, (_, k) => (
                      <span
                        key={k}
                        className="rc-tomb-scale-tick"
                        data-major={k % 3 === 0 ? '' : undefined}
                        style={{ '--p': `${r2((k / 13) * 100)}%` } as CSSProperties}
                      />
                    ))}
                    <span
                      className="rc-tomb-scale-dot"
                      style={{ '--p': `${r2(Math.max(0, Math.min(1, scale.position)) * 100)}%` } as CSSProperties}
                    />
                  </span>
                  <span className="rc-tomb-scale-ends">
                    <span>{scale.from}</span>
                    <span>{scale.to}</span>
                  </span>
                </div>
              ) : null}
            </div>
          </div>
        </div>
      </div>
    </div>
  );
}
