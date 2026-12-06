import type { PmcPostSummary } from './newsroom';

/** Home and the Newsroom must survive a failing posts query: log it and show the empty state. */
export async function safePmcPosts(load: () => Promise<PmcPostSummary[]>): Promise<PmcPostSummary[]> {
  try {
    return await load();
  } catch (err) {
    console.error('[rmh-pmc] posts failed to load', err);
    return [];
  }
}
