import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { getPageSpeedApi } from '@/lib/ops/page-speed.contract';
import { pageSpeedQuery } from '@/lib/ops/page-speed-schema';
import { readPageSpeed } from '@/lib/ops/page-speed.server';

/** GET /api/admin/insights/speed — visitors' Web Vitals for each page (`page_speed_day`). */
export const route = apiRoute('/api/admin/insights/speed', {
  GET: implement(getPageSpeedApi, { auth: 'admin', rateLimit: 'read', query: pageSpeedQuery }, async ({ query }) =>
    readPageSpeed(Number(query.days), query.device),
  ),
});
