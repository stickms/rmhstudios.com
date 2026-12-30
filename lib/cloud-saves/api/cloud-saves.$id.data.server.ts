/** GET /api/cloud-saves/$id/data: the bytes of a version. PUT: a new version, as raw bytes. */
import { defineHandler } from '@/lib/api/handler.server';
import { apiRoute } from '@/lib/api/route.server';
import { answered, cloudSaveCaller, CloudSaveRefusal } from '@/lib/cloud-saves/caller.server';
import { readCloudSave, writeCloudSave } from '@/lib/cloud-saves/cloud-saves.server';
import { cloudSaveId, readCloudSaveQuery, writeCloudSaveQuery } from '@/lib/cloud-saves/schema';
import { readRequestBodyLimited } from '@/lib/http-body.server';
import { MAX_SAVE_BYTES } from '@/lib/worlds/schema';

export const route = apiRoute('/api/cloud-saves/$id/data', {
  GET: defineHandler(
    {
      ...cloudSaveCaller,
      rateLimit: { policy: 'read', scope: 'user', prefix: 'cloud-save-load', limit: 30 },
      query: readCloudSaveQuery,
    },
    ({ userId, params, query }) =>
      answered(userId, async (me) => {
        const { rev, sha256, bytes } = await readCloudSave(me, params.id ?? '', query.rev);
        return new Response(new Uint8Array(bytes), {
          headers: {
            'Content-Type': 'application/octet-stream',
            'Cache-Control': 'private, no-store',
            'X-Save-Rev': String(rev),
            'X-Save-Sha256': sha256,
          },
        });
      }),
  ),
  PUT: defineHandler(
    {
      ...cloudSaveCaller,
      // The game saves every three minutes, and whenever the player wants. After a while without a line all four come at once.
      rateLimit: { policy: 'upload', scope: 'user', prefix: 'cloud-save', limit: 20 },
      maxBodyBytes: MAX_SAVE_BYTES,
      query: writeCloudSaveQuery,
    },
    async ({ request, userId, params, query }) => {
      const answer = await answered(userId, async (me) => {
        const id = cloudSaveId.safeParse(params.id);
        if (!id.success) throw new CloudSaveRefusal('bad_input');
        const bytes = Buffer.from(await readRequestBodyLimited(request, MAX_SAVE_BYTES));
        return { save: await writeCloudSave(me, id.data, query, bytes) };
      });
      return answer instanceof Response ? answer : Response.json(answer);
    },
  ),
});
