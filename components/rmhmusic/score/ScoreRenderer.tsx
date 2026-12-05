/**
 * ScoreRenderer — a member's score as notation: the staff, the tab, or both (`doc.meta.display`),
 * broken into systems for the width it is given or, without one, the width of its box.
 *
 * VexFlow draws the notation as SVG once its chunk has loaded (client only). The cursor and the highlight are
 * plain absolutely-positioned elements over it, placed from the same event boxes the notation was drawn
 * to (`layoutScore`), so they cost no redraw when the cursor moves. (Picking an event by tap comes with
 * the editor, with its keyboard navigation: `eventAt` in the layout does the hit test.) The SVG is decoration for assistive technology; `label` names the score as a whole.
 */
import { useLayoutEffect, useMemo, useRef, useState } from 'react';
import { cursorRect, layoutScore } from '@/lib/rmhmusic/score/layout';
import type { ScoreDoc } from '@/lib/rmhmusic/score/schema';

export interface ScoreCursor {
  measure: number;
  event: number;
}

export function ScoreRenderer({
  doc,
  width,
  cursor,
  label,
}: {
  doc: ScoreDoc;
  /** Pixels; omitted, the box's own width (kept up to date as it resizes). */
  width?: number;
  cursor?: ScoreCursor | null;
  label: string;
}) {
  const box = useRef<HTMLDivElement>(null);
  const svg = useRef<HTMLDivElement>(null);
  const [measured, setMeasured] = useState(0);
  const w = width ?? measured;

  useLayoutEffect(() => {
    if (width !== undefined) return;
    const el = box.current;
    if (!el) return;
    setMeasured(el.clientWidth);
    const ro = new ResizeObserver(() => setMeasured(el.clientWidth));
    ro.observe(el);
    return () => ro.disconnect();
  }, [width]);

  const layout = useMemo(() => (w > 0 ? layoutScore(doc, w) : null), [doc, w]);

  useLayoutEffect(() => {
    const el = svg.current;
    if (!el || !layout) return;
    // VexFlow and its fonts are large: fetched when a score is first drawn, not with the page. The box
    // already has the layout's height, so nothing moves when the notation arrives. The fonts are awaited first:
    // VexFlow measures with fallback glyph metrics, for good, if it draws before they load.
    let live = true;
    void import('./draw').then(async (m) => {
      await m.scoreFontsReady();
      if (live) m.drawScore(el, doc, layout);
    });
    return () => {
      live = false;
    };
  }, [doc, layout]);

  const at = cursor && layout ? cursorRect(layout, doc, cursor) : null;

  return (
    <div
      ref={box}
      role="img"
      aria-label={label}
      className="relative w-full overflow-hidden"
      style={{ height: layout?.height ?? 0 }}
      dir="ltr"
    >
      <div ref={svg} aria-hidden="true" className="rmm-score-svg" />
      {at && (
        <div
          aria-hidden="true"
          className={`pointer-events-none absolute ${at.caret ? 'bg-app-accent' : 'rounded-app-sm bg-app-accent/20'}`}
          style={{ left: at.x, top: at.y, width: at.w, height: at.h }}
        />
      )}
    </div>
  );
}
