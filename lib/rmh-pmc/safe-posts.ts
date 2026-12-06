import type { PmcPostSummary } from './newsroom';

/** The home page must survive a failing posts query: log it and show the empty state. */
export async function safePmcPosts(load: () => Promise<PmcPostSummary[]>): Promise<PmcPostSummary[]> {
  try {
    return await load();
  } catch (err) {
    console.error('[rmh-pmc] home posts failed to load', err);
    return [];
  }
}
