/**
 * Notices on a member's saved papers: the retractions, expressions of concern and corrections Crossref holds about
 * them. It reads the 200 most recently touched papers that have a DOI. Each DOI's answer shares its cache with the
 * paper page's record checks (`rr:cr:notice:v1:<doi>`, a day), so a paper read on either page is not asked twice.
 *
 * Misses go to Crossref in list requests of 50 DOIs. A DOI holding a comma goes singly, and a batch Crossref refuses
 * with a 400 is asked again in tens. A cold library of 200 costs at most 4 Crossref calls and no OpenAlex credit. A
 * batch that fails leaves its DOIs unchecked and uncached, and the answer says so: "could not ask" is never stored as
 * "no notice".
 */
import { cachedMany } from '@/lib/cached.server';
import { prisma } from '@/lib/prisma.server';
import { crossrefNoticeBatch, crossrefNoticeRecord } from '../scholar/clients/crossref.server';
import { SourceError } from '../scholar/net/http.server';
import { bannerGroup, notInCrossref, noticesFromRecord, type NoticesResponse } from '../scholar/notices';
import { normDoi } from '../scholar/search/candidate';
import type { LibraryNoticesResponse } from '../library-notices.contract';

const DAY = 24 * 60 * 60 * 1000;
export const NOTICE_SEEDS = 200;
const BATCH = 50;
const SMALL_BATCH = 10;
/** Calls to Crossref one request may make cold: four batches of 50, plus a few single DOIs. */
const MAX_CALLS = 8;

const keyOf = (doi: string) => `rr:cr:notice:v1:${doi}`;

function chunks<T>(list: readonly T[], size: number): T[][] {
  const out: T[][] = [];
  for (let i = 0; i < list.length; i += size) out.push(list.slice(i, i + size));
  return out;
}

/** Reads the DOIs from Crossref: absent from the map when they could not be asked. Exported for the tests. */
export async function readNotices(dois: readonly string[], readAt: string): Promise<Map<string, NoticesResponse>> {
  const out = new Map<string, NoticesResponse>();
  let calls = 0;
  const single = dois.filter((d) => d.includes(','));
  const batched = dois.filter((d) => !d.includes(','));

  const ask = async (batch: string[]): Promise<boolean> => {
    if (calls >= MAX_CALLS) return false;
    calls++;
    try {
      const found = await crossrefNoticeBatch(batch);
      for (const doi of batch) {
        const raw = found.get(doi);
        out.set(doi, raw ? noticesFromRecord(raw, doi, readAt) : notInCrossref(doi, readAt));
      }
      return true;
    } catch (err) {
      if (err instanceof SourceError && err.status === 400 && batch.length > SMALL_BATCH) {
        for (const small of chunks(batch, SMALL_BATCH)) await ask(small);
        return true;
      }
      if (err instanceof SourceError) return false;
      throw err;
    }
  };

  for (const batch of chunks(batched, BATCH)) await ask(batch);
  for (const doi of single) {
    if (calls >= MAX_CALLS) break;
    calls++;
    try {
      const raw = await crossrefNoticeRecord(doi);
      out.set(doi, raw ? noticesFromRecord(raw, doi, readAt) : notInCrossref(doi, readAt));
    } catch (err) {
      if (!(err instanceof SourceError)) throw err;
    }
  }
  return out;
}

/** The member's saved papers with a notice, and how many were checked. */
export async function noticesForMany(userId: string): Promise<LibraryNoticesResponse> {
  const readAt = new Date().toISOString();
  const [rows, withDoi] = await Promise.all([
    prisma.researchSavedWork.findMany({
      where: { userId, doi: { not: null } },
      orderBy: { updatedAt: 'desc' },
      select: { workId: true, doi: true, title: true },
      take: NOTICE_SEEDS,
    }),
    prisma.researchSavedWork.count({ where: { userId, doi: { not: null } } }),
  ]);
  const papers = rows.flatMap((r) => {
    const doi = normDoi(r.doi);
    return doi ? [{ workId: r.workId, title: r.title, doi }] : [];
  });
  const dois = [...new Set(papers.map((p) => p.doi))];

  const found = await cachedMany<NoticesResponse>(
    dois.map(keyOf),
    DAY,
    async (missing) => {
      const asked = missing.map((k) => k.slice(keyOf('').length));
      const read = await readNotices(asked, readAt);
      return new Map(asked.map((doi) => [keyOf(doi), read.get(doi)]));
    },
    { absentIsUnknown: true },
  );

  const items: LibraryNoticesResponse['items'] = [];
  for (const p of papers) {
    const n = found.get(keyOf(p.doi));
    if (!n || n.notices.length === 0) continue;
    items.push({ workId: p.workId, title: p.title, doi: p.doi, group: bannerGroup(n.notices), notices: n.notices });
  }
  const resolved = dois.filter((d) => found.has(keyOf(d))).length;
  return {
    items,
    withDoi,
    asked: dois.length,
    resolved,
    capped: withDoi > rows.length,
    status: resolved === dois.length ? 'ok' : resolved === 0 ? 'down' : 'partial',
    readAt,
  };
}
