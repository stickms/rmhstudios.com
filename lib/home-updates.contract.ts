/** Client-safe contract of Home's "What's new" card, for the Rust web server (the loader calls the function). */
import { endpoint } from '@/lib/contract/endpoint';
import type { HomeUpdates } from '@/lib/home-updates';

export const homeUpdatesApi = endpoint<{
  res: HomeUpdates;
}>()({ method: 'GET', path: '/api/home/updates' });
