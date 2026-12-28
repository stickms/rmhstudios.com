import { useCallback, useEffect, useRef, useState } from 'react';
import { reportClientError } from '@/lib/client-errors';
import type { OcrModel } from '@/lib/toolbox/ocr';
import { OcrError, closeReader, readPicture, type OcrFailure, type OcrStage } from './read-picture';

export interface OcrItem {
  id: string;
  file: File;
  status: 'waiting' | 'reading' | 'done' | 'failed' | 'stopped';
  stage?: OcrStage | undefined;
  /** As read, then as edited. */
  text: string;
  confidence: number;
  /** What it was last read with. */
  readWith?: OcrModel;
  error?: OcrFailure;
}

let nextId = 1;

/** The pictures on the page, read one after another with `model` as it is when each one's turn comes. */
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
      patch(id, { status: 'reading', stage: undefined, error: undefined });
      try {
        const { text, confidence } = await readPicture(item.file, readWith, (stage) => patch(id, { stage }), stop.signal);
        patch(id, { status: 'done', text, confidence, readWith });
      } catch (e) {
        const reason = e instanceof OcrError ? e.reason : 'start';
        if (reason === 'cancelled') patch(id, { status: 'stopped' });
        else {
          patch(id, { status: 'failed', error: reason });
          if (reason === 'start' || reason === 'memory') reportClientError(e, { source: 'toolbox:ocr' });
        }
      } finally {
        running.current = null;
      }
    }
  }, [patch]);

  const add = useCallback(
    (files: readonly File[]) => {
      commit([...latest.current, ...files.map((file): OcrItem => ({ id: `o${nextId++}`, file, status: 'waiting', text: '', confidence: 0 }))]);
      void pump();
    },
    [commit, pump],
  );
  /** Read again, with the model chosen now. */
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
