/**
 * useSheetImport — the state of one import: the picked file's pages, each read on request (it uses one of the
 * member's monthly pages), previewed, corrected with a note, approved, and finally merged into one song and saved.
 * Nothing is saved before `save`; the rasterised strips live only in this hook's memory.
 */
import { useCallback, useEffect, useRef, useState } from 'react';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { api } from '@/lib/contract/client';
import { HttpError } from '@/lib/http';
import { importPageApi, importQuotaApi } from '@/lib/rmhmusic/import/import.contract';
import type { ImportQuota } from '@/lib/rmhmusic/import/import-schema';
import type { ScoreDoc } from '@/lib/rmhmusic/score/schema';
import { createSongApi } from '@/lib/rmhmusic/songbook/songbook.contract';
import type { INSTRUMENTS } from '@/lib/rmhmusic/songbook/songbook-schema';
import { mergePages } from './mergePages';
import { ImportFileError, openSource, type PageImage, type Source } from './rasterize';

export type Instrument = (typeof INSTRUMENTS)[number];
export type PageError = 'limit' | 'unavailable' | 'file';

export interface PageState {
  status: 'idle' | 'reading' | 'ready' | 'error';
  image?: PageImage;
  doc?: ScoreDoc;
  warnings: string[];
  error?: PageError;
  approved: boolean;
}

const IDLE: PageState = { status: 'idle', warnings: [], approved: false };

export function useSheetImport() {
  const queryClient = useQueryClient();
  const quota = useQuery({
    queryKey: ['rmhmusic', 'songbook', 'import-quota'],
    queryFn: ({ signal }) => api(importQuotaApi, { signal }),
  });
  const source = useRef<Source | null>(null);
  const [file, setFile] = useState<{ name: string; count: number } | null>(null);
  const [fileError, setFileError] = useState('');
  const [pages, setPages] = useState<PageState[]>([]);
  const [instrument, setInstrument] = useState<Instrument>('guitar');

  useEffect(() => () => source.current?.close(), []);

  const patch = useCallback((i: number, p: Partial<PageState>) => {
    setPages((all) => all.map((s, k) => (k === i ? { ...s, ...p } : s)));
  }, []);

  const open = useCallback(async (f: File | undefined) => {
    source.current?.close();
    source.current = null;
    setFile(null);
    setPages([]);
    setFileError('');
    if (!f) return;
    try {
      const s = await openSource(f);
      source.current = s;
      setFile({ name: f.name, count: s.count });
      setPages(Array.from({ length: s.count }, () => IDLE));
    } catch (err) {
      setFileError(err instanceof ImportFileError ? err.message : "Couldn't open that file.");
    }
  }, []);

  /** Read page `i`; with a `note` it corrects the page's last result. */
  const read = useCallback(
    async (i: number, note?: string, current?: PageState) => {
      const s = source.current;
      if (!s) return;
      patch(i, { status: 'reading', error: undefined });
      try {
        const image = current?.image ?? (await s.page(i));
        const res = await api(importPageApi, {
          body: {
            strips: image.strips,
            instrument,
            ...(note ? { note } : {}),
            ...(note && current?.doc ? { previous: current.doc } : {}),
          },
        });
        queryClient.setQueryData<ImportQuota>(['rmhmusic', 'songbook', 'import-quota'], res.quota);
        patch(i, { status: 'ready', image, doc: res.doc, warnings: res.warnings, approved: false });
      } catch (err) {
        patch(i, {
          status: 'error',
          error:
            err instanceof HttpError && err.status === 402
              ? 'limit'
              : err instanceof ImportFileError
                ? 'file'
                : 'unavailable',
        });
        void queryClient.invalidateQueries({ queryKey: ['rmhmusic', 'songbook', 'import-quota'] });
      }
    },
    [instrument, patch, queryClient],
  );

  const approve = useCallback((i: number, approved: boolean) => patch(i, { approved }), [patch]);

  /** Merge the approved pages into one song and save it. */
  const save = useCallback(
    async (meta: { title: string; composer: string; tags: string[] }) => {
      const merged = mergePages(pages.filter((p) => p.approved && p.doc).map((p) => p.doc!));
      if (!merged) return null;
      const song = await api(createSongApi, { body: { ...meta, instrument, score: merged.doc, source: 'image' } });
      await queryClient.invalidateQueries({ queryKey: ['rmhmusic', 'songbook'] });
      return { id: song.id, truncated: merged.truncated };
    },
    [instrument, pages, queryClient],
  );

  return { quota: quota.data, file, fileError, pages, instrument, setInstrument, open, read, approve, save };
}
