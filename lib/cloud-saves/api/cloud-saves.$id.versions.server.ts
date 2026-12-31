/** GET /api/cloud-saves/$id/versions: what a player can go back to, the newest first. */
import { implement } from '@/lib/api/implement.server';
import { apiRoute } from '@/lib/api/route.server';
import { answered, cloudSaveCaller } from '@/lib/cloud-saves/caller.server';
import { cloudSaveVersionsApi } from '@/lib/cloud-saves/cloud-saves.contract';
import { listVersions } from '@/lib/cloud-saves/cloud-saves.server';

export const route = apiRoute('/api/cloud-saves/$id/versions', {
  GET: implement(cloudSaveVersionsApi, { ...cloudSaveCaller, rateLimit: 'read' }, ({ userId, params }) =>
    answered(userId, async (me) => ({ versions: await listVersions(me, params.id ?? '') })),
  ),
});
