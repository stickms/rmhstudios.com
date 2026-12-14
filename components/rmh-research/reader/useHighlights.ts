/**
 * A member's highlights on the paper open in the reader: the saved list, the ones still being written, and the
 * writes. A highlight is shown at once as "Saving"; a write that fails keeps its text in memory, marked "Not saved."
 * with Try again, so a selection is never lost to a dropped connection.
 */
import { useCallback, useMemo, useState } from 'react';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { useSession } from '@/components/Providers';
import { api, errorField } from '@/lib/contract/client';
import {
  highlightCreateApi,
  highlightDeleteApi,
  highlightUpdateApi,
  type HighlightOrigin,
  type HighlightTag,
  type HighlightView,
} from '@/lib/rmh-research/highlights.contract';
import { highlightsKey, highlightsQueryOptions } from '@/lib/rmh-research/highlights.queries';
import { LIBRARY_KEY } from '@/lib/rmh-research/library.queries';
import type { ReaderSelection } from './PdfViewer';

/** A highlight not yet written: being saved, or refused. */
export interface PendingHighlight {
  key: string;
  sel: ReaderSelection;
  origin: HighlightOrigin;
  section: string | null;
  note: string;
  state: 'saving' | 'failed' | 'quota';
}

export interface NewHighlight {
  sel: ReaderSelection;
  origin: HighlightOrigin;
  section?: string | null;
  note?: string;
}

const byPlace = (a: HighlightView, b: HighlightView) => a.page - b.page || a.startOffset - b.startOffset || a.createdAt.localeCompare(b.createdAt);

export function useHighlights(workId: string | undefined) {
  const { data: session } = useSession();
  const member = !!session?.session;
  const qc = useQueryClient();
  const opts = highlightsQueryOptions(workId ?? '', member && !!workId);
  const q = useQuery(opts);
  const [pending, setPending] = useState<PendingHighlight[]>([]);
  /** Set when a highlight saved the paper to the library, so the rail can say so once. */
  const [savedPaper, setSavedPaper] = useState(false);

  const items = useMemo(() => (member && workId ? (q.data?.items ?? []) : []), [member, workId, q.data]);
  const put = useCallback(
    (next: (prev: HighlightView[]) => HighlightView[]) => {
      if (!workId) return;
      qc.setQueryData(highlightsKey(workId), (old: { items: HighlightView[] } | undefined) => ({ items: next(old?.items ?? []) }));
    },
    [qc, workId],
  );

  const write = useCallback(
    async (p: PendingHighlight) => {
      if (!workId) return;
      setPending((all) => [...all.filter((x) => x.key !== p.key), { ...p, state: 'saving' }]);
      try {
        const res = await api(highlightCreateApi, {
          body: {
            work: workId,
            page: p.sel.page,
            startOffset: p.sel.startOffset,
            endPage: p.sel.endPage,
            endOffset: p.sel.endOffset,
            exact: p.sel.text,
            prefix: p.sel.prefix,
            suffix: p.sel.suffix,
            origin: p.origin,
            ...(p.section ? { section: p.section } : {}),
            ...(p.note ? { note: p.note } : {}),
          },
        });
        setPending((all) => all.filter((x) => x.key !== p.key));
        put((prev) => [...prev, res.item].sort(byPlace));
        void qc.invalidateQueries({ queryKey: LIBRARY_KEY });
        if (res.saved) setSavedPaper(true);
        return res.item;
      } catch (err) {
        const quota = errorField(err, 'code') === 'QUOTA_EXCEEDED';
        setPending((all) => all.map((x) => (x.key === p.key ? { ...x, state: quota ? 'quota' : 'failed' } : x)));
        return null;
      }
    },
    [put, qc, workId],
  );

  const create = useCallback(
    (h: NewHighlight) =>
      write({
        key: `${h.sel.page}:${h.sel.startOffset}:${Date.now()}`,
        sel: h.sel,
        origin: h.origin,
        section: h.section ?? null,
        note: h.note ?? '',
        state: 'saving',
      }),
    [write],
  );

  const retry = useCallback((key: string) => {
    const p = pending.find((x) => x.key === key);
    if (p) void write(p);
  }, [pending, write]);

  const discard = useCallback((key: string) => setPending((all) => all.filter((x) => x.key !== key)), []);

  const update = useCallback(
    async (id: string, patch: { note?: string; tag?: HighlightTag }) => {
      const res = await api(highlightUpdateApi, { body: { id, ...patch } });
      put((prev) => prev.map((x) => (x.id === id ? res.item : x)));
      return res.item;
    },
    [put],
  );

  const remove = useCallback(
    async (id: string) => {
      await api(highlightDeleteApi, { query: { id } });
      put((prev) => prev.filter((x) => x.id !== id));
      void qc.invalidateQueries({ queryKey: LIBRARY_KEY });
    },
    [put, qc],
  );

  return {
    member,
    items,
    pending,
    loading: member && !!workId && q.isPending,
    failed: q.isError,
    reload: q.refetch,
    savedPaper,
    create,
    retry,
    discard,
    update,
    remove,
  };
}

export type HighlightsState = ReturnType<typeof useHighlights>;
