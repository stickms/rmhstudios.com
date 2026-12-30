/** Contracts for the Ladder's settings, alerts, companies, health and review pages. Client-safe. */
import type { z } from 'zod';
import { endpoint } from '@/lib/contract/endpoint';
import type {
  doCompanyActionSchema,
  doKeywordSchema,
  doResolveSchema,
  fetchCompaniesSchema,
  fetchTasksSchema,
  markReadSchema,
} from '@/lib/rmhladder/server-fn-schemas.server';

type Json = Record<string, unknown>;

export const ladderSettingsApi = endpoint<{ res: Json }>()({
  method: 'GET',
  path: '/api/rmhladder/settings',
});

export const ladderUpdatePrefsApi = endpoint<{ body: Json; res: Json }>()({
  method: 'PATCH',
  path: '/api/rmhladder/settings',
});

export const ladderKeywordApi = endpoint<{
  body: z.infer<typeof doKeywordSchema>;
  res: Json;
}>()({
  method: 'POST',
  path: '/api/rmhladder/settings/keywords',
});

export const ladderAlertsApi = endpoint<{ res: Json }>()({
  method: 'GET',
  path: '/api/rmhladder/alerts',
});

export const ladderMarkReadApi = endpoint<{
  body: z.infer<typeof markReadSchema>;
  res: Json;
}>()({
  method: 'POST',
  path: '/api/rmhladder/alerts',
});

export const ladderCompaniesApi = endpoint<{
  query: z.infer<typeof fetchCompaniesSchema>;
  res: Json;
}>()({
  method: 'GET',
  path: '/api/rmhladder/companies',
});

export const ladderCompanyActionApi = endpoint<{
  body: z.infer<typeof doCompanyActionSchema>;
  res: Json;
}>()({
  method: 'POST',
  path: '/api/rmhladder/companies',
});

export const ladderHealthApi = endpoint<{ res: Json }>()({
  method: 'GET',
  path: '/api/rmhladder/health',
});

export const ladderReviewApi = endpoint<{
  query: z.infer<typeof fetchTasksSchema>;
  res: Json;
}>()({
  method: 'GET',
  path: '/api/rmhladder/review',
});

export const ladderResolveApi = endpoint<{
  body: z.infer<typeof doResolveSchema>;
  res: Json;
}>()({
  method: 'POST',
  path: '/api/rmhladder/review',
});
