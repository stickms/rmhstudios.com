import { contractQuery } from '@/lib/route/route-query';
import type { SPEED_DAYS, SPEED_DEVICES } from './page-speed';
import { getPageSpeedApi } from './page-speed.contract';

export const pageSpeedQueryOptions = (days: (typeof SPEED_DAYS)[number], device: (typeof SPEED_DEVICES)[number]) =>
  contractQuery(
    ['admin', 'insights', 'speed', days, device],
    getPageSpeedApi,
    { query: { days, device }, retries: 0 },
    { staleTime: 30_000 },
  );
