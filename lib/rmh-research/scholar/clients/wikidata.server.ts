/**
 * Wikidata's query service (WDQS): a few public facts about a researcher (fields of work, employers, awards,
 * education), CC0. Keyless. A researcher is matched only by an identifier, their ORCID iD (P496) or their OpenAlex id
 * (P10283), never by name; two different items for one researcher is ambiguous and shows nothing. No image (P18) and
 * no personal property such as a birth date is ever asked for. https://query.wikidata.org
 */
import { sourceJson } from '../net/http.server';
import { PACE } from '../net/pace.server';
import type { WikidataFacts } from '../types';

const ENDPOINT = 'https://query.wikidata.org/sparql';
const ORCID_RE = /^\d{4}-\d{4}-\d{4}-\d{3}[\dX]$/;
const OPENALEX_RE = /^A\d{2,12}$/;
const KEEP = 12;

interface Binding {
  type?: string;
  value?: string;
}
interface RawResults {
  results?: { bindings?: Record<string, Binding>[] };
}

/** The label service's language: the primary subtag of a validated tag, then English. */
function labelLanguages(lang: string): string {
  const primary = /^[a-z]{2,3}/.exec(lang.trim().toLowerCase())?.[0];
  return primary && primary !== 'en' ? `${primary},en` : 'en';
}

/** The SPARQL query for one researcher. Exported for the tests (which pin that it never names P18). */
export function wikidataQuery(input: { orcid: string | null; openalexId: string; lang: string }): string {
  const match: string[] = [];
  if (input.orcid && ORCID_RE.test(input.orcid)) match.push(`{ ?item wdt:P496 "${input.orcid.toUpperCase()}" . }`);
  if (OPENALEX_RE.test(input.openalexId)) {
    const id = input.openalexId.toUpperCase();
    match.push(`{ ?item wdt:P10283 ?oa . FILTER(?oa IN ("${id}", "${id.toLowerCase()}")) }`);
  }
  return `SELECT ?item ?prop ?value ?valueLabel ?year WHERE {
  ${match.join(' UNION ')}
  {
    VALUES ?prop { wdt:P101 wdt:P108 wdt:P69 }
    ?item ?prop ?value .
  } UNION {
    ?item p:P166 ?statement .
    ?statement ps:P166 ?value .
    OPTIONAL { ?statement pq:P585 ?date . }
    BIND(wdt:P166 AS ?prop)
    BIND(YEAR(?date) AS ?year)
  }
  SERVICE wikibase:label { bd:serviceParam wikibase:language "${labelLanguages(input.lang)}". }
}
LIMIT 400`;
}

const QID_RE = /\/entity\/(Q\d+)$/;

/** Facts from WDQS bindings, 'ambiguous' when two items matched, null when none did. Exported for the tests. */
export function factsFromBindings(bindings: readonly Record<string, Binding>[]): WikidataFacts | 'ambiguous' | null {
  const items = new Set<string>();
  const facts: WikidataFacts = { qid: '', url: '', fieldsOfWork: [], employers: [], awards: [], educatedAt: [] };
  for (const b of bindings) {
    const qid = QID_RE.exec(b.item?.value ?? b.person?.value ?? '')?.[1];
    if (!qid) continue;
    items.add(qid);
    const prop = /\/(P\d+)$/.exec(b.prop?.value ?? '')?.[1];
    const label = b.valueLabel?.value?.trim() ?? '';
    // A label the service could not resolve comes back as the bare Q-id or URL: not worth showing.
    if (!label || /^Q\d+$/.test(label) || /^https?:\/\//.test(label)) continue;
    const add = (list: string[]) => {
      if (!list.includes(label) && list.length < KEEP) list.push(label);
    };
    if (prop === 'P101') add(facts.fieldsOfWork);
    else if (prop === 'P108') add(facts.employers);
    else if (prop === 'P69') add(facts.educatedAt);
    else if (prop === 'P166') {
      const year = Number(b.year?.value);
      const entry = { label, year: Number.isInteger(year) && year > 1000 ? year : null };
      const existing = facts.awards.find((a) => a.label === label);
      if (existing) existing.year ??= entry.year;
      else if (facts.awards.length < KEEP) facts.awards.push(entry);
    }
  }
  if (items.size === 0) return null;
  if (items.size > 1) return 'ambiguous';
  const qid = [...items][0] ?? '';
  facts.qid = qid;
  facts.url = `https://www.wikidata.org/wiki/${qid}`;
  facts.awards.sort((a, b) => (b.year ?? 0) - (a.year ?? 0));
  return facts;
}

/** Facts about one researcher from Wikidata, matched by ORCID or OpenAlex id. */
export async function wikidataFacts(
  input: { orcid: string | null; openalexId: string; lang: string },
  signal?: AbortSignal,
): Promise<WikidataFacts | 'ambiguous' | null> {
  if (!OPENALEX_RE.test(input.openalexId) && !(input.orcid && ORCID_RE.test(input.orcid))) return null;
  const rule = PACE.wikidata!;
  const res = await sourceJson<RawResults>(ENDPOINT, {
    source: 'wikidata',
    timeoutMs: rule.timeoutMs,
    maxWaitMs: rule.pageMaxWaitMs,
    retries: 1,
    signal,
    accept: 'json',
    form: { query: wikidataQuery(input), format: 'json' },
  });
  return factsFromBindings(res?.results?.bindings ?? []);
}
