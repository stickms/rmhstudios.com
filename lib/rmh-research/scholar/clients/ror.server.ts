/**
 * ROR, the Research Organization Registry: one institution's record (CC0). Keyless, with a low limit (about 50
 * requests in 5 minutes), so a call never waits for ROR's pace: a busy ROR is skipped, and facts are cached for 30
 * days. https://ror.readme.io/v2/docs/rest-api
 */
import { sourceJson } from '../net/http.server';
import { PACE } from '../net/pace.server';
import type { FactsInstitution } from '../types';

const BASE = 'https://api.ror.org/v2/organizations';
const ROR_ID_RE = /^0[a-z0-9]{6}\d{2}$/;

interface RawOrganization {
  id?: string;
  established?: number | null;
  types?: string[];
  links?: { type?: string; value?: string }[];
  locations?: { geonames_details?: { country_code?: string | null; country_name?: string | null } }[];
  names?: { value?: string; types?: string[]; lang?: string | null }[];
}

/** A ROR record as the facts panel shows it. Exported for the tests. */
export function toFactsInstitution(raw: RawOrganization): FactsInstitution | null {
  const id = /(0[a-z0-9]{6}\d{2})\/?$/.exec(raw.id ?? '')?.[1];
  const name = raw.names?.find((n) => n.types?.includes('ror_display'))?.value ?? raw.names?.find((n) => n.types?.includes('label'))?.value;
  if (!id || !name) return null;
  const website = raw.links?.find((l) => l.type === 'website')?.value ?? null;
  return {
    ror: id,
    url: `https://ror.org/${id}`,
    name,
    country: raw.locations?.[0]?.geonames_details?.country_code ?? null,
    types: (raw.types ?? []).filter(Boolean),
    website: website && /^https?:\/\//i.test(website) ? website : null,
    established: typeof raw.established === 'number' ? raw.established : null,
  };
}

/** One organisation by bare ROR id. Null when ROR does not know it. Throws `SourceError` busy when ROR's pace is full. */
export async function rorOrganization(id: string, signal?: AbortSignal): Promise<FactsInstitution | null> {
  const clean = id.trim().toLowerCase();
  if (!ROR_ID_RE.test(clean)) return null;
  const rule = PACE.ror!;
  const raw = await sourceJson<RawOrganization>(`${BASE}/${clean}`, {
    source: 'ror',
    timeoutMs: rule.timeoutMs,
    maxWaitMs: 0,
    retries: 0,
    signal,
  });
  return raw ? toFactsInstitution(raw) : null;
}
