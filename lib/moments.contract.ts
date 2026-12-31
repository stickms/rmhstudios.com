/** Contract for creating a shared moment (redesign audit C1, batch 10). Client-safe. */
import type { z } from 'zod';
import { endpoint } from '@/lib/contract/endpoint';
import type { SharedMomentView } from '@/lib/moments.server';
import type { createMomentSchema } from '@/lib/moments-schema';

/** Only ever called when the user chooses to share. `url` is the public landing page. */
export const createMomentApi = endpoint<{
  body: z.infer<typeof createMomentSchema>;
  res: { id: string; url: string };
}>()({ method: 'POST', path: '/api/moments' });

/** A shared moment, for the Rust server's page. */
export const getMomentApi = endpoint<{
  res: { moment: SharedMomentView };
}>()({
  method: 'GET',
  path: '/api/moments/$id',
});
