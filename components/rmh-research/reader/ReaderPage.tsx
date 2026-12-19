/**
 * Read a paper on the site (FINAL.md section 8.8, kind a: the object seen as its text). The server fetches the
 * open-access PDF the sources list for it (never a URL the browser sends) and keeps a copy; the reader opens it from
 * there with range requests.
 *
 * One long sheet (plan 5.12): a strip at the top that stays on screen (ReaderTools.tsx), a small placard, then the
 * pages as leaves. What the reader marked stands beside the page it belongs to; the citation and the key passages are
 * folds above the pages. When no copy can be opened, each reason is a state under the placard with one sentence and
 * where to read it instead.
 */
import { Fragment, useCallback, useEffect, useMemo, useRef, useState, type ReactNode } from 'react';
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
import { Act, ActLine } from '../paper/controls';
import { Empty, Loading } from '../paper/lists';
import { SheetBody, SheetRecord } from '../paper/Sheet';
import { KeepButton, useBrowserKeep, useSavedPaper, useSignInHref } from '../SaveControl';
import { NoticeBanner } from '../RecordChecks';
import type { ReaderFailure } from './PdfViewer';
import { usePdfViewer } from './useViewer';
import PassagesPanel, { type PassageKeeping } from './PassagesPanel';
import { AllNotes, NotesBar, PageNotes, useOrphans } from './HighlightsRail';
import { useWide } from './useWide';
import { useHighlights } from './useHighlights';
import type { ReaderSelection, SelectionAction, ViewerHighlight } from './PdfViewer';
import { pageText, quoteKey } from '@/lib/rmh-research/passages/anchor';
import type { Passage } from '@/lib/rmh-research/passages';
import type { HighlightView } from '@/lib/rmh-research/highlights.contract';
import type { ReaderApi } from './usePassages';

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

/** No copy the site can open: one sentence, and where to read it instead. */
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
  const primary: ReactNode =
    reason === 'licence' && direct ? (
      <Act primary href={direct} external>
        {t('rr-rd-read-at-host', { defaultValue: 'Read the free copy' })}
      </Act>
    ) : reason === 'unreachable' || reason === 'network' ? (
      <Act primary onClick={onRetry}>
        {t('rr-retry', { defaultValue: 'Try again' })}
      </Act>
    ) : reason === 'too-large' && direct ? (
      <Act primary href={direct} external>
        {t('rr-rdg-download', { defaultValue: 'Download it' })}
      </Act>
    ) : (reason === 'not-pdf' || reason === 'broken') && direct ? (
      <Act primary href={direct} external>
        {t('rr-rd-try-direct', { defaultValue: 'Try the PDF at its host' })}
      </Act>
    ) : null;
  const acts = (
    <ActLine>
      {primary}
      {landing && landing !== direct ? (
        <Act primary={!primary} href={landing} external>
          {t('rr-wk-landing', { defaultValue: 'Publisher page' })}
        </Act>
      ) : null}
      <Act to="/rmh-research/read" search={{ own: 1 }}>{t('rr-rd-open-own', { defaultValue: 'Open a PDF you have' })}</Act>
    </ActLine>
  );
  // No copy known or allowed is an answer, not a fault; the rest did not load.
  return reason === 'none' || reason === 'licence' ? (
    <Empty act={acts}>{sentence[reason]}</Empty>
  ) : (
    <div className="pp-failed" role="alert">
      <p>{sentence[reason]}</p>
      {acts}
    </div>
  );
}

/** A fault with one act: the index did not answer, the copy could not be fetched, the reader did not load. */
function Fault({ onRetry, children }: { onRetry: () => void; children: ReactNode }) {
  const { t } = useTranslation('c-rmh-research');
  return (
    <div className="pp-failed" role="alert">
      <p>{children}</p>
      <ActLine>
        <Act primary onClick={onRetry}>
          {t('rr-retry', { defaultValue: 'Try again' })}
        </Act>
      </ActLine>
    </div>
  );
}

/** One fold above the pages: a native `details`, so the keyboard and a screen reader have it without script. */
function Fold({ id, label, open, onToggle, children }: { id: string; label: ReactNode; open: boolean; onToggle: (open: boolean) => void; children: ReactNode }) {
  return (
    <details className="rd-fold" id={id} open={open} data-rd-tool-open={open ? '' : undefined} onToggle={(e) => onToggle(e.currentTarget.open)}>
      <summary className="rd-fold-summary">{label}</summary>
      <div className="rd-fold-body">{children}</div>
    </details>
  );
}

type FoldName = 'cite' | 'notes' | 'passages';

export default function ReaderPage() {
  const { t } = useTranslation('c-rmh-research');
  const { paperId } = route.useParams();
  const work = useQuery(workQueryOptions(paperId));
  const prep = useQuery(preparePdfQueryOptions(paperId));
  const saved = useSavedPaper(work.data?.work.id);
  const local = useBrowserKeep(work.data?.work.id);
  const [localPage, rememberLocal] = useLocalPage(paperId);
  const [failure, setFailure] = useState<ReaderFailure | null>(null);
  const viewer = usePdfViewer();
  const wide = useWide();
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
  const download = { href: pdfFileUrl(paperId), name: `${paperId.replace(/[^A-Za-z0-9]+/g, '-')}.pdf` };

  // ── the folds above the pages: which is open, and bringing one to the reader ──
  const [open, setOpen] = useState<Record<FoldName, boolean>>({ cite: false, notes: false, passages: false });
  const setFold = useCallback((name: FoldName, on: boolean) => setOpen((o) => (o[name] === on ? o : { ...o, [name]: on })), []);
  const [bring, setBring] = useState<{ n: number; name: FoldName } | null>(null);
  useEffect(() => {
    if (!bring) return;
    const el = document.getElementById(`rd-fold-${bring.name}`);
    el?.scrollIntoView({ block: 'start', behavior: 'auto' });
    el?.querySelector<HTMLElement>('summary')?.focus({ preventScroll: true });
  }, [bring]);
  const showFold = (name: FoldName) => {
    setFold(name, true);
    setBring((b) => ({ n: (b?.n ?? 0) + 1, name }));
  };

  // ── the member's highlights ──
  const hl = useHighlights(w?.id);
  const signIn = useSignInHref();
  const [editing, setEditing] = useState<string | null>(null);
  const [activeHl, setActiveHl] = useState<string | null>(null);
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
            // beside its page on a wide sheet; in the Notes fold on a phone. The note field takes the caret.
            setEditing(item.id);
            setActiveHl(item.id);
            if (!wide) setFold('notes', true);
          });
        },
      },
    ];
  }, [hl, signIn, t, wide, setFold]);

  const placard = (
    <SheetRecord
      kind={t('pp-rd-kind-paper', { defaultValue: 'Paper' })}
      title={
        w ? (
          <bdi dir="auto">{w.title}</bdi>
        ) : (
          <span className="pp-vh">{t('pp-rd-title-loading', { defaultValue: 'Reading' })}</span>
        )
      }
      typed={
        w
          ? [w.venue, w.year].filter(Boolean).map((part, i) => (
              <Fragment key={i}>
                {i ? ' · ' : null}
                <bdi dir="auto">{part}</bdi>
              </Fragment>
            ))
          : null
      }
      first={
        w ? (
          <Act primary to="/rmh-research/paper/$paperId" params={{ paperId: w.id }}>
            {t('pp-rd-paper-page', { defaultValue: 'The paper’s page' })}
          </Act>
        ) : undefined
      }
    />
  );

  const notice = w ? <NoticeBanner work={w} compact /> : null;

  let state: ReactNode;
  if (work.isError && !w) {
    state = <Fault onRetry={() => void work.refetch()}>{t('rr-rdg-work-error', { defaultValue: 'The index did not answer for this paper.' })}</Fault>;
  } else if (goneReason) {
    state = (
      <Gone
        work={w}
        reason={goneReason}
        hostUrl={hostUrl}
        onRetry={() => {
          setFailure(null);
          void prep.refetch();
        }}
      />
    );
  } else if (prep.isError) {
    state = <Fault onRetry={() => void prep.refetch()}>{t('rr-rdg-prep-error', { defaultValue: 'The copy could not be fetched just now.' })}</Fault>;
  } else if (viewer.failed && !viewer.Viewer) {
    state = <Fault onRetry={viewer.retry}>{t('rr-rd-chunk-failed', { defaultValue: 'The reader did not load. Check the connection and try again.' })}</Fault>;
  } else if (!(ready && viewer.Viewer && w)) {
    state = <Loading lines={4} label={ready ? t('pp-rd-opening', { defaultValue: 'Opening the PDF' }) : t('pp-rd-fetching', { defaultValue: 'Fetching the free copy' })} />;
  } else {
    state = null;
  }

  if (state !== null || !(w && rec && viewer.Viewer)) {
    return (
      <SheetBody>
        <div className="rd">
          {placard}
          {notice}
          <div className="rd-state">{state}</div>
        </div>
      </SheetBody>
    );
  }

  return (
    <SheetBody>
      <ReaderBody
        Viewer={viewer.Viewer}
        work={w}
        rec={rec}
        source={source}
        initialPage={initialPage}
        onPage={onPage}
        download={download}
        onFailure={setFailure}
        placard={
          <>
            {placard}
            {notice}
          </>
        }
        hl={hl}
        editing={editing}
        setEditing={setEditing}
        activeHl={activeHl}
        setActiveHl={setActiveHl}
        viewerHighlights={viewerHighlights}
        selectionActions={selectionActions}
        open={open}
        setFold={setFold}
        showFold={showFold}
        wide={wide}
      />
    </SheetBody>
  );
}

/** The reader once the copy is open: the strip's Cite and Keep, the folds, and the marks beside the pages. */
function ReaderBody(props: {
  Viewer: NonNullable<ReturnType<typeof usePdfViewer>['Viewer']>;
  work: Work;
  rec: CiteRecord;
  source: { kind: 'url'; url: string };
  initialPage: number | undefined;
  onPage: (n: number) => void;
  download: { href: string; name: string };
  onFailure: (k: ReaderFailure) => void;
  placard: ReactNode;
  hl: ReturnType<typeof useHighlights>;
  editing: string | null;
  setEditing: (id: string | null) => void;
  activeHl: string | null;
  setActiveHl: (id: string | null) => void;
  viewerHighlights: ViewerHighlight[];
  selectionActions: SelectionAction[];
  open: Record<FoldName, boolean>;
  setFold: (name: FoldName, on: boolean) => void;
  showFold: (name: FoldName) => void;
  wide: boolean;
}) {
  const { Viewer, work: w, rec, hl, editing, setEditing, setActiveHl, open, setFold, showFold } = props;
  const { t } = useTranslation('c-rmh-research');
  const [api, setApi] = useState<ReaderApi | null>(null);
  const orphans = useOrphans(api, hl.items);
  const marks = (a: ReaderApi) => ({
    api: a,
    hl,
    orphans,
    editing,
    onEdit: setEditing,
    onShow: (h: HighlightView) => {
      setActiveHl(h.id);
      a.goTo(h.page);
    },
  });

  const keeping = useMemo<PassageKeeping | undefined>(
    () =>
      hl.member
        ? {
            kept: (p: Passage) => hl.items.some((h) => h.page === p.page && quoteKey(h.exact) === quoteKey(p.text)),
            keep: (p: Passage) => {
              if (!api) return;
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
    [hl, api],
  );

  return (
    <Viewer
      source={props.source}
      title={w.title}
      initialPage={props.initialPage}
      onPage={props.onPage}
      intro={props.placard}
      lead={
        <Link to="/rmh-research/paper/$paperId" params={{ paperId: w.id }} className="rd-lead">
          <bdi dir="auto">{w.title}</bdi>
        </Link>
      }
      trail={
        <>
          <Act onClick={() => showFold('cite')}>{t('rr-rdk-cite', { defaultValue: 'Cite' })}</Act>
          <KeepButton workId={w.id} rec={rec} />
        </>
      }
      download={props.download}
      quoteSource={(n) => quoteSourceFor(rec, n)}
      onFailure={props.onFailure}
      selectionActions={props.selectionActions}
      highlights={props.viewerHighlights}
      activeHighlight={editing ?? props.activeHl}
      onApi={setApi}
      // no notes column (and the leaf centred) until the reader has marked something
      notesFor={props.viewerHighlights.length ? (page, a) => <PageNotes page={page} {...marks(a)} /> : undefined}
      folds={(a, wide) => {
        return (
          <>
            <Fold id="rd-fold-cite" label={t('rr-rdk-cite', { defaultValue: 'Cite' })} open={open.cite} onToggle={(o) => setFold('cite', o)}>
              <CitePanel rec={rec} bare />
            </Fold>
            <Fold
              id="rd-fold-passages"
              label={t('rr-ps-title', { defaultValue: 'Key passages' })}
              open={open.passages}
              onToggle={(o) => setFold('passages', o)}
            >
              <PassagesPanel
                api={a}
                paperKey={w.id}
                quoteSource={(n) => quoteSourceFor(rec, n)}
                keeping={keeping}
                followupsFor={/^W\d{2,12}$/.test(w.id) ? w.id : undefined}
              />
            </Fold>
            {wide ? (
              <div className="rd-fold rd-fold--bar">
                <NotesBar hl={hl} />
              </div>
            ) : (
              <Fold
                id="rd-fold-notes"
                label={t('pp-rd-notes', { defaultValue: 'Notes, {{n}}', n: hl.items.length })}
                open={open.notes}
                onToggle={(o) => setFold('notes', o)}
              >
                <NotesBar hl={hl} />
                <AllNotes {...marks(a)} />
              </Fold>
            )}
          </>
        );
      }}
    />
  );
}
