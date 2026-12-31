/** Contract of the invite page's data. Client-safe: types by `import type`. */
import { endpoint } from '@/lib/contract/endpoint';
import type { InvitePreview } from '@/lib/communities/invite-preview.server';

export const invitePreviewApi = endpoint<{
  query: { code: string };
  res: InvitePreview;
}>()({ method: 'GET', path: '/api/communities/$slug/invite-preview' });
