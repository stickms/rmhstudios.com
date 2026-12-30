/** GET /api/cloud-saves: the worlds on the player's account, each with its newest version. */
import { implement } from '@/lib/api/implement.server';
import { apiRoute } from '@/lib/api/route.server';
import { answered, cloudSaveCaller } from '@/lib/cloud-saves/caller.server';
import { cloudSavesApi } from '@/lib/cloud-saves/cloud-saves.contract';
import { listCloudSaves } from '@/lib/cloud-saves/cloud-saves.server';
import { cloudSavesQuery, MAX_CLOUD_SAVES } from '@/lib/cloud-saves/schema';

export const route = apiRoute('/api/cloud-saves', {
  GET: implement(
    cloudSavesApi,
    { ...cloudSaveCaller, rateLimit: 'read', query: cloudSavesQuery },
    ({ userId, query }) =>
      answered(userId, async (me) => ({ saves: await listCloudSaves(me, query.game), most: MAX_CLOUD_SAVES })),
  ),
});
