/** The research pages' writes, kept out of `.tsx` files (`useeffect-fetch-ratchet`). */
import { api } from '@/lib/contract/client';
import { workFollowupsApi } from './cosci.contract';
import { startRIndexApi } from './scholar.contract';

export const startRIndex = (id: string) => api(startRIndexApi, { body: { id } });

/** "Find later papers": the stated limitations go in the body, are matched on the server and are never stored. */
export const findFollowups = (id: string, sentences: string[]) => api(workFollowupsApi, { body: { id, sentences } });
