/**
 * Runs the passages engine for an open PDF (PR3, F1). The worker starts on the reader's press, never before; pages are
 * read here with pdf.js and posted to it, so progress can say "Reading page n of N". The report is held in React
 * Query for the session (by paper id, or by name, size and date for a local file); nothing is stored in the browser.
 */
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { orFallback } from '@/lib/errors/settle';
import type { FromPassages, PageItem, PassageMode, PassageReport, QuoteAt, ToPassages } from '@/lib/rmh-research/passages';

/** What the PDF viewer lends its aside: the page count, a page's items, and a way to show a passage on its page. */
export interface ReaderApi {
  pages: number;
  readItems(n: number): Promise<PageItem[]>;
  show(at: QuoteAt & { text: string }): void;
  /** Close a phone's sheet and go to a page, marking nothing (the reader's highlights are painted already). */
  goTo(page: number): void;
}

/** At most this many pages are read, the same cap the engine applies. */
const MAX_PAGES = 400;

export type PassagesState =
  | { kind: 'idle' }
  | { kind: 'reading'; done: number; total: number }
  | { kind: 'ranking' }
  | { kind: 'ready'; report: PassageReport }
  | { kind: 'failed' };

export function usePassages(api: ReaderApi | null, key: string, mode: PassageMode) {
  const qc = useQueryClient();
  const queryKey = useMemo(() => ['rr', 'passages', mode, key] as const, [mode, key]);
  const held = useQuery<PassageReport | null>({
    queryKey,
    queryFn: () => null,
    enabled: false,
    staleTime: Infinity,
    gcTime: 30 * 60_000,
  }).data;
  const [run, setRun] = useState<PassagesState>({ kind: 'idle' });
  const worker = useRef<Worker | null>(null);
  const cancelled = useRef(false);

  const stop = useCallback(() => {
    cancelled.current = true;
    worker.current?.terminate();
    worker.current = null;
    setRun({ kind: 'idle' });
  }, []);

  useEffect(() => () => {
    cancelled.current = true;
    worker.current?.terminate();
  }, []);

  const start = useCallback(async () => {
    if (!api || !api.pages) return;
    cancelled.current = false;
    let w: Worker;
    try {
      w = new Worker(new URL('./passages.worker.ts', import.meta.url), { type: 'module', name: 'rr-passages' });
    } catch {
      setRun({ kind: 'failed' });
      return;
    }
    worker.current = w;
    w.onmessage = (e: MessageEvent<FromPassages>) => {
      const m = e.data;
      if (m.type === 'progress') setRun({ kind: 'ranking' });
      else if (m.type === 'done') {
        qc.setQueryData(queryKey, m.report);
        setRun({ kind: 'ready', report: m.report });
        w.terminate();
        worker.current = null;
      } else {
        setRun({ kind: 'failed' });
        w.terminate();
        worker.current = null;
      }
    };
    w.onerror = () => {
      setRun({ kind: 'failed' });
      w.terminate();
      worker.current = null;
    };
    const total = Math.min(api.pages, MAX_PAGES);
    const post = (m: ToPassages) => w.postMessage(m);
    post({ type: 'start', mode, pages: total });
    for (let n = 1; n <= total; n++) {
      if (cancelled.current) return;
      setRun({ kind: 'reading', done: n, total });
      // a page whose text cannot be read counts as a page with none (and is reported); the rest are still read
      const items = await orFallback(api.readItems(n), [] as PageItem[], { source: 'rmh-research:passages-page' });
      if (cancelled.current) return;
      post({ type: 'page', n, items });
    }
    post({ type: 'end' });
  }, [api, mode, queryKey, qc]);

  const state: PassagesState = held && run.kind !== 'reading' && run.kind !== 'ranking' ? { kind: 'ready', report: held } : run;
  return { state, start, stop };
}
