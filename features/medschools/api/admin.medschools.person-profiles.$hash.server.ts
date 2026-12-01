import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { getMedPersonProfileApi } from '@features/medschools/medschools.contract';
import { getPersonProfile } from './person-profiles-admin.server';

/**
 * GET /api/admin/medschools/person-profiles/$hash: one captured profile, addressed by the first 16 hex characters of its
 * pseudonym. Admin only, never cached; each read writes one audit entry. Ambiguous or unknown is a refusal, never a guess.
 */
export const route = apiRoute('/api/admin/medschools/person-profiles/$hash', {
  GET: implement(getMedPersonProfileApi, { auth: 'admin', rateLimit: 'read' }, async ({ session, params }) => {
    const prefix = params.hash ?? '';
    if (!/^[0-9a-f]{16}$/.test(prefix)) return Response.json({ error: 'Not found' }, { status: 404 });
    const res = await getPersonProfile(session.user.id, prefix);
    if (res === 'not-found') return Response.json({ error: 'Not found' }, { status: 404 });
    if (res === 'ambiguous') return Response.json({ error: 'More than one match' }, { status: 409 });
    return Response.json(res);
  }),
});
