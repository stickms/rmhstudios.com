/** Contracts for the ladder's front page and job board. Client-safe. */
import { endpoint } from '@/lib/contract/endpoint';
import type { JobActionValue } from '@/lib/rmhladder/server/actions';

export const ladderFrontApi = endpoint<{
  /** `null` when the ledger could not be read: the page's copy still prints. */
  res: unknown;
}>()({
  method: 'GET',
  path: '/api/rmhladder/front',
});

export const ladderJobsApi = endpoint<{
  query: {
    preset?: string;
    q?: string;
    /** A JSON array, as the page's address writes it. */
    cities?: string;
    programTypes?: string;
    sort?: string;
    minPay?: string;
    /** How many pages of 50 rows, from the first. */
    pages?: string;
  };
  res: unknown;
}>()({
  method: 'GET',
  path: '/api/rmhladder/jobs',
});

export const ladderJobApi = endpoint<{ res: unknown }>()({
  method: 'GET',
  path: '/api/rmhladder/jobs/$jobId',
});

export const ladderJobActionApi = endpoint<{
  body: { action: JobActionValue };
  res: unknown;
}>()({
  method: 'POST',
  path: '/api/rmhladder/jobs/$jobId/action',
});
