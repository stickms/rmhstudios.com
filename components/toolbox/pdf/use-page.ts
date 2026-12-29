import { useEffect, useRef, useState } from 'react';
import { orFallback } from '@/lib/errors/settle';
import type { EditedPage } from '@/lib/toolbox/pdf/edits';
import type { PageFacts } from './facts';
import type { Pdf } from './use-pdf';

/** What a page's file says of it, read when it first comes near the window. */
export function useFacts({ session }: Pdf, page: EditedPage, near: boolean): PageFacts | null {
  const [facts, setFacts] = useState<PageFacts | null>(null);
  useEffect(() => {
    if (!near || !session || facts) return;
    let live = true;
    void orFallback(session.facts(page.source, page.index), null, { source: 'pdf-editor' }).then((f) => live && setFacts(f));
    return () => void (live = false);
  }, [near, session, facts, page.source, page.index]);
  return facts;
}

/** The page drawn without what was taken off it, into `host`, while it is near the window. */
export function useDrawnPage(pdf: Pdf, page: EditedPage, scale: number, near: boolean) {
  const { session } = pdf;
  const [failed, setFailed] = useState(false);
  const host = useRef<HTMLDivElement>(null);
  /** The key it was drawn for, and what had been taken off it by then. */
  const [drawn, setDrawn] = useState<{ key: string; items: ReadonlySet<string> } | null>(null);
  const items = pdf.visible(page);
  const taking = items.filter((i) => i.kind === 'erase' || (i.kind === 'text' && i.replaces));
  const key = taking.length ? JSON.stringify(taking.map((i) => (i.kind === 'erase' ? [i.x, i.y, i.width, i.height, i.angle, i.black] : i.id))) : '';
  const latest = useRef({ taking, page });
  latest.current = { taking, page };

  const pixels = Math.min(4, scale * Math.min(3, typeof devicePixelRatio === 'number' ? devicePixelRatio : 1));
  const shown = useRef(false);
  shown.current = drawn !== null;
  useEffect(() => {
    if (!near || !session) {
      host.current?.replaceChildren();
      setDrawn(null);
      return;
    }
    const abort = new AbortController();
    // Changes come in runs, as a box is dragged. The first drawing does not wait.
    const timer = setTimeout(
      async () => {
        const wanted = latest.current.taking;
        try {
          const canvas = await session.background(latest.current.page, wanted, key, pixels, abort.signal);
          if (abort.signal.aborted) return;
          canvas.className = 'block size-full';
          host.current?.replaceChildren(canvas);
          setDrawn({ key, items: new Set(wanted.map((i) => i.id)) });
        } catch {
          if (!abort.signal.aborted) setFailed(true);
        }
      },
      shown.current && key ? 120 : 0,
    );
    return () => {
      clearTimeout(timer);
      abort.abort();
    };
  }, [near, session, page.id, key, pixels]);

  return { failed, host, drawn, key, items };
}

/** Whether an element is on the screen or within a screen of it. */
export function useNear(element: React.RefObject<HTMLElement | null>): boolean {
  const [near, setNear] = useState(false);
  useEffect(() => {
    const io = new IntersectionObserver(([entry]) => setNear(entry!.isIntersecting), { rootMargin: '800px 0px' });
    io.observe(element.current!);
    return () => io.disconnect();
  }, [element]);
  return near;
}
