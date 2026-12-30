/** PUT /api/worlds/$id/save?epoch=N: the host saves, as raw bytes. GET: the last save, for the host or the owner. */
import { defineHandler } from '@/lib/api/handler.server';
import { apiRoute } from '@/lib/api/route.server';
import { readRequestBodyLimited } from '@/lib/http-body.server';
import { answered, WorldRefusal, worldsCaller } from '@/lib/worlds/auth.server';
import { readSave, writeSave } from '@/lib/worlds/saves.server';
import { MAX_SAVE_BYTES, saveQuery } from '@/lib/worlds/schema';

export const route = apiRoute('/api/worlds/$id/save', {
  GET: defineHandler(
    {
      ...worldsCaller,
      rateLimit: { policy: 'read', scope: 'user', prefix: 'world-load', limit: 10 },
      query: saveQuery,
    },
    ({ userId, params, query }) =>
      answered(userId, async (me) => {
        const save = await readSave(me, params.id ?? '', query.epoch);
        if (!save) return new Response(null, { status: 204 });
        return new Response(new Uint8Array(save), {
          headers: { 'Content-Type': 'application/octet-stream', 'Cache-Control': 'private, no-store' },
        });
      }),
  ),
  PUT: defineHandler(
    {
      ...worldsCaller,
      // A save a minute, and one more for every change of hosts.
      rateLimit: { policy: 'upload', scope: 'user', prefix: 'world-save', limit: 5 },
      maxBodyBytes: MAX_SAVE_BYTES,
      query: saveQuery,
    },
    async ({ request, userId, params, query }) => {
      const answer = await answered(userId, async (me) => {
        if (query.epoch === undefined) throw new WorldRefusal('bad_input');
        const bytes = Buffer.from(await readRequestBodyLimited(request, MAX_SAVE_BYTES));
        return { ok: true, saveId: await writeSave(me, params.id ?? '', query.epoch, bytes) };
      });
      return answer instanceof Response ? answer : Response.json(answer);
    },
  ),
});
