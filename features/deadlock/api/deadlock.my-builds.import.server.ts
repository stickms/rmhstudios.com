import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { refusalBody } from '@/lib/errors/codes';
import { deadlockImportBuildApi } from '@features/deadlock/engine/deadlock.contract';
import { importSchema } from '@features/deadlock/engine/build-schema';
import { parseImportInput } from '@features/deadlock/engine/build';
import { importBuild } from '@features/deadlock/engine/builds.server';
import { buildCall } from '@features/deadlock/engine/respond.server';

/** POST /api/deadlock/my-builds/import: an in-game build id, a share code or a link, as a private build. */
export const route = apiRoute('/api/deadlock/my-builds/import', {
  POST: implement(
    deadlockImportBuildApi,
    { rateLimit: { limit: 20, windowMs: 60_000, prefix: 'deadlock-build-import' }, body: importSchema },
    async ({ userId, body }) => {
      const input = parseImportInput(body.input);
      if (!input) return Response.json(refusalBody('DEADLOCK_BUILD_IMPORT_UNREADABLE'), { status: 400 });
      return buildCall(() => importBuild(userId, input));
    },
  ),
});
