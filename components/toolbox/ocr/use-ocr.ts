import { useCallback, useEffect, useRef, useState } from 'react';
import { reportClientError } from '@/lib/client-errors';
import { NOTHING_READ, addPage, type OcrModel, type Reading } from '@/lib/toolbox/ocr';
import { OcrError, closeReader, openPages, readPage, type OcrFailure, type OcrStage, type Pages } from './read-picture';

export interface OcrItem extends Reading {
  id: string;
  file: File;
  status: 'waiting' | 'reading' | 'done' | 'failed' | 'stopped';
  stage?: OcrStage | undefined;
  /** A PDF's first page, small. */
  preview?: Blob | undefined;
  /** What it was last read with. */
  readWith?: OcrModel;
  error?: OcrFailure | undefined;
}

let nextId = 1;

/** Whether reading `item` with `model` goes on after the pages it has. */
export const canGoOn = (item: OcrItem, model: OcrModel): boolean => item.readWith === model && item.pagesRead > 0 && item.pagesRead < item.pages;

/** The pictures and PDFs on the page, read one after another with `model` as it is when each one's turn comes. */
export function useOcr(model: OcrModel) {
  const [items, setItems] = useState<readonly OcrItem[]>([]);
  const latest = useRef<readonly OcrItem[]>(items);
  const wanted = useRef(model);
  useEffect(() => {
    wanted.current = model;
  });
  const running = useRef<{ id: string; stop: AbortController } | null>(null);

  const commit = useCallback((next: readonly OcrItem[]) => {
    latest.current = next;
    setItems(next);
  }, []);
  const patch = useCallback((id: string, change: Partial<OcrItem>) => commit(latest.current.map((i) => (i.id === id ? { ...i, ...change } : i))), [commit]);

  const pump = useCallback(async () => {
    if (running.current) return;
    for (;;) {
      const item = latest.current.find((i) => i.status === 'waiting');
      if (!item) return;
      const { id } = item;
      const stop = new AbortController();
      running.current = { id, stop };
      const readWith = wanted.current;
      // A file stopped part way goes on from there, unless another model reads it now.
      const from = canGoOn(item, readWith) ? item.pagesRead : 0;
      patch(id, { status: 'reading', stage: undefined, error: undefined, readWith, ...(from === 0 && NOTHING_READ) });
      let pages: Pages | undefined;
      try {
        pages = await openPages(item.file);
        patch(id, { pages: pages.count });
        for (let n = from + 1; n <= pages.count; n++) {
          if (stop.signal.aborted) throw new OcrError('cancelled');
          const pixels = await pages.pixels(n, stop.signal);
          if (!pixels && pages.count === 1) throw new OcrError('unreadable');
          patch(id, { preview: pages.preview() ?? undefined });
          const page = pixels && (await readPage(pixels, readWith, (stage) => patch(id, { stage }), stop.signal));
          const now = latest.current.find((i) => i.id === id);
          // The text may have been edited since the last page, so the page goes after what is there now.
          if (now) patch(id, { ...addPage(now, page), stage: { progress: 0 } });
        }
        patch(id, { status: 'done' });
      } catch (e) {
        const reason = e instanceof OcrError ? e.reason : 'start';
        if (reason === 'cancelled') patch(id, { status: 'stopped' });
        else {
          patch(id, { status: 'failed', error: reason });
          if (reason === 'start' || reason === 'memory') reportClientError(e, { source: 'toolbox:ocr' });
        }
      } finally {
        pages?.close();
        running.current = null;
      }
    }
  }, [patch]);

  const add = useCallback(
    (files: readonly File[]) => {
      commit([...latest.current, ...files.map((file): OcrItem => ({ id: `o${nextId++}`, file, status: 'waiting', ...NOTHING_READ }))]);
      void pump();
    },
    [commit, pump],
  );
  /** Read again with the model chosen now, or go on with a file stopped part way. */
  const again = useCallback(
    (ids: readonly string[]) => {
      commit(latest.current.map((i) => (ids.includes(i.id) && i.status !== 'reading' ? { ...i, status: 'waiting' } : i)));
      void pump();
    },
    [commit, pump],
  );
  const stop = useCallback(() => {
    commit(latest.current.map((i) => (i.status === 'waiting' ? { ...i, status: 'stopped' } : i)));
    running.current?.stop.abort();
  }, [commit]);
  const remove = useCallback(
    (id: string) => {
      if (running.current?.id === id) running.current.stop.abort();
      commit(latest.current.filter((i) => i.id !== id));
    },
    [commit],
  );
  const edit = useCallback((id: string, text: string) => patch(id, { text }), [patch]);

  useEffect(
    () => () => {
      latest.current = [];
      running.current?.stop.abort();
      closeReader();
    },
    [],
  );

  return { items, add, again, stop, remove, edit };
}
