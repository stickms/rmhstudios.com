import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { listMedPersonProfilesApi } from '@features/medschools/medschools.contract';
import { listPersonProfiles } from './person-profiles-admin.server';
import { profileCursorQuery } from './read-schemas';

/**
 * GET /api/admin/medschools/person-profiles: captured Admit profiles as hash prefixes and counts, 50 a page. Admin only,
 * never cached, no profile body and no full hash (see `person-profiles-admin.server.ts`).
 */
export const route = apiRoute('/api/admin/medschools/person-profiles', {
  GET: implement(
    listMedPersonProfilesApi,
    { auth: 'admin', rateLimit: 'read', query: profileCursorQuery },
    async ({ query }) => Response.json(await listPersonProfiles(query.cursor)),
  ),
});
