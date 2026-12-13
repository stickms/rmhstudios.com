/**
 * Read a paper on the site: the server fetches the open-access PDF the sources list for it (never a URL the browser
 * sends) and keeps a copy; the reader opens it from there with range requests. Beside the pages: the paper's card,
 * its citation in five styles, and, signed in, the reader's own shelf (saved, tags, notes, the page they reached).
 */
import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { Link, getRouteApi } from '@tanstack/react-router';
import { useQuery } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import { readString, writeString } from '@/lib/core/persist';
import { toCiteRecord, type CiteRecord } from '@/lib/rmh-research/cite-record';
import { splitName } from '@/lib/rmh-research/cite';
import { preparePdfQueryOptions, pdfFileUrl } from '@/lib/rmh-research/pdf-queries';
import { workQueryOptions } from '@/lib/rmh-research/scholar.queries';
import type { Work } from '@/lib/rmh-research/scholar/types';
import { CitePanel } from '../CitePanel';
import { Trail } from '../chrome';
import { ArrowIcon, ExternalIcon, UploadIcon } from '../icons';
import { SourceError } from '../rows';
import { SaveControl, useSavedPaper } from '../SaveControl';
import type { ReaderFailure } from './PdfViewer';
import { usePdfViewer } from './useViewer';


const route = getRouteApi('/rmh-research/read/$paperId');

/** "Doudna and Charpentier, 2014, p. 3": how a copied quote names where it came from. */
export function quoteSourceFor(rec: CiteRecord, page: number): string {
  const fam = rec.authors.map((a) => splitName(a)).map((n) => n.literal ?? n.family);
  const who = fam.length === 0 ? rec.title.slice(0, 60) : fam.length === 1 ? fam[0] : fam.length === 2 ? `${fam[0]} and ${fam[1]}` : `${fam[0]} et al.`;
  return [who, rec.year ?? 'n.d.', `p. ${page}`].join(', ');
}

/** The page reached in each paper on this device, one key per paper (`lib/device-data/registry.ts`). */
const LOCAL_PAGE_PREFIX = 'rr-read:';

function useLocalPage(id: string) {
  const key = LOCAL_PAGE_PREFIX + id;
  const [page, setPage] = useState<number | null>(null);
  useEffect(() => {
    const n = Number.parseInt(readString(key) ?? '', 10);
    setPage(Number.isFinite(n) && n > 0 ? n : null);
  }, [key]);
  const remember = useCallback((n: number) => writeString(key, String(n)), [key]);
  return [page, remember] as const;
}

/** No copy the site can open: say why in plain words, and where else to look. */
function Gone({ work, reason, hostUrl }: { work: Work | null; reason: string; hostUrl: string | null }) {
  const { t } = useTranslation('c-rmh-research');
  const landing = work?.locations.landingUrl ?? (work?.ids.doi ? `https://doi.org/${work.ids.doi}` : null);
  const licence = reason === 'licence' && !!hostUrl;
  const direct = licence ? hostUrl : (work?.locations.pdfUrl ?? hostUrl);
  const why = licence
    ? t('rr-rd-gone-licence', {
        defaultValue: 'This paper is free to read, but its licence does not let the site keep a copy. It opens where it is published.',
      })
    : reason === 'too-large'
      ? t('rr-rd-gone-large', { defaultValue: 'The PDF is larger than the 50 MB the reader opens.' })
      : reason === 'not-pdf' || reason === 'unreachable'
        ? t('rr-rd-gone-blocked', { defaultValue: 'The host that holds the free copy would not hand it over to us. It may still open in your own browser.' })
        : reason === 'broken'
          ? t('rr-rd-gone-broken', { defaultValue: 'The file the host gave us is not a PDF the reader can open.' })
          : reason === 'password'
            ? t('rr-rd-gone-password', { defaultValue: 'The PDF is locked with a password.' })
            : reason === 'network'
              ? t('rr-rd-gone-network', { defaultValue: 'The PDF stopped loading part of the way. Try again in a moment.' })
              : t('rr-rd-gone-none', { defaultValue: 'The sources list no free copy of this paper.' });
  return (
    <div className="rr-wrap rd-gone">
      <p className="rr-label">
        {licence
          ? t('rr-rd-gone-licence-label', { defaultValue: 'Free to read at its host' })
          : t('rr-rd-gone-label', { defaultValue: 'No copy to read here' })}
      </p>
      <p className="rr-h2">{why}</p>
      <div className="rr-actions">
        {licence && direct ? (
          <a className="rr-btn rr-btn--primary" href={direct} target="_blank" rel="noopener">
            <ExternalIcon />
            {t('rr-rd-read-at-host', { defaultValue: 'Read the free copy' })}
          </a>
        ) : null}
        {landing && landing !== direct ? (
          <a className={`rr-btn${licence ? '' : ' rr-btn--primary'}`} href={landing} target="_blank" rel="noopener">
            <ExternalIcon />
            {t('rr-wk-landing', { defaultValue: 'Publisher page' })}
          </a>
        ) : null}
        {!licence && direct ? (
          <a className="rr-btn" href={direct} target="_blank" rel="noopener">
            <ExternalIcon />
            {t('rr-rd-try-direct', { defaultValue: 'Try the PDF at its host' })}
          </a>
        ) : null}
        <Link to="/rmh-research/read" className="rr-btn">
          <UploadIcon />
          {t('rr-rd-open-own', { defaultValue: 'Open a PDF you have' })}
        </Link>
      </div>
    </div>
  );
}

function ReaderCard({ work, rec }: { work: Work; rec: CiteRecord }) {
  const { t } = useTranslation('c-rmh-research');
  const landing = work.locations.landingUrl ?? (work.ids.doi ? `https://doi.org/${work.ids.doi}` : null);
  return (
    <div className="rd-card">
      <div className="rd-card-block">
        <p className="rd-card-title rr-src">{work.title}</p>
        <p className="rr-meta">{[work.venue, work.year].filter(Boolean).join(' · ')}</p>
        <div className="rr-actions">
          <Link to="/rmh-research/paper/$paperId" params={{ paperId: work.id }} className="rr-btn rr-btn--sm">
            <ArrowIcon />
            {t('rr-rd-to-paper', { defaultValue: 'The paper’s page' })}
          </Link>
          {landing ? (
            <a className="rr-btn rr-btn--sm" href={landing} target="_blank" rel="noopener">
              <ExternalIcon />
              {t('rr-wk-landing', { defaultValue: 'Publisher page' })}
            </a>
          ) : null}
        </div>
      </div>
      <div className="rd-card-block">
        <SaveControl workId={work.id} headingLevel={3} />
      </div>
      <div className="rd-card-block">
        <CitePanel rec={rec} headingLevel={3} />
      </div>
    </div>
  );
}

export default function ReaderPage() {
  const { t } = useTranslation('c-rmh-research');
  const { paperId } = route.useParams();
  const work = useQuery(workQueryOptions(paperId));
  const prep = useQuery(preparePdfQueryOptions(paperId));
  const saved = useSavedPaper(work.data?.work.id);
  const [localPage, rememberLocal] = useLocalPage(paperId);
  const [failure, setFailure] = useState<ReaderFailure | null>(null);
  const viewer = usePdfViewer();
  const source = useMemo(() => ({ kind: 'url' as const, url: pdfFileUrl(paperId) }), [paperId]);
  const rec = useMemo(() => (work.data ? toCiteRecord(work.data.work) : null), [work.data]);
  const pageTimer = useRef(0);

  const onPage = useCallback(
    (n: number) => {
      window.clearTimeout(pageTimer.current);
      pageTimer.current = window.setTimeout(() => {
        rememberLocal(n);
        saved.rememberPage(n);
      }, 1500);
    },
    [rememberLocal, saved],
  );
  useEffect(() => () => window.clearTimeout(pageTimer.current), []);

  const w = work.data?.work ?? null;
  const initialPage = saved.item?.lastPage ?? localPage ?? undefined;
  // The viewer jumps to the remembered page once, when it opens, so a signed-in reader's place is read first.
  const ready = prep.data?.ready === true && !saved.loading;
  const goneReason = failure ?? (prep.data && !prep.data.ready ? prep.data.reason : null);
  const hostUrl = prep.data && !prep.data.ready ? prep.data.hostUrl : null;

  return (
    <>
      <header className="rd-head">
        <div className="rr-wrap">
          <Trail
            steps={[
              { label: t('rr-nav-search', { defaultValue: 'Search' }), to: '/rmh-research/search' },
              { label: t('rr-rd-crumb', { defaultValue: 'Reading' }) },
            ]}
          />
          <div className="rd-head-row">
            <div>
              {w ? <h1 className="rd-title rr-src">{w.title}</h1> : <span className="rr-skel" style={{ width: 'min(60ch, 80%)', height: 30 }} />}
              {w ? (
                <p className="rd-meta rr-src">
                  {[w.authors.slice(0, 3).map((a) => a.name).join(', ') + (w.authors.length > 3 ? ' et al.' : ''), w.venue, w.year]
                    .filter(Boolean)
                    .join(' · ')}
                </p>
              ) : null}
            </div>
            {prep.isPending ? (
              <p className="rr-label" role="status">
                {t('rr-rd-fetching', { defaultValue: 'Fetching the free copy…' })}
              </p>
            ) : null}
          </div>
        </div>
      </header>
      {work.isError && !w ? (
        <div className="rr-wrap rd-gone">
          <SourceError onRetry={() => void work.refetch()} />
        </div>
      ) : goneReason ? (
        <Gone work={w} reason={goneReason} hostUrl={hostUrl} />
      ) : prep.isError ? (
        <div className="rr-wrap rd-gone">
          <SourceError onRetry={() => void prep.refetch()} />
        </div>
      ) : ready && viewer.Viewer ? (
        <viewer.Viewer
          source={source}
          title={w?.title ?? paperId}
          initialPage={initialPage}
          onPage={onPage}
          aside={w && rec ? <ReaderCard work={w} rec={rec} /> : null}
          download={{ href: pdfFileUrl(paperId), name: `${paperId.replace(/[^A-Za-z0-9]+/g, '-')}.pdf` }}
          quoteSource={rec ? (n) => quoteSourceFor(rec, n) : undefined}
          onFailure={setFailure}
        />
      ) : viewer.failed ? (
        <div className="rr-wrap rd-gone">
          <SourceError onRetry={viewer.retry}>
            {t('rr-rd-chunk-failed', { defaultValue: 'The reader did not load. Check the connection and try again.' })}
          </SourceError>
        </div>
      ) : (
        <div className="rd">
          <div className="rd-loading" role="status">
            <span className="rd-sheet rd-sheet--ghost" />
            <p className="rr-label">
              {ready
                ? t('rr-rd-opening', { defaultValue: 'Opening the PDF…' })
                : t('rr-rd-fetching', { defaultValue: 'Fetching the free copy…' })}
            </p>
          </div>
        </div>
      )}
    </>
  );
}
