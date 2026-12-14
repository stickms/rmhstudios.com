/**
 * The co-scientist tools' writes, kept out of `.tsx` files (`useeffect-fetch-ratchet`) and out of
 * `scholar-actions.ts`, which route modules import at top level: only the reader's follow-ups load this.
 */
import { api } from '@/lib/contract/client';
import { libraryConnectionsApi, workFollowupsApi } from './cosci.contract';

/** "Find later papers": the stated limitations go in the body, are matched on the server and are never stored. */
export const findFollowups = (id: string, sentences: string[]) => api(workFollowupsApi, { body: { id, sentences } });

/** "Find connections": works out how the saved papers (under a tag, or all of them) connect. Spends OpenAlex credits. */
export const findConnections = (tag: string | undefined) => api(libraryConnectionsApi, { query: tag ? { tag } : {} });
