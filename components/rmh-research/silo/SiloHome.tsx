/**
 * /rmh-research, the silo: the page around the room (silo-scene.ts, loaded on idle) and the same room as a
 * document. Six section sheets are the site's sections, each with up to twelve record sheets, one blank
 * sheet takes the search, and a row of six leads to the secondary pages.
 *
 * The document is the page until the room has drawn its first frame: on the server, while three.js loads,
 * with no WebGL or WebGL drawn in software, on a weak device (lib/low-end.ts) and after a lost context. Once
 * the room runs, the same elements stay in the accessibility tree and the tab order, out of sight until a key brings focus to one
 * (silo.css), and the room turns to the sheet that element stands for.
 *
 * This file owns words, data, routing and the search text. The scene owns the picture, the camera and the
 * pointer (silo-types.ts). Cost here: no frame loop; one keydown listener, three observers and the queries
 * named below. The register and the library are asked for on idle, never in the route loader.
 */
import { useEffect, useRef, useState, type FocusEvent, type FormEvent, type ReactNode } from 'react';
import { Link, useNavigate } from '@tanstack/react-router';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import { useSession } from '@/components/Providers';
import { motionStill } from '@/lib/appearance/prefs';
import { detectSoftRender, isLowEndCapability } from '@/lib/low-end';
import { libraryPageQueryOptions } from '@/lib/rmh-research/library.queries';
import { pulseQueryOptions, registerQueryOptions, searchQueryOptions, workQueryOptions } from '@/lib/rmh-research/scholar.queries';
import type { Work } from '@/lib/rmh-research/scholar/types';
import { useFieldNames } from '../labels';
import { formatFigure } from '../notation';
import { paperLink } from '../paper-link';
import { KeepButton, useBrowserKeep, useBrowserKeeps, useSavedPaper } from '../SaveControl';
import {
  belowEntries,
  fieldEntries,
  isReaderAddress,
  libraryEntries,
  readerEntries,
  readingActions,
  readingBody,
  registerEntries,
  rindexEntries,
  searchEntries,
  SILO_LIST,
  SILO_SECTIONS,
  type ReadingActionId,
  type SearchAnswer,
  type SiloEntry,
  type SiloPageId,
  type SiloTarget,
  type SiloWords,
} from './silo-data';
import type {
  CreateSiloScene,
  SiloAction,
  SiloBlock,
  SiloFacing,
  SiloOptions,
  SiloPalette,
  SiloRecord,
  SiloScene,
  SiloSearch,
  SiloSection,
} from './silo-types';

const PAGE_TO = {
  search: '/rmh-research/search',
  fields: '/rmh-research/fields',
  register: '/rmh-research/authors',
  rindex: '/rmh-research/r-index',
  reader: '/rmh-research/read',
  library: '/rmh-research/library',
  topics: '/rmh-research/topics',
  sources: '/rmh-research/sources',
  credits: '/rmh-research/credits',
  psychology: '/rmh-research/psychology',
  'feature-leak': '/rmh-research/reports/feature-leak',
  optimization: '/rmh-research/reports/optimization',
} as const satisfies Record<SiloPageId, string>;

/** The longest question the search page takes (`parseResearchSearch`). */
const QUERY_MAX = 300;

/** A phone gets the weaker picture: a coarse pointer on a small screen. */
function isPhone(): boolean {
  return window.matchMedia('(pointer: coarse)').matches && Math.min(window.innerWidth, window.innerHeight) < 600;
}

/**
 * The colours and face of the sheets in the room, read from the canvas. They are light paper under dark ink in Day
 * and Night alike (owner, 2026-12-17): silo.css pins the `--silo-sheet-*` group on the canvas, out of the themes'
 * reach. The document's own sheets still follow the theme.
 */
function readPalette(el: Element): SiloPalette {
  const cs = getComputedStyle(el);
  const v = (name: string) => cs.getPropertyValue(name).trim();
  return {
    paper: v('--silo-sheet-paper') || '#fbfbf8',
    ink: v('--silo-sheet-ink') || '#141414',
    muted: v('--silo-sheet-ink2') || '#565652',
    rule: v('--silo-sheet-rule') || '#82827d',
    font: v('--rr-text') || cs.fontFamily,
  };
}

const readDir = (): 'ltr' | 'rtl' => (document.documentElement.dir === 'rtl' ? 'rtl' : 'ltr');

/** A sheet that leaves the page, as a real link. A paper that reads on the wall is a button, drawn by the list. */
type OnFocus = (e: FocusEvent<HTMLElement>) => void;

function SheetLink({ target, className, onFocus, children }: { target: SiloTarget; className: string; onFocus?: OnFocus; children: ReactNode }) {
  const rest = { className, onFocus };
  switch (target.kind) {
    case 'field':
      return (
        <Link to="/rmh-research/fields/$fieldId" params={{ fieldId: target.slug }} {...rest}>
          {children}
        </Link>
      );
    case 'researcher':
      return (
        <Link to="/rmh-research/authors/$authorId" params={{ authorId: target.id }} {...rest}>
          {children}
        </Link>
      );
    case 'rindex':
      return (
        <Link to="/rmh-research/r-index" search={{ id: target.id }} {...rest}>
          {children}
        </Link>
      );
    case 'reader':
      return (
        <Link to="/rmh-research/read/$paperId" params={{ paperId: target.workId }} {...rest}>
          {children}
        </Link>
      );
    case 'search':
      return (
        <Link to="/rmh-research/search" search={{ q: target.q }} {...rest}>
          {children}
        </Link>
      );
    case 'page':
      return (
        <Link to={PAGE_TO[target.page]} {...rest}>
          {children}
        </Link>
      );
    case 'paper':
      return <PaperLink workId={target.workId} {...rest}>{children}</PaperLink>;
    case 'external':
      return (
        <a href={target.href} rel="noopener noreferrer" {...rest}>
          {children}
        </a>
      );
  }
}

/** A link to a paper's own page, through `paperLink`, so a DOI never lands in the `$paperId` segment. */
function PaperLink({ workId, landingUrl, className, onFocus, children }: { workId: string; landingUrl?: string | null; className: string; onFocus?: OnFocus; children: ReactNode }) {
  const link = paperLink(workId, landingUrl);
  if (!link) return null;
  if (link.kind === 'external') {
    return (
      <a href={link.href} rel="noopener noreferrer" className={className} onFocus={onFocus}>
        {children}
      </a>
    );
  }
  return link.to === '/rmh-research/paper/doi/$' ? (
    <Link to={link.to} params={link.params} className={className} onFocus={onFocus}>
      {children}
    </Link>
  ) : (
    <Link to={link.to} params={link.params} className={className} onFocus={onFocus}>
      {children}
    </Link>
  );
}

function Face({ record }: { record: SiloRecord }) {
  return (
    <>
      <span className="silo-kind">{record.kind}</span>
      <bdi dir="auto" className="silo-title">
        {record.title}
      </bdi>
      {record.meta ? (
        <bdi dir="auto" className="silo-meta">
          {record.meta}
        </bdi>
      ) : null}
      {record.note ? <span className="silo-note">{record.note}</span> : null}
    </>
  );
}

export default function SiloHome() {
  const { t, i18n } = useTranslation('c-rmh-research');
  const navigate = useNavigate();
  const qc = useQueryClient();
  const { data: session } = useSession();
  const signedIn = !!session;
  const names = useFieldNames();

  const rootRef = useRef<HTMLDivElement | null>(null);
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const inputRef = useRef<HTMLInputElement | null>(null);
  const headRef = useRef<HTMLHeadingElement | null>(null);
  /** True when the answer on its way was asked for from the keyboard: focus goes to the records when it lands. */
  const focusRef = useRef(false);
  const sceneRef = useRef<SiloScene | null>(null);
  /** What the scene last drew, one string per section, so a render that changed nothing sends nothing. */
  const sentRef = useRef<string[]>([]);
  /** The record ids behind each of those, to tell new sheets from the same sheets with a word changed. */
  const idsRef = useRef<string[]>([]);
  const dropRef = useRef(false);
  const turnRef = useRef(0);

  // flat: the document is the page. scene: the room has drawn, and the document is out of sight until focused.
  const [mode, setMode] = useState<'flat' | 'scene'>('flat');
  // 0 is the ring at eye level; 1 to 6 are the sections above it.
  const [level, setLevel] = useState(0);
  // The section whose records the document lists: the last one visited.
  const [shown, setShown] = useState(0);
  const [open, setOpen] = useState<SiloEntry | null>(null);
  const [text, setText] = useState('');
  const [active, setActive] = useState(false);
  const [busy, setBusy] = useState(false);
  const [answer, setAnswer] = useState<SearchAnswer | null>(null);
  const [lazy, setLazy] = useState(false);

  // ── data ──
  const pulse = useQuery(pulseQueryOptions());
  const register = useQuery({ ...registerQueryOptions(undefined, 1), enabled: lazy });
  const library = useQuery({ ...libraryPageQueryOptions({ limit: SILO_LIST }), enabled: lazy && signedIn });
  const keeps = useBrowserKeeps();
  const workId = open?.target.kind === 'paper' ? open.target.workId : '';
  const work = useQuery({ ...workQueryOptions(workId), enabled: !!workId });
  const paper: Work | null = workId && work.data ? work.data.work : null;
  // The sheet's own address until the paper has loaded and says its own.
  const keepId = paper?.id ?? (workId || undefined);
  const saved = useSavedPaper(keepId);
  const local = useBrowserKeep(keepId);
  const kept = saved.signedIn ? !!saved.item : !!local;
  // SaveControl's button takes no press while the account's saved item loads.
  const keepReady = !saved.signedIn || !saved.loading;

  // ── words ──
  const fig = (n: number) => formatFigure(n, i18n.language);
  const sectionName = {
    search: t('rr-nav-search', { defaultValue: 'Search' }),
    fields: t('rr-nav-fields', { defaultValue: 'Fields' }),
    register: t('rr-nav-register', { defaultValue: 'Register' }),
    rindex: t('rr-nav-rindex', { defaultValue: 'r-index' }),
    reader: t('rr-nav-reader', { defaultValue: 'Reader' }),
    library: t('rr-nav-library', { defaultValue: 'Library' }),
  };
  const sectionLine = {
    search: t('rr-silo-line-search', { defaultValue: 'Papers and researchers in every field' }),
    fields: t('rr-fl-h1', { defaultValue: '26 fields in four domains' }),
    register: t('rr-silo-line-register', { defaultValue: 'Researchers with a measured r-index' }),
    rindex: t('rr-silo-line-rindex', { defaultValue: 'How far a researcher’s work travelled' }),
    reader: t('rr-silo-line-reader', { defaultValue: 'Papers free to read on this site' }),
    library: t('rr-silo-line-library', { defaultValue: 'The papers you keep' }),
  };
  const words: SiloWords = {
    paper: t('rr-kind-paper', { defaultValue: 'Paper' }),
    researcher: t('rr-rg-name', { defaultValue: 'Researcher' }),
    field: t('rr-cp-field-label', { defaultValue: 'Field' }),
    page: t('rr-silo-kind-page', { defaultValue: 'Page' }),
    report: t('rr-silo-kind-report', { defaultValue: 'Report' }),
    search: sectionName.search,
    rindex: sectionName.rindex,
    untitled: t('rr-untitled', { defaultValue: 'Untitled' }),
    etAl: t('rr-et-al', { defaultValue: 'et al.' }),
    nothing: t('rr-sr-none', { defaultValue: 'Nothing matched.' }),
    failed: t('rr-sx-error', { defaultValue: 'The index did not answer. Nothing is cached for this question.' }),
    summary: t('rr-silo-summary', { defaultValue: 'Summary' }),
    noSummary: t('rr-wk-no-abstract', { defaultValue: 'The sources hold no abstract for this paper.' }),
    authors: t('rr-pi-authors', { defaultValue: 'Authors' }),
    topics: t('rr-wk-topics', { defaultValue: 'Topics' }),
    openPaper: t('rr-silo-open-paper', { defaultValue: 'Open paper' }),
    readHere: t('rr-xrow-read', { defaultValue: 'Read here' }),
    keep: t('rr-keep', { defaultValue: 'Keep' }),
    kept: t('rr-keep-kept-word', { defaultValue: 'Kept' }),
    pageName: {
      search: t('rr-sr-title', { defaultValue: 'Search the index' }),
      fields: sectionLine.fields,
      register: t('rr-rg-h1', { defaultValue: 'The register' }),
      rindex: t('rr-rx-h1', { defaultValue: 'The r-index' }),
      reader: t('rr-rd-local-title', { defaultValue: 'Read a PDF you have' }),
      library: t('rr-lib-title', { defaultValue: 'Library' }),
      topics: t('rr-tp-h', { defaultValue: 'Papers on a topic' }),
      sources: t('rr-sources-title', { defaultValue: 'Where the data comes from' }),
      credits: t('rr-cr-title', { defaultValue: 'What others made' }),
      psychology: t('rr-nav-psychology', { defaultValue: 'Psychology' }),
      'feature-leak': t('rr-foot-leak', { defaultValue: 'The feature leak' }),
      optimization: t('rr-foot-speed', { defaultValue: 'Speed and optimization' }),
    },
    fieldName: (id) => names.field(id),
    articles: (count) =>
      t('rr-silo-articles', { defaultValue_one: '{{n}} article', defaultValue: '{{n}} articles', count, n: fig(count) }),
    rValue: (r) => t('rr-silo-r-value', { defaultValue: 'r = {{r}}', r: fig(r) }),
    allResults: (q) => t('rr-silo-all-results', { defaultValue: 'All results for {{q}}', q }),
  };
  // The name: the document's h1, and the paint on the room's wall.
  const siteName = t('lk-crumb-home', { defaultValue: 'RMH Research' });
  // One request for papers is sent. A researcher is found by ORCID or OpenAlex id, which the index resolves.
  const searchLabel = t('rr-silo-search-label', { defaultValue: 'Search papers' });
  const failedWork = t('rr-wk-source-down', { defaultValue: 'The indexes did not answer. Try again in a minute.' });

  // ── the room's contents ──
  const lists: Record<(typeof SILO_SECTIONS)[number], SiloEntry[]> = {
    search: searchEntries(pulse.data, answer, words),
    fields: fieldEntries(pulse.data, words),
    register: registerEntries(register.data?.entries, words),
    rindex: rindexEntries(register.data?.entries, words),
    reader: readerEntries(pulse.data, words),
    library: libraryEntries(signedIn ? (library.data ? { saved: library.data.items } : null) : { keeps }, words),
  };
  const entries = SILO_SECTIONS.map((id) => lists[id]);
  const below = belowEntries(words);
  const sections: SiloSection[] = SILO_SECTIONS.map((id, i) => ({
    id,
    name: sectionName[id],
    line: sectionLine[id],
    records: (entries[i] ?? []).map((e) => e.record),
  }));
  const search: SiloSearch = {
    active,
    text,
    label: sectionName.search,
    ...(busy ? { busy: t('rr-silo-searching', { defaultValue: 'Searching' }) } : {}),
  };
  const body: SiloBlock[] | null = paper
    ? readingBody(paper, words)
    : workId && work.isError
      ? [{ heading: words.summary, text: failedWork }]
      : null;
  // Before the paper loads the sheet already has the actions that need only its address: its page and Keep.
  const offered: (SiloAction & { id: ReadingActionId })[] = paper
    ? readingActions(paper, kept, words)
    : workId
      ? [
          ...(paperLink(workId) ? [{ id: 'open' as const, label: words.openPaper }] : []),
          { id: 'keep' as const, label: kept ? words.kept : words.keep },
        ]
      : [];
  // The room draws Keep once the button under it can be pressed. The document always has the button itself.
  const actions = keepReady ? offered : offered.filter((a) => a.id !== 'keep');
  // What the search came to, for the status line under the field.
  const hits = answer ? lists.search.filter((e) => e.target.kind !== 'search').length : 0;
  const said =
    search.busy ??
    (!answer
      ? ''
      : answer.failed || !answer.data
        ? words.failed
        : hits > 0
          ? t('rr-silo-found', { defaultValue_one: '{{n}} result', defaultValue: '{{n}} results', count: hits, n: fig(hits) })
          : answer.data.kind === 'works' && answer.data.pending.length > 0
            ? t('rr-silo-still-answering', { defaultValue: 'The indexes are still answering.' })
            : words.nothing);

  const find = (id: string): { entry: SiloEntry; section: number } | null => {
    for (const [section, list] of entries.entries()) {
      const entry = list.find((e) => e.record.id === id);
      if (entry) return { entry, section };
    }
    const entry = below.find((e) => e.record.id === id);
    return entry ? { entry, section: -1 } : null;
  };

  // ── routing ──
  const toPaper = (id: string, landingUrl?: string | null) => {
    const link = paperLink(id, landingUrl);
    if (!link) return;
    if (link.kind === 'external') window.location.assign(link.href);
    else if (link.to === '/rmh-research/paper/doi/$') void navigate({ to: link.to, params: link.params });
    else void navigate({ to: link.to, params: link.params });
  };
  const go = (target: SiloTarget) => {
    switch (target.kind) {
      case 'paper':
        return toPaper(target.workId);
      case 'reader':
        return void navigate({ to: '/rmh-research/read/$paperId', params: { paperId: target.workId } });
      case 'researcher':
        return void navigate({ to: '/rmh-research/authors/$authorId', params: { authorId: target.id } });
      case 'rindex':
        return void navigate({ to: '/rmh-research/r-index', search: { id: target.id } });
      case 'field':
        return void navigate({ to: '/rmh-research/fields/$fieldId', params: { fieldId: target.slug } });
      case 'page':
        return void navigate({ to: PAGE_TO[target.page] });
      case 'search':
        return void navigate({ to: '/rmh-research/search', search: { q: target.q } });
      case 'external':
        return window.location.assign(target.href);
    }
  };

  // ── what the reader does ──
  const toLevel = (next: number) => {
    const n = Math.max(0, Math.min(SILO_SECTIONS.length, next));
    setLazy(true);
    setOpen(null);
    setLevel(n);
    if (n > 0) setShown(n - 1);
    sceneRef.current?.setLevel(n);
  };
  const read = (entry: SiloEntry | null) => {
    setOpen(entry);
    if (entry) sceneRef.current?.read(entry.record.id);
    else sceneRef.current?.unread();
  };
  /** `byKey`: Escape in the field. In the document the field keeps focus; in the room it goes to the records. */
  const cancelSearch = (byKey = false) => {
    turnRef.current += 1;
    focusRef.current = false;
    setBusy(false);
    setActive(false);
    if (!byKey) inputRef.current?.blur();
    else if (mode === 'scene') headRef.current?.focus({ preventScroll: true });
  };
  const openSearch = (first?: string) => {
    const input = inputRef.current;
    if (!input) return;
    setOpen(null);
    sceneRef.current?.unread();
    if (first !== undefined) setText(first);
    setActive(true);
    input.focus({ preventScroll: true });
  };
  const runSearch = async (raw: string) => {
    const q = raw.trim().slice(0, QUERY_MAX);
    if (!q) return cancelSearch();
    const turn = (turnRef.current += 1);
    // Asked from the field or its button, so focus has somewhere to go when the field lets go of it.
    const at = document.activeElement;
    focusRef.current = !!at && at !== document.body && !!inputRef.current?.form?.contains(at);
    setBusy(true);
    let next: SearchAnswer;
    try {
      next = { q, data: await qc.fetchQuery(searchQueryOptions({ q })), failed: false };
    } catch {
      next = { q, data: null, failed: true };
    }
    // A later question, or Escape, took this one's place.
    if (turn !== turnRef.current) return;
    dropRef.current = true;
    setBusy(false);
    setActive(false);
    // The field lets go, so the arrow keys move the room again. Focus that was in the field goes to the records'
    // heading once they are drawn (the effect on `answer`); in the room the heading is never in sight.
    if (!focusRef.current) inputRef.current?.blur();
    setAnswer(next);
    setOpen(null);
    setShown(0);
    setLevel(1);
  };
  const onSubmit = (e: FormEvent) => {
    e.preventDefault();
    void runSearch(text);
  };
  const act = (actionId: string) => {
    if (!workId) return;
    if (actionId === 'open') toPaper(paper?.id ?? workId, paper?.locations.landingUrl);
    else if (actionId === 'read' && paper && isReaderAddress(paper.id)) void navigate({ to: '/rmh-research/read/$paperId', params: { paperId: paper.id } });
    // Keep is SaveControl's own button, in the document under this sheet: the room presses it, so there is one Keep.
    else if (actionId === 'keep') rootRef.current?.querySelector<HTMLButtonElement>('.silo-read .rr-keep-btn')?.click();
  };

  // The scene and the key handler are set up once and call whatever these are now.
  const live = { find, go, read, act, toLevel, openSearch, cancelSearch, sections, below, search, mode, open, active, level, siteName };
  const liveRef = useRef(live);
  liveRef.current = live;

  // ── the register and the library, once the page is idle ──
  useEffect(() => {
    const ric = typeof window.requestIdleCallback === 'function';
    const id = ric ? window.requestIdleCallback(() => setLazy(true), { timeout: 3000 }) : window.setTimeout(() => setLazy(true), 1200);
    return () => {
      if (ric) window.cancelIdleCallback(id);
      else window.clearTimeout(id);
    };
  }, []);

  // ── the room ──
  useEffect(() => {
    const root = rootRef.current;
    const canvas = canvasRef.current;
    if (!root || !canvas) return;
    // The weakest devices, a browser with no WebGL and one that draws WebGL in software keep the document. The site
    // remembers a software renderer for later visits (lib/low-end.ts); asking here gives the first visit the same page.
    if (isLowEndCapability() || detectSoftRender()) return;
    let cancelled = false;
    let scene: SiloScene | null = null;
    let ro: ResizeObserver | null = null;
    let io: IntersectionObserver | null = null;
    let mo: MutationObserver | null = null;
    let inView = true;
    const seen = () => scene?.setVisible(inView && !document.hidden);
    const unwatch = () => {
      ro?.disconnect();
      io?.disconnect();
      mo?.disconnect();
      ro = io = mo = null;
      document.removeEventListener('visibilitychange', seen);
    };
    const drop = () => {
      unwatch();
      scene?.dispose();
      scene = null;
      sceneRef.current = null;
      sentRef.current = [];
      idsRef.current = [];
      if (!cancelled) setMode('flat');
    };
    const start = async () => {
      try {
        const mod: { createSiloScene: CreateSiloScene } = await import('./silo-scene');
        if (cancelled) return;
        const now = liveRef.current;
        let still = motionStill();
        const options: SiloOptions = {
          name: now.siteName,
          sections: now.sections,
          below: now.below.map((e) => e.record),
          palette: readPalette(canvas),
          search: now.search,
          still,
          dir: readDir(),
          lite: isPhone(),
          onRead: (record) => {
            const hit = record ? liveRef.current.find(record.id) : null;
            setOpen(hit && hit.entry.target.kind === 'paper' ? hit.entry : null);
            if (hit && hit.section >= 0) setShown(hit.section);
          },
          onGo: (record) => {
            const hit = liveRef.current.find(record.id);
            if (hit) liveRef.current.go(hit.entry.target);
          },
          onAction: (_record, actionId) => liveRef.current.act(actionId),
          onLevel: (n) => {
            setLazy(true);
            setLevel(n);
            if (n > 0) setShown(n - 1);
          },
          onSearchRequest: () => liveRef.current.openSearch(),
          onDismiss: () => {
            const at = liveRef.current;
            at.cancelSearch();
            // The scene asks from inside a click, a wheel tick or a drag and goes on with it once the blank sheet
            // is let go. React's state lands later, so the scene is told now.
            scene?.setSearch({ active: false, text: at.search.text, label: at.search.label });
            setOpen(null);
            scene?.unread();
          },
          onFirstFrame: () => {
            if (!cancelled) setMode('scene');
          },
          onLost: drop,
        };
        scene = mod.createSiloScene(canvas, options);
        sceneRef.current = scene;
        // A level or a paper chosen in the document while the room loaded: the room starts there.
        if (now.level > 0) scene.setLevel(now.level);
        if (now.open) scene.read(now.open.record.id);
        sentRef.current = now.sections.map((s) => JSON.stringify(s.records));
        idsRef.current = now.sections.map((s) => s.records.map((r) => r.id).join('\n'));
        ro = new ResizeObserver(() => scene?.resize());
        ro.observe(canvas);
        io = new IntersectionObserver(([e]) => {
          inView = !!e?.isIntersecting;
          seen();
        });
        io.observe(canvas);
        document.addEventListener('visibilitychange', seen);
        // The Still setting and the reading direction arrive as attribute changes on <html>, among many that are
        // neither. Two cheap reads tell them apart. The theme is not watched: the room's sheets are the same in all.
        let dir = readDir();
        mo = new MutationObserver(() => {
          const nextStill = motionStill();
          const nextDir = readDir();
          if (nextStill !== still) {
            still = nextStill;
            scene?.setStill(still);
          }
          if (nextDir !== dir) {
            dir = nextDir;
            scene?.setDir(dir);
          }
        });
        mo.observe(document.documentElement, { attributes: true });
        seen();
      } catch {
        // No context after all, or the chunk did not load: the document stays.
        drop();
      }
    };
    const ric = typeof window.requestIdleCallback === 'function';
    const idle = ric ? window.requestIdleCallback(() => void start(), { timeout: 1500 }) : window.setTimeout(() => void start(), 600);
    return () => {
      cancelled = true;
      if (ric) window.cancelIdleCallback(idle);
      else window.clearTimeout(idle);
      unwatch();
      scene?.dispose();
      sceneRef.current = null;
      sentRef.current = [];
      idsRef.current = [];
      setMode('flat');
    };
  }, []);

  // ── keep the room in step with the page ──
  const recordsKey = sections.map((s) => JSON.stringify(s.records));
  const belowKey = JSON.stringify(below.map((e) => e.record));
  const searchKey = JSON.stringify(search);
  const bodyKey = open && workId ? JSON.stringify([open.record.id, body, actions]) : '';
  const labelKey = JSON.stringify(sections.map((s) => ({ name: s.name, line: s.line })));
  useEffect(() => {
    const scene = sceneRef.current;
    // An answer that came while the document was the page is spent here: the room starts from the page as it is.
    const answered = dropRef.current;
    dropRef.current = false;
    if (!scene || mode !== 'scene') return;
    liveRef.current.sections.forEach((s, i) => {
      const key = JSON.stringify(s.records);
      if (sentRef.current[i] === key) return;
      const ids = s.records.map((r) => r.id).join('\n');
      // Sheets fall again for an answer to a question, and when the section at the eye gets other records. A list
      // that arrives for a section out of sight, or a word that changed on the same records, is drawn in place.
      const fall = i === 0 ? answered : liveRef.current.level === i + 1 && idsRef.current[i] !== ids;
      sentRef.current[i] = key;
      idsRef.current[i] = ids;
      scene.setRecords(i, s.records, fall);
    });
    if (answered) scene.setLevel(1);
    // recordsKey stands for the sections, which are rebuilt on every render.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [mode, recordsKey.join('\n'), answer]);
  useEffect(() => {
    if (mode === 'scene') sceneRef.current?.setBelow(liveRef.current.below.map((e) => e.record));
  }, [mode, belowKey]);
  useEffect(() => {
    if (mode === 'scene') sceneRef.current?.setSearch(liveRef.current.search);
  }, [mode, searchKey]);
  useEffect(() => {
    if (mode === 'scene') sceneRef.current?.setLabels(JSON.parse(labelKey) as { name: string; line: string }[]);
  }, [mode, labelKey]);
  useEffect(() => {
    if (mode === 'scene') sceneRef.current?.setName(siteName);
  }, [mode, siteName]);
  useEffect(() => {
    if (mode !== 'scene' || !bodyKey) return;
    const [id, blocks, acts] = JSON.parse(bodyKey) as [string, SiloBlock[] | null, SiloAction[]];
    if (blocks) sceneRef.current?.setBody(id, blocks, acts);
    else sceneRef.current?.setActions(id, acts);
  }, [mode, bodyKey]);

  // ── focus after an answer asked for from the keyboard ──
  useEffect(() => {
    if (!answer || !focusRef.current) return;
    focusRef.current = false;
    headRef.current?.focus({ preventScroll: mode === 'scene' });
    // Only a new answer moves focus.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [answer]);

  // ── the keyboard ──
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.defaultPrevented) return;
      const now = liveRef.current;
      const target = e.target instanceof Element ? e.target : null;
      const field = target?.closest('input, textarea, select, [contenteditable]:not([contenteditable="false"])') ?? null;
      if (field && field === inputRef.current) {
        if (e.key === 'Escape') {
          now.cancelSearch(true);
          e.preventDefault();
        }
        return;
      }
      // Keys typed into another field, or anywhere in a dialog, are not the room's.
      if (field || target?.closest('[role="dialog"], [role="alertdialog"], dialog')) return;
      const plain = !e.ctrlKey && !e.metaKey && !e.altKey;
      // In the room, typing anywhere starts the search with that character. The document has its field in sight.
      if (now.mode === 'scene' && plain && e.key.length === 1 && e.key !== ' ') {
        now.openSearch(e.key);
        e.preventDefault();
        return;
      }
      // The rest moves the room. In the document these keys scroll the page, as they always do.
      const scene = sceneRef.current;
      if (now.mode !== 'scene' || !scene || !plain) return;
      const reading = !!now.open;
      switch (e.key) {
        // A sheet held at the reader stays put: the room does not turn away from it.
        case 'ArrowLeft':
          if (reading) return;
          scene.turnBy(-1);
          break;
        case 'ArrowRight':
          if (reading) return;
          scene.turnBy(1);
          break;
        case 'ArrowUp':
          if (reading) scene.scrollRead(-0.25);
          else now.toLevel(now.level + 1);
          break;
        case 'ArrowDown':
          if (reading) scene.scrollRead(0.25);
          else now.toLevel(now.level - 1);
          break;
        case 'PageUp':
          if (!reading) return;
          scene.scrollRead(-0.9);
          break;
        case 'PageDown':
          if (!reading) return;
          scene.scrollRead(0.9);
          break;
        case 'Escape':
          if (!reading && !now.active) return;
          // Focus on one of the paper's actions goes back to its sheet, which stays in the document.
          target?.closest('.silo-read')?.parentElement?.querySelector<HTMLElement>('.silo-face')?.focus({ preventScroll: true });
          now.cancelSearch();
          now.read(null);
          break;
        default:
          return;
      }
      e.preventDefault();
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, []);

  const current = entries[shown] ?? [];
  const shownId = SILO_SECTIONS[shown] ?? 'search';
  // Keyboard focus on a mirrored sheet turns the room to that sheet, so a sighted keyboard reader sees where they are.
  const faceOn =
    (to: SiloFacing): OnFocus =>
    (e) => {
      if (mode === 'scene' && e.currentTarget.matches(':focus-visible')) sceneRef.current?.face(to);
    };
  // Focus on an open paper's action brings the head of its sheet back, where the same actions are drawn.
  const onActsFocus = () => {
    if (mode === 'scene') sceneRef.current?.scrollRead(-99);
  };

  return (
    <div ref={rootRef} className="silo" data-mode={mode}>
      <canvas
        ref={canvasRef}
        className="silo-canvas"
        aria-hidden="true"
        // A press in the room does not take focus from the search field: after a tap the browser's own mouse events
        // arrive late and would close the blank sheet the tap had just opened. The scene reports what was pressed.
        onMouseDown={(e) => e.preventDefault()}
        // It does put away a strip that a key had brought up.
        onPointerDown={() => {
          const at = document.activeElement;
          if (at instanceof HTMLElement && at !== inputRef.current && rootRef.current?.contains(at)) at.blur();
        }}
      />
      <div className="silo-page">
        <h1 className="silo-name">{siteName}</h1>

        <nav className="silo-secs" aria-label={t('rr-sections', { defaultValue: 'Sections' })}>
          <ul>
            {sections.map((s, i) => (
              <li key={s.id}>
                <button
                  type="button"
                  className="silo-sec"
                  aria-current={shown === i ? 'true' : undefined}
                  onFocus={faceOn({ kind: 'section', index: i })}
                  onClick={() => toLevel(i + 1)}
                >
                  <span className="silo-sec-name">{s.name}</span>
                  <span className="silo-sec-line">{s.line}</span>
                </button>
              </li>
            ))}
          </ul>
        </nav>

        <form className="silo-ask" role="search" onSubmit={onSubmit} aria-busy={busy}>
          <label htmlFor="silo-q">{searchLabel}</label>
          <div className="silo-ask-row">
            <input
              ref={inputRef}
              id="silo-q"
              type="search"
              name="q"
              value={text}
              maxLength={QUERY_MAX}
              autoComplete="off"
              autoCapitalize="off"
              spellCheck={false}
              enterKeyHint="search"
              onChange={(e) => {
                setText(e.target.value);
                setActive(true);
              }}
              onFocus={() => setActive(true)}
              onBlur={() => {
                if (!busy) setActive(false);
              }}
            />
            <button type="submit" className="rr-btn rr-btn--ink" disabled={busy}>
              {t('rr-search-go', { defaultValue: 'Search' })}
            </button>
          </div>
          <p className="silo-ask-said" role="status">
            {said}
          </p>
        </form>

        <section className="silo-recs" aria-labelledby="silo-recs-h">
          <h2 id="silo-recs-h" className="silo-recs-h" ref={headRef} tabIndex={-1}>
            {sectionName[shownId]}
          </h2>
          <p className="silo-recs-line">{answer && shownId === 'search' ? answer.q : sectionLine[shownId]}</p>
          <ul>
            {current.map((entry) => {
              const { record } = entry;
              const isOpen = open?.record.id === record.id;
              return (
                <li key={record.id} className="silo-sheet" data-open={isOpen ? '' : undefined}>
                  {record.open === 'read' ? (
                    <button
                      type="button"
                      className="silo-face"
                      aria-expanded={isOpen}
                      onFocus={faceOn({ kind: 'record', id: record.id })}
                      onClick={() => read(isOpen ? null : entry)}
                    >
                      <Face record={record} />
                    </button>
                  ) : (
                    <SheetLink target={entry.target} className="silo-face" onFocus={faceOn({ kind: 'record', id: record.id })}>
                      <Face record={record} />
                    </SheetLink>
                  )}
                  {isOpen ? (
                    <article className="silo-read" aria-live="polite" aria-busy={work.isPending}>
                      <h3 className="rr-vh">
                        <bdi dir="auto">{record.title}</bdi>
                      </h3>
                      {record.meta ? (
                        <p className="rr-vh">
                          <bdi dir="auto">{record.meta}</bdi>
                        </p>
                      ) : null}
                      {(body ?? []).map((block) => (
                        <section key={block.heading} className="silo-block">
                          <h4>{block.heading}</h4>
                          {block.text ? <p className="rr-src">{block.text}</p> : null}
                          {block.list ? (
                            <ul className="silo-block-list">
                              {block.list.map((item, n) => (
                                <li key={`${n}:${item}`}>
                                  <bdi dir="auto">{item}</bdi>
                                </li>
                              ))}
                            </ul>
                          ) : null}
                        </section>
                      ))}
                      {keepId ? (
                        <div className="silo-acts" onFocus={onActsFocus}>
                          {offered.map((a) =>
                            a.id === 'open' ? (
                              <PaperLink key={a.id} workId={keepId} landingUrl={paper?.locations.landingUrl} className="rr-btn rr-btn--ink">
                                {a.label}
                              </PaperLink>
                            ) : a.id === 'read' && isReaderAddress(keepId) ? (
                              <Link key={a.id} to="/rmh-research/read/$paperId" params={{ paperId: keepId }} className="rr-btn">
                                {a.label}
                              </Link>
                            ) : a.id === 'keep' ? (
                              <KeepButton key={a.id} workId={keepId} />
                            ) : null,
                          )}
                        </div>
                      ) : null}
                    </article>
                  ) : null}
                </li>
              );
            })}
          </ul>
        </section>

        <nav className="silo-below" aria-label={t('rr-silo-more', { defaultValue: 'More pages' })}>
          <ul>
            {below.map((entry) => (
              <li key={entry.record.id} className="silo-sheet">
                <SheetLink target={entry.target} className="silo-face" onFocus={faceOn({ kind: 'below', id: entry.record.id })}>
                  <Face record={entry.record} />
                </SheetLink>
              </li>
            ))}
          </ul>
        </nav>
      </div>
    </div>
  );
}
