/**
 * The box the live game plays in: a screen of the chosen shape, centred in the pane. A HUD is laid out for a
 * screen, not for a narrow pane, so the game runs at 540 lines or more and the box is scaled to fit.
 */

import { useLayoutEffect, useRef, useState, type ReactNode, type Ref } from 'react';

/** The fewest lines the game is laid out at (fewer, and its fixed-size buttons crowd the HUD). */
const MIN_LINES = 540;

export type StageAspect = 'fill' | '16:9' | '16:10' | '4:3' | '21:9';
const RATIO: Readonly<Record<Exclude<StageAspect, 'fill'>, number>> = { '16:9': 16 / 9, '16:10': 1.6, '4:3': 4 / 3, '21:9': 64 / 27 };
export const STAGE_ASPECTS = Object.keys(RATIO) as Exclude<StageAspect, 'fill'>[];

export default function LiveStage({
  aspect,
  boxRef,
  children,
}: {
  aspect: StageAspect;
  boxRef?: Ref<HTMLDivElement>;
  children: ReactNode;
}) {
  const pane = useRef<HTMLDivElement>(null);
  const [size, setSize] = useState<{ w: number; h: number } | null>(null);
  useLayoutEffect(() => {
    const el = pane.current;
    if (!el) return undefined;
    const measure = () => setSize({ w: el.clientWidth, h: el.clientHeight });
    measure();
    const ro = new ResizeObserver(measure);
    ro.observe(el);
    return () => ro.disconnect();
  }, []);

  let w = size?.w ?? 0;
  let h = size?.h ?? 0;
  const r = aspect === 'fill' ? w / Math.max(1, h) : RATIO[aspect];
  if (aspect !== 'fill' && w / Math.max(1, h) > r) w = Math.floor(h * r);
  // TF2 has no upright screen: narrower than 4:3, a HUD's menus run off both sides.
  else h = Math.min(h, Math.floor(w / Math.max(r, RATIO['4:3'])));
  // Real screens are a multiple of 8 lines tall, where TF2's rounding leaves no seam between a HUD's bands
  // (420 + 60 of 480 units); at 698 lines the game too would show a line of the background under the footer.
  if (aspect !== 'fill' && h >= 480) {
    const lines = h - (h % 8);
    w = Math.floor((w * lines) / h);
    h = lines;
  }
  // A phone's finger needs the buttons at their real size.
  const k = aspect === 'fill' || h < 1 ? 1 : Math.min(1, h / MIN_LINES);
  return (
    <div ref={pane} className="relative min-h-0 flex-1 overflow-hidden bg-black" dir="ltr">
      {w > 1 && h > 1 && size ? (
        <div
          ref={boxRef}
          data-testid="live-stage"
          className="absolute overflow-hidden outline-none"
          tabIndex={-1}
          style={{
            width: Math.round(w / k),
            height: Math.round(h / k),
            left: Math.round((size.w - w) / 2),
            top: Math.round((size.h - h) / 2),
            transform: k < 1 ? `scale(${k})` : undefined,
            transformOrigin: '0 0',
          }}
        >
          {children}
        </div>
      ) : null}
    </div>
  );
}
