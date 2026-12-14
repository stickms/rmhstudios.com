/**
 * The notices on a DOI, read from Crossref (Retraction Watch's records arrive through it) and kept 24 hours. A DOI
 * Crossref does not hold is kept too, as `inCrossref: false`. A failure throws the source's `SourceError` and is never
 * cached, so "Crossref did not answer" is never stored as "no notice".
 */
import { cached } from '@/lib/cached.server';
import { crossrefNoticeRecord } from './clients/crossref.server';
import { notInCrossref, noticesFromRecord, type NoticesResponse } from './notices';
import { normDoi } from './search/candidate';

const DAY = 24 * 60 * 60 * 1000;

/** The route's schema admits only DOIs `doiPath` can read; anything else is answered as not held by Crossref. */
export async function workNotices(doi: string): Promise<NoticesResponse> {
  const key = normDoi(doi)?.toLowerCase();
  if (!key) return notInCrossref(doi.trim(), new Date().toISOString());
  return cached(`rr:cr:notice:v1:${key}`, DAY, async () => {
    const raw = await crossrefNoticeRecord(key);
    const readAt = new Date().toISOString();
    return raw ? noticesFromRecord(raw, key, readAt) : notInCrossref(key, readAt);
  });
}
