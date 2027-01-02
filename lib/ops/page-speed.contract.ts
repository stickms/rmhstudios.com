/** Contract for /api/admin/insights/speed (admin only). Client-safe: types only. */
import type { z } from 'zod';
import { endpoint } from '@/lib/contract/endpoint';
import type { PageSpeeds } from './page-speed';
import type { pageSpeedQuery } from './page-speed-schema';

/** Visitors' Web Vitals for each page over the last days. */
export const getPageSpeedApi = endpoint<{
  query: z.infer<typeof pageSpeedQuery>;
  res: PageSpeeds;
}>()({
  method: 'GET',
  path: '/api/admin/insights/speed',
});
