/** DELETE /api/cloud-saves/$id: off the account with all its versions. */
import { implement } from '@/lib/api/implement.server';
import { apiRoute } from '@/lib/api/route.server';
import { answered, cloudSaveCaller } from '@/lib/cloud-saves/caller.server';
import { deleteCloudSaveApi } from '@/lib/cloud-saves/cloud-saves.contract';
import { deleteCloudSave } from '@/lib/cloud-saves/cloud-saves.server';

export const route = apiRoute('/api/cloud-saves/$id', {
  DELETE: implement(
    deleteCloudSaveApi,
    { ...cloudSaveCaller, rateLimit: { policy: 'write', scope: 'user', prefix: 'cloud-save-delete', limit: 10 } },
    ({ userId, params }) =>
      answered(userId, async (me) => {
        await deleteCloudSave(me, params.id ?? '');
        return { ok: true as const };
      }),
  ),
});
