/**
 * OpenCitations' Index: open citation counts (CC0). Keyless, no token. Used only for the citation count of a record
 * that does not come from OpenAlex; OpenCitations' citation lists are not used. https://api.opencitations.net/index/v2
 */
import { sourceJson } from '../net/http.server';
import { PACE } from '../net/pace.server';
import { doiPath } from '../search/candidate';

const BASE = 'https://api.opencitations.net/index/v2';

/** How many works cite a DOI, or null when OpenCitations has none (it answers 0 for a DOI it does not know). */
export async function ocCitationCount(doi: string, signal?: AbortSignal): Promise<number | null> {
  const path = doiPath(doi);
  if (!path) return null;
  const rule = PACE.opencitations!;
  const res = await sourceJson<{ count?: string | number }[]>(`${BASE}/citation-count/doi:${path}`, {
    source: 'opencitations',
    timeoutMs: rule.timeoutMs,
    maxWaitMs: rule.pageMaxWaitMs,
    retries: 0,
    signal,
  });
  const n = Number(res?.[0]?.count ?? 0);
  return Number.isFinite(n) && n > 0 ? n : null;
}
