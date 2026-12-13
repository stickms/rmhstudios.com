/**
 * The reader's calls to the PDF routes, kept out of `.tsx` files (`useeffect-fetch-ratchet`). Preparing is a POST
 * because it may fetch and store the paper's PDF; it is safe to repeat, so React Query may run it like a read and
 * keep the answer for the session.
 */
import { queryOptions } from '@tanstack/react-query';
import { api, apiUrl } from '@/lib/contract/client';
import { pdfFileApi, preparePdfApi } from './pdf.contract';

/** The server tries each listed copy in turn, for up to about 45 seconds. */
const PREPARE_TIMEOUT_MS = 60_000;

export const preparePdfQueryOptions = (id: string) =>
  queryOptions({
    queryKey: ['rr', 'pdf-prepare', id],
    queryFn: ({ signal }) => api(preparePdfApi, { body: { id }, signal, timeoutMs: PREPARE_TIMEOUT_MS }),
    staleTime: Number.POSITIVE_INFINITY,
    gcTime: 30 * 60_000,
    retry: 0,
    refetchOnWindowFocus: false,
  });

/** The stored PDF, same origin, for pdf.js and for the download link. */
export const pdfFileUrl = (id: string) => apiUrl(pdfFileApi, { query: { id } });
