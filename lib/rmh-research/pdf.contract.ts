/**
 * Contracts of the research reader's PDF routes. Client-safe: types only. The schemas are in `scholar/schemas.ts`,
 * the handlers in `api/research.pdf*.server.ts`, the fetching and storing in `scholar/pdf.server.ts`.
 *
 * The reader calls `preparePdfApi` first, which fetches the paper's open-access PDF into storage (or finds the copy
 * already there), then opens `apiUrl(pdfFileApi, { query: { id } })` with pdf.js. The file route is same-origin
 * because the CSP does not let the browser fetch a publisher's host.
 */
import type { z } from 'zod';
import { endpoint } from '@/lib/contract/endpoint';
import type { pdfPrepareBody, pdfQuery } from './scholar/schemas';

/**
 * Why a paper has no PDF to read here:
 * - `none`: the sources list no open-access PDF for it (or do not know the paper);
 * - `licence`: free copies exist, but none under a licence that lets the site keep and serve one, so the reader links
 *   to the copy at its host (`hostUrl`) instead;
 * - `unreachable`: every listed source failed to answer, or answered with an error;
 * - `not-pdf`: a source answered with something else, usually its landing page or a bot check;
 * - `too-large`: the PDF is larger than the reader takes (50 MB).
 */
export const PDF_UNAVAILABLE_REASONS = ['none', 'licence', 'unreachable', 'not-pdf', 'too-large'] as const;
export type PdfUnavailableReason = (typeof PDF_UNAVAILABLE_REASONS)[number];

export type PreparePdfResponse =
  /** `bytes` is the stored file's size; `host` is where it was fetched from (`arxiv.org`), when that is known. */
  | { ready: true; bytes: number; host: string | null }
  /**
   * `landingUrl` is the paper's page at its publisher or repository, to offer instead. `hostUrl` is a free copy at its
   * host (a PDF, or the page it sits on), when the sources list one.
   */
  | { ready: false; reason: PdfUnavailableReason; landingUrl: string | null; hostUrl: string | null };

/** Make a paper's PDF ready to read. Open to visitors without an account; rate limited per address. */
export const preparePdfApi = endpoint<{
  body: z.infer<typeof pdfPrepareBody>;
  res: PreparePdfResponse;
}>()({ method: 'POST', path: '/api/research/pdf/prepare' });

/**
 * The stored PDF itself (bytes, not JSON), with HTTP Range support for pdf.js. Give pdf.js
 * `apiUrl(pdfFileApi, { query: { id } })` as its `url`. A paper not prepared yet is fetched on the way. 404 with
 * `{ error, code, reason, landingUrl, hostUrl }` when there is no PDF to serve.
 */
export const pdfFileApi = endpoint<{
  query: z.infer<typeof pdfQuery>;
  res: Blob;
}>()({ method: 'GET', path: '/api/research/pdf' });
