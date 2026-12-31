import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { getWatchViewApi } from '@/lib/sohumtracker/activity.contract';
import { getWatchState } from '@/lib/sohumtracker/activity.server';
import {
  buildPunchCard,
  buildRecords,
  compareWeeks,
  inferSleep,
  projectToDeadline,
} from '@/lib/sohumtracker/analytics';
import { DEFAULT_HISTORY_DAYS } from '@/lib/sohumtracker/config';
import { describeState } from '@/lib/sohumtracker/describe';

/**
 * GET /api/sohumtracker/view — what the server-drawn dossier is made from: the same state `/activity` answers, with
 * the figures the React cards derive from its days. Public for the same reason `/activity` is, and cached as briefly.
 */
export const route = apiRoute('/api/sohumtracker/view', {
  GET: implement(
    getWatchViewApi,
    {
      auth: 'none',
      rateLimit: 'read',
      cache: { visibility: 'public', maxAge: 5, staleWhileRevalidate: 30 },
    },
    async () => {
      const state = await getWatchState({ days: DEFAULT_HISTORY_DAYS });
      return {
        state,
        description: describeState(state),
        projection: projectToDeadline(state.days, state.todayKey),
        records: buildRecords(state.days),
        comparison: compareWeeks(state.days, state.todayKey),
        sleep: inferSleep(state.days),
        punch: buildPunchCard(state.days),
      };
    },
  ),
});
