/**
 * Read a paper on the site (FINAL.md section 8.8, kind a: the object seen as its text). The server fetches the
 * open-access PDF the sources list for it (never a URL the browser sends) and keeps a copy; the reader opens it from
 * there with range requests.
 *
 * The head slims to the tee and the way back to the paper, its title on one line, and Cite and Keep. Beside the pages:
 * the paper's card, its citation in five styles and the reader's own shelf (kept in the library signed in, in this
 * browser signed out). On a phone the dock holds the page field, Cite and Keep. When no copy can be opened, each
 * reason gets the tick, one sentence and where to read it instead.
 */
import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { Link, getRouteApi } from '@tanstack/react-router';
import { useQuery } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import { readString, writeString } from '@/lib/core/persist';
import { toCiteRecord, type CiteRecord } from '@/lib/rmh-research/cite-record';
import { splitName } from '@/lib/rmh-research/cite';
import type { PdfUnavailableReason } from '@/lib/rmh-research/pdf.contract';
import { preparePdfQueryOptions, pdfFileUrl } from '@/lib/rmh-research/pdf-queries';
import { workQueryOptions } from '@/lib/rmh-research/scholar.queries';
import type { Work } from '@/lib/rmh-research/scholar/types';
import { CitePanel } from '../CitePanel';
import { CiteIcon, ExternalIcon } from '../icons';
import { KeepButton, SaveControl, useBrowserKeep, useSavedPaper, useSignInHref } from '../SaveControl';
import { ReaderNot } from './not';
import { PaperA } from '../rows';
import type { ReaderFailure } from './PdfViewer';
import { DownloadSign } from './signs';
import { usePdfViewer } from './useViewer';
import PassagesPanel, { type PassageKeeping } from './PassagesPanel';
import type { ReaderApi } from './usePassages';
import HighlightsRail from './HighlightsRail';
import { NoticeBanner } from '../RecordChecks';
import { useHighlights, type HighlightsState } from './useHighlights';
import type { ReaderSelection, SelectionAction, ViewerHighlight } from './PdfViewer';
import { pageText, quoteKey } from '@/lib/rmh-research/passages/anchor';
import type { Passage } from '@/lib/rmh-research/passages';
import type { HighlightView } from '@/lib/rmh-research/highlights.contract';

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

type GoneReason = PdfUnavailableReason | ReaderFailure;

/** No copy the site can open: the tick, one sentence, and where to read it instead. */
function Gone({ work, reason, hostUrl, onRetry }: { work: Work | null; reason: GoneReason; hostUrl: string | null; onRetry: () => void }) {
  const { t } = useTranslation('c-rmh-research');
  const landing = work?.locations.landingUrl ?? (work?.ids.doi ? `https://doi.org/${work.ids.doi}` : null);
  const direct = hostUrl ?? work?.locations.pdfUrl ?? null;
  const sentence: Record<GoneReason, string> = {
    none: t('rr-rdg-none', { defaultValue: 'No free copy is known.' }),
    licence: t('rr-rdg-licence', { defaultValue: 'Its licence does not allow a copy here.' }),
    unreachable: t('rr-rdg-unreachable', { defaultValue: 'The host did not answer.' }),
    'not-pdf': t('rr-rdg-not-pdf', { defaultValue: 'The host sent a page, not a PDF.' }),
    'too-large': t('rr-rdg-too-large', { defaultValue: 'The file is larger than the reader takes.' }),
    broken: t('rr-rd-gone-broken', { defaultValue: 'The file the host gave us is not a PDF the reader can open.' }),
    password: t('rr-rd-gone-password', { defaultValue: 'The PDF is locked with a password.' }),
    network: t('rr-rd-gone-network', { defaultValue: 'The PDF stopped loading part of the way. Try again in a moment.' }),
  };
  const primary =
    reason === 'licence' && direct ? (
      <a className="rr-btn rr-btn--primary" href={direct} target="_blank" rel="noopener">
        <ExternalIcon />
        {t('rr-rd-read-at-host', { defaultValue: 'Read the free copy' })}
      </a>
    ) : reason === 'unreachable' || reason === 'network' ? (
      <button type="button" className="rr-btn rr-btn--primary" onClick={onRetry}>
        {t('rr-retry', { defaultValue: 'Try again' })}
      </button>
    ) : reason === 'too-large' && direct ? (
      <a className="rr-btn rr-btn--primary" href={direct} target="_blank" rel="noopener">
        <DownloadSign />
        {t('rr-rdg-download', { defaultValue: 'Download it' })}
      </a>
    ) : (reason === 'not-pdf' || reason === 'broken') && direct ? (
      <a className="rr-btn rr-btn--primary" href={direct} target="_blank" rel="noopener">
        <ExternalIcon />
        {t('rr-rd-try-direct', { defaultValue: 'Try the PDF at its host' })}
      </a>
    ) : null;
  return (
    <ReaderNot
      actions={
        <>
          {primary}
          {landing && landing !== direct ? (
            <a className={primary ? 'rr-btn' : 'rr-btn rr-btn--primary'} href={landing} target="_blank" rel="noopener">
              <ExternalIcon />
              {t('rr-wk-landing', { defaultValue: 'Publisher page' })}
            </a>
          ) : null}
          <Link to="/rmh-research/read" className="rr-btn rr-btn--quiet">
            {t('rr-rd-open-own', { defaultValue: 'Open a PDF you have' })}
          </Link>
        </>
      }
    >
      {sentence[reason]}
    </ReaderNot>
  );
}

/** The paper card beside the pages: what the paper is, where else it is, the Keep shelf, its citation and its key passages. */
/** What the card needs to show and change the member's highlights. */
interface CardHighlights {
  hl: HighlightsState;
  editing: string | null;
  setEditing: (id: string | null) => void;
  setActive: (id: string | null) => void;
}

function ReaderCard({
  work,
  rec,
  download,
  api,
  marks,
}: {
  work: Work;
  rec: CiteRecord;
  download: { href: string; name: string };
  api: ReaderApi;
  marks: CardHighlights;
}) {
  const { t } = useTranslation('c-rmh-research');
  const { hl } = marks;
  const keeping = useMemo<PassageKeeping | undefined>(
    () =>
      hl.member
        ? {
            kept: (p: Passage) => hl.items.some((h) => h.page === p.page && quoteKey(h.exact) === quoteKey(p.text)),
            keep: (p: Passage) => {
              void (async () => {
                // The context either side comes from the page's own text, as a selection's does.
                const text = pageText(await api.readItems(p.page));
                const endText = p.endPage === p.page ? text : pageText(await api.readItems(p.endPage));
                void hl.create({
                  origin: 'passage',
                  section: p.section || null,
                  sel: {
                    text: p.text,
                    page: p.page,
                    startOffset: p.start,
                    endPage: p.endPage,
                    endOffset: p.end,
                    prefix: text.slice(Math.max(0, p.start - 32), p.start),
                    suffix: endText.slice(p.end, p.end + 32),
                  },
                });
              })();
            },
          }
        : undefined,
    [api, hl],
  );
  const landing = work.locations.landingUrl ?? (work.ids.doi ? `https://doi.org/${work.ids.doi}` : null);
  return (
    <div className="rd-card">
      <div className="rd-card-block">
        <p className="rd-card-title rr-src">
          <bdi dir="auto">{work.title}</bdi>
        </p>
        <p className="rr-meta">{[work.venue, work.year].filter(Boolean).join(' · ')}</p>
        <ul className="rd-card-links">
          <li>
            <PaperA id={work.id} className="rr-link">
              {t('rr-rd-to-paper', { defaultValue: 'The paper’s page' })}
            </PaperA>
          </li>
          {landing ? (
            <li>
              <a className="rr-link" href={landing} target="_blank" rel="noopener">
                {t('rr-wk-landing', { defaultValue: 'Publisher page' })}
              </a>
            </li>
          ) : null}
          <li>
            <a className="rr-link" href={download.href} download={download.name}>
              {t('rr-rd-download', { defaultValue: 'Download the PDF' })}
            </a>
          </li>
        </ul>
      </div>
      <div className="rd-card-block">
        <SaveControl workId={work.id} rec={rec} headingLevel={3} />
      </div>
      <div className="rd-card-block rd-card-cite" data-rd-cite="" tabIndex={-1}>
        <CitePanel rec={rec} headingLevel={3} />
      </div>
      <div className="rd-card-block">
        <HighlightsRail
          api={api}
          hl={hl}
          editing={marks.editing}
          onEdit={marks.setEditing}
          onShow={(h: HighlightView) => {
            marks.setActive(h.id);
            api.goTo(h.page);
          }}
        />
      </div>
      <div className="rd-card-block">
        <PassagesPanel
          api={api}
          paperKey={work.id}
          quoteSource={(n) => quoteSourceFor(rec, n)}
          keeping={keeping}
          followupsFor={/^W\d{2,12}$/.test(work.id) ? work.id : undefined}
        />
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
  const local = useBrowserKeep(work.data?.work.id);
  const [localPage, rememberLocal] = useLocalPage(paperId);
  const [failure, setFailure] = useState<ReaderFailure | null>(null);
  const [citeRequest, setCiteRequest] = useState(0);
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
  // Signed in, the library's page; signed out, the browser keep's; else the page this device last reached.
  const initialPage = saved.item?.lastPage ?? local?.page ?? localPage ?? undefined;
  // The viewer jumps to the remembered page once, when it opens, so a signed-in reader's place is read first.
  const ready = prep.data?.ready === true && !saved.loading;
  const goneReason: GoneReason | null = failure ?? (prep.data && !prep.data.ready ? prep.data.reason : null);
  const hostUrl = prep.data && !prep.data.ready ? prep.data.hostUrl : null;
  const showing = ready && !!viewer.Viewer && !goneReason;
  const download = { href: pdfFileUrl(paperId), name: `${paperId.replace(/[^A-Za-z0-9]+/g, '-')}.pdf` };
  const cite = () => setCiteRequest((n) => n + 1);

  // ── the member's highlights ──
  const hl = useHighlights(w?.id);
  const signIn = useSignInHref();
  const [editing, setEditing] = useState<string | null>(null);
  const [activeHl, setActiveHl] = useState<string | null>(null);
  const [asideRequest, setAsideRequest] = useState<{ n: number; target: string } | null>(null);
  const viewerHighlights = useMemo<ViewerHighlight[]>(
    () => hl.items.map((h) => ({ id: h.id, page: h.page, startOffset: h.startOffset, exact: h.exact, prefix: h.prefix, suffix: h.suffix })),
    [hl.items],
  );
  const selectionActions = useMemo<SelectionAction[]>(() => {
    const toSignIn = () => window.location.assign(signIn);
    return [
      {
        id: 'highlight',
        label: t('rr-hl-act-highlight', { defaultValue: 'Highlight' }),
        run: (sel: ReaderSelection) => (hl.member ? void hl.create({ sel, origin: 'member' }) : toSignIn()),
      },
      {
        id: 'note',
        label: t('rr-hl-act-note', { defaultValue: 'Note' }),
        run: (sel: ReaderSelection) => {
          if (!hl.member) return toSignIn();
          void hl.create({ sel, origin: 'member' }).then((item) => {
            if (!item) return;
            setEditing(item.id);
            setActiveHl(item.id);
            // the rail on a wide screen, the paper sheet on a phone: the note field takes the focus
            setAsideRequest((r) => ({ n: (r?.n ?? 0) + 1, target: `[data-hl-note="${item.id}"]` }));
          });
        },
      },
    ];
  }, [hl, signIn, t]);
  const marks: CardHighlights = { hl, editing, setEditing, setActive: setActiveHl };

  return (
    <>
      <header className="rd-head">
        <div className="rr-wrap rd-head-in">
          {w ? (
            <Link to="/rmh-research/paper/$paperId" params={{ paperId: w.id }} className="rd-back">
              <span className="rr-tee rr-tee--sm" aria-hidden="true" />
              {t('rr-rdk-back', { defaultValue: 'The paper' })}
            </Link>
          ) : (
            <span className="rd-back" aria-hidden="true">
              <span className="rr-tee rr-tee--sm" />
            </span>
          )}
          <div className="rd-head-title">
            {w ? (
              <h1 className="rd-title rr-src">
                <bdi dir="auto">{w.title}</bdi>
              </h1>
            ) : (
              <span className="rr-skel" style={{ width: 'min(60ch, 80%)', height: 24 }} />
            )}
            {prep.isPending ? (
              <p className="rd-meta" role="status">
                {t('rr-rd-fetching', { defaultValue: 'Fetching the free copy…' })}
              </p>
            ) : null}
          </div>
          {w && rec ? (
            <div className="rd-head-acts rd-head-acts--docked">
              {showing ? (
                <button type="button" className="rr-btn rr-btn--sm" onClick={cite}>
                  <CiteIcon />
                  {t('rr-rdk-cite', { defaultValue: 'Cite' })}
                </button>
              ) : null}
              <KeepButton workId={w.id} rec={rec} className="rr-btn--sm" />
            </div>
          ) : null}
        </div>
      </header>
      {w ? (
        <div className="rr-wrap rd-notice">
          <NoticeBanner work={w} compact />
        </div>
      ) : null}
      {work.isError && !w ? (
        <ReaderNot alert actions={<button type="button" className="rr-btn rr-btn--primary" onClick={() => void work.refetch()}>{t('rr-retry', { defaultValue: 'Try again' })}</button>}>
          {t('rr-rdg-work-error', { defaultValue: 'The index did not answer for this paper.' })}
        </ReaderNot>
      ) : goneReason ? (
        <Gone
          work={w}
          reason={goneReason}
          hostUrl={hostUrl}
          onRetry={() => {
            setFailure(null);
            void prep.refetch();
          }}
        />
      ) : prep.isError ? (
        <ReaderNot alert actions={<button type="button" className="rr-btn rr-btn--primary" onClick={() => void prep.refetch()}>{t('rr-retry', { defaultValue: 'Try again' })}</button>}>
          {t('rr-rdg-prep-error', { defaultValue: 'The copy could not be fetched just now.' })}
        </ReaderNot>
      ) : ready && viewer.Viewer ? (
        <viewer.Viewer
          source={source}
          title={w?.title ?? paperId}
          initialPage={initialPage}
          onPage={onPage}
          aside={w && rec ? (api) => <ReaderCard work={w} rec={rec} download={download} api={api} marks={marks} /> : null}
          download={download}
          quoteSource={rec ? (n) => quoteSourceFor(rec, n) : undefined}
          onFailure={setFailure}
          citeRequest={citeRequest}
          selectionActions={w ? selectionActions : undefined}
          highlights={viewerHighlights}
          activeHighlight={editing ?? activeHl}
          asideRequest={asideRequest}
          dock={
            w && rec ? (
              <>
                <button type="button" onClick={cite}>
                  <CiteIcon />
                  {t('rr-rdk-cite', { defaultValue: 'Cite' })}
                </button>
                <KeepButton workId={w.id} rec={rec} />
              </>
            ) : null
          }
        />
      ) : viewer.failed ? (
        <ReaderNot alert actions={<button type="button" className="rr-btn rr-btn--primary" onClick={viewer.retry}>{t('rr-retry', { defaultValue: 'Try again' })}</button>}>
          {t('rr-rd-chunk-failed', { defaultValue: 'The reader did not load. Check the connection and try again.' })}
        </ReaderNot>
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
