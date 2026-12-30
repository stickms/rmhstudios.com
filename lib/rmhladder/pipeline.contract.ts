/**
 * Contracts for /api/rmhladder/pipeline: what the pipeline page reads, and the one application update it (and the
 * insights quiet list) writes. Client-safe.
 */
import { endpoint } from '@/lib/contract/endpoint';

export const getPipelineApi = endpoint<{
  res: {
    applications: Array<Record<string, unknown>>;
    resumeVersions: Array<{ id: string; filename: string; versionNumber: number; resumeName: string }>;
  };
}>()({
  method: 'GET',
  path: '/api/rmhladder/pipeline',
});

export const updateApplicationApi = endpoint<{
  body: { jobId: string; patch: Record<string, unknown> };
  res: { ok: true } | { ok: false; error: string };
}>()({
  method: 'PATCH',
  path: '/api/rmhladder/pipeline',
});
