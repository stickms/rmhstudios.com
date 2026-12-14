/**
 * Facts about a researcher that OpenAlex does not hold: Wikidata's fields of work, employers, education and awards
 * (matched by ORCID or OpenAlex id, never by name), and ROR's record of up to two of their institutions. Both are
 * CC0. Cached for 30 days, or 7 when neither source knew anything; a Wikidata failure is not cached. ROR answers one
 * request every 6 seconds and is never waited for, so each institution is cached on its own for 30 days, and facts that
 * left one out because ROR was busy are kept for 10 minutes only: a later view fills it in.
 */
import { cached, cachedNullable } from '@/lib/cached.server';
import { rorOrganization } from './clients/ror.server';
import { wikidataFacts } from './clients/wikidata.server';
import { SourceError } from './net/http.server';
import { getResearcher } from './openalex.server';
import type { FactsInstitution, ResearcherFacts } from './types';

const DAY = 86_400_000;
const FACTS_TTL_MS = 30 * DAY;
const EMPTY_TTL_MS = 7 * DAY;
/** Institutions looked up in ROR, at most. */
const ROR_LOOKUPS = 2;
/** Facts with an institution left out because ROR was busy or failing. */
const PARTIAL_TTL_MS = 10 * 60_000;
const ROR_TTL_MS = 30 * DAY;

/** Facts objects built with an institution missing, so `researcherFacts` keeps them briefly (identity, this process). */
const partial = new WeakSet<object>();

/** One ROR institution, cached on its own (a ROR id it does not know for a day). */
function rorCached(id: string): Promise<FactsInstitution | null> {
  return cachedNullable(`rr:ror:v1:${id}`, ROR_TTL_MS, () => rorOrganization(id), { negativeTtlMs: DAY });
}

function isEmpty(f: ResearcherFacts): boolean {
  return f.wikidata == null && f.institutions.length === 0;
}

async function loadFacts(authorId: string, lang: string): Promise<ResearcherFacts | null> {
  const researcher = await getResearcher(authorId);
  if (!researcher) return null;
  const rors = [...new Set(researcher.institutions.map((i) => i.ror).filter((r): r is string => !!r))].slice(0, ROR_LOOKUPS);
  let missed = false;
  const [wikidata, ...orgs] = await Promise.all([
    wikidataFacts({ orcid: researcher.orcid, openalexId: researcher.id, lang }),
    // A busy or failing ROR leaves that institution out: it never holds the panel up.
    ...rors.map(async (id) => {
      try {
        return await rorCached(id);
      } catch (err) {
        if (!(err instanceof SourceError)) throw err;
        missed = true;
        return null;
      }
    }),
  ]);
  const facts: ResearcherFacts = {
    wikidata: wikidata === 'ambiguous' ? null : wikidata,
    institutions: orgs.filter((o): o is FactsInstitution => o != null),
  };
  if (missed) partial.add(facts);
  return facts;
}

/** A researcher's facts, by OpenAlex id (`A…`) and the language for Wikidata's labels. Null when OpenAlex does not know them. */
export async function researcherFacts(authorId: string, lang: string): Promise<ResearcherFacts | null> {
  const id = authorId.trim().toUpperCase();
  const language = lang.trim().toLowerCase().split('-')[0] || 'en';
  return cached(`rr:facts:v1:${id}:${language}`, FACTS_TTL_MS, () => loadFacts(id, language), {
    shouldCache: (v) => v != null,
    ttlFor: (v) => {
      if (!v || typeof v !== 'object') return FACTS_TTL_MS;
      if (partial.has(v)) return PARTIAL_TTL_MS;
      return isEmpty(v as ResearcherFacts) ? EMPTY_TTL_MS : FACTS_TTL_MS;
    },
  });
}
