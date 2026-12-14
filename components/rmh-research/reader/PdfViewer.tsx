/**
 * The reader's desk: the pages of one PDF as sheets on the bench, read top to bottom by scrolling the document
 * (mobile Safari folds its bars away only for document scroll).
 *
 * Each sheet is a canvas with pdf.js's text layer over it, so the words can be selected, copied and found. Only the
 * sheets near the screen hold a canvas; the rest are empty boxes of the right size, so a 400-page thesis costs what
 * a few pages cost. Nothing paints every frame: the page counter and the progress line move when a page crosses the
 * middle of the screen (an IntersectionObserver), not on scroll.
 *
 * The desk bar carries the contents, the page counter, zoom, find, dimming and the download; the paper card
 * (`aside`) sits in the right rail on wide screens and in a sheet on narrow ones.
 */
import { useCallback, useEffect, useId, useMemo, useRef, useState, type CSSProperties, type ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import { readString, writeString } from '@/lib/core/persist';
import { useArrival } from '../arrive';
import { Dock } from '../chrome';
import { CiteIcon } from '../icons';
import { formatFigure } from '../notation';
import { CloseSign, ContentsSign, DimSign, DownloadSign, FindSign, LessSign, MoreSign, PaperSign } from './signs';
import { foldText, loadPdfjs, openPdf, readOutline, type OutlineEntry, type PdfDocument, type PdfSource, type Pdfjs } from './pdfjs';
import { locateQuote, pageText, reanchor } from '@/lib/rmh-research/passages/anchor';
import type { PageItem, QuoteAt } from '@/lib/rmh-research/passages';
import Contents from './Contents';
import FoundHeadings from './FoundHeadings';
import { usePassages, type ReaderApi } from './usePassages';

export type ReaderFailure = 'password' | 'broken' | 'network';

/**
 * A passage the reader selected, anchored as the highlights API stores it: the page and offsets into the page's text
 * as the text layer joins it (the same join `pageText` gives for the page's items), and 32 characters of context
 * either side, from the page where each end sits.
 */
export interface ReaderSelection {
  text: string;
  page: number;
  startOffset: number;
  endPage: number;
  endOffset: number;
  prefix: string;
  suffix: string;
}

/** A button the selection popover shows after Copy as a quote. */
export interface SelectionAction {
  id: string;
  label: string;
  run: (sel: ReaderSelection) => void;
}

/** One of the reader's own highlights, painted where it is found on its page (or the page either side). */
export interface ViewerHighlight {
  id: string;
  page: number;
  startOffset: number;
  exact: string;
  prefix: string;
  suffix: string;
}

export interface PdfViewerProps {
  source: PdfSource;
  /** What the document is called, for labels. */
  title: string;
  /** The page to open at, 1-based. */
  initialPage?: number;
  /** Told when the page in the middle of the screen changes. */
  onPage?: (page: number, total: number) => void;
  /**
   * The paper card: the right rail on wide screens, a sheet on narrow ones. A function is given the reader's API (its
   * pages, their text items, and a way to show a passage where it sits), for panels that read the text.
   */
  aside?: ReactNode | ((api: ReaderApi) => ReactNode);
  asideLabel?: string;
  download?: { href: string; name: string } | null;
  /** How a copied quote names its source, given its page: "Doudna and Charpentier, 2014, p. 3". */
  quoteSource?: (page: number) => string;
  onFailure?: (kind: ReaderFailure) => void;
  /** More of the phone dock after the page field: the reader's Cite and Keep. */
  dock?: ReactNode;
  /** Bumped by the page (its head's Cite, the dock's Cite) to show the citation: in the rail, or the paper sheet. */
  citeRequest?: number;
  /** More of the selection popover: Highlight and Note, for a member reading a paper (a local file has none). */
  selectionActions?: readonly SelectionAction[];
  /** The member's highlights on this paper, painted in the pencil with an underline. */
  highlights?: readonly ViewerHighlight[];
  /** The highlight being read or edited in the rail, painted with a heavier underline. */
  activeHighlight?: string | null;
  /**
   * Bumped (a new `n`) to bring something in the aside to the reader: focused in the rail when the rail is drawn,
   * otherwise in the paper sheet, opened on it. `target` is a selector inside the aside.
   */
  asideRequest?: { n: number; target: string } | null;
}

const ZOOMS = [0.5, 0.67, 0.8, 0.9, 1, 1.1, 1.25, 1.5, 1.75, 2, 2.5, 3];
const DIM_KEY = 'rr-reader-dim';
/** Canvas pixels per page at most: under iOS Safari's 16.7M cap, with room for the canvases next to it. */
const MAX_CANVAS_PIXELS = 12_000_000;

interface Size {
  w: number;
  h: number;
}

interface Hit {
  page: number;
  /** Which match on its page, counted from the top. */
  nth: number;
  snippet: string;
}

type Status = { kind: 'loading' } | { kind: 'ready' } | { kind: 'failed'; why: ReaderFailure };

function errorKind(err: unknown): ReaderFailure {
  const name = (err as { name?: string } | null)?.name ?? '';
  if (name === 'PasswordException') return 'password';
  if (name === 'InvalidPDFException' || name === 'MissingPDFException') return 'broken';
  return 'network';
}

function nearestZoom(scale: number, dir: 1 | -1): number {
  if (dir > 0) return ZOOMS.find((z) => z > scale + 0.01) ?? ZOOMS[ZOOMS.length - 1]!;
  return [...ZOOMS].reverse().find((z) => z < scale - 0.01) ?? ZOOMS[0]!;
}

function isTyping(el: EventTarget | null): boolean {
  const n = el as HTMLElement | null;
  return !!n && (n.isContentEditable || /^(INPUT|TEXTAREA|SELECT)$/.test(n.tagName));
}

/** The page field: "Page 3 of 18", the number a field you can type a page into. On a phone it sits in the dock. */
function Pager({ page, total, onGo }: { page: number; total: number; onGo: (n: number) => void }) {
  const { t, i18n } = useTranslation('c-rmh-research');
  const id = useId();
  const [draft, setDraft] = useState<string | null>(null);
  return (
    <form
      className="rd-pager"
      onSubmit={(e) => {
        e.preventDefault();
        const n = Number.parseInt(draft ?? '', 10);
        if (Number.isFinite(n)) onGo(Math.min(Math.max(1, n), total));
        setDraft(null);
      }}
    >
      <label className="rd-pager-k" htmlFor={id}>
        {t('rr-rd-page-field', { defaultValue: 'Page' })}
      </label>
      <input
        id={id}
        className="rd-pager-input"
        inputMode="numeric"
        autoComplete="off"
        value={draft ?? String(page)}
        onChange={(e) => setDraft(e.target.value.replace(/[^\d]/g, '').slice(0, 5))}
        onFocus={(e) => e.target.select()}
        onBlur={() => setDraft(null)}
        size={Math.max(2, String(total).length)}
      />
      <span className="rd-pager-total">
        {t('rr-rd-page-of', { defaultValue: 'of' })} {total ? formatFigure(total, i18n.language) : '·'}
      </span>
    </form>
  );
}

/** A dialog sheet for narrow screens: the contents, or the paper card. `focus` picks what takes focus when it opens. */
function DeskSheet({ label, onClose, focus, children }: { label: string; onClose: () => void; focus?: string; children: ReactNode }) {
  const { t } = useTranslation('c-rmh-research');
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const prev = document.activeElement as HTMLElement | null;
    const target = (focus ? ref.current?.querySelector<HTMLElement>(focus) : null) ?? ref.current?.querySelector<HTMLElement>('button, a, input, select, textarea');
    target?.focus();
    if (focus && target) target.scrollIntoView({ block: 'start', behavior: 'auto' });
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') onClose();
    };
    window.addEventListener('keydown', onKey);
    return () => {
      window.removeEventListener('keydown', onKey);
      prev?.focus?.();
    };
  }, [onClose, focus]);
  return (
    <>
      <div className="rr-scrim" onClick={onClose} aria-hidden="true" />
      <div ref={ref} className="rr-sheet rd-sheet-dialog" role="dialog" aria-modal="true" aria-label={label}>
        <div className="rr-sheet-head">
          <p className="rd-sheet-title">
            <span className="rr-tee rr-tee--sm" aria-hidden="true" />
            {label}
          </p>
          <button type="button" className="rr-word" onClick={onClose}>
            <CloseSign />
            {t('rr-close', { defaultValue: 'Close' })}
          </button>
        </div>
        {children}
      </div>
    </>
  );
}

/** A page's text layer as one string, with a way back from an offset to the DOM text node and offset it falls in. */
function layerText(layer: Element): { joined: string; locate: (offset: number) => [Text, number] | null } {
  const nodes: Text[] = [];
  const walker = document.createTreeWalker(layer, NodeFilter.SHOW_TEXT);
  while (walker.nextNode()) nodes.push(walker.currentNode as Text);
  let joined = '';
  const starts: number[] = [];
  for (const n of nodes) {
    starts.push(joined.length);
    joined += n.data;
  }
  const locate = (offset: number): [Text, number] | null => {
    let lo = 0;
    let hi = starts.length - 1;
    while (lo < hi) {
      const mid = (lo + hi + 1) >> 1;
      if (starts[mid]! <= offset) lo = mid;
      else hi = mid - 1;
    }
    const node = nodes[lo];
    return node ? [node, offset - starts[lo]!] : null;
  };
  return { joined, locate };
}

/** What the paper card marks as its citation block, for "show the citation". */
const CITE_TARGET = '[data-rd-cite]';

export default function PdfViewer({
  source,
  title,
  initialPage,
  onPage,
  aside,
  asideLabel,
  download,
  quoteSource,
  onFailure,
  dock,
  citeRequest = 0,
  selectionActions,
  highlights,
  activeHighlight = null,
  asideRequest = null,
}: PdfViewerProps) {
  const { t, i18n } = useTranslation('c-rmh-research');
  const [status, setStatus] = useState<Status>({ kind: 'loading' });
  const arrive = useArrival(status.kind !== 'loading');
  const [doc, setDoc] = useState<PdfDocument | null>(null);
  const pdfjsRef = useRef<Pdfjs | null>(null);
  const [sizes, setSizes] = useState<Size[]>([]);
  const [outline, setOutline] = useState<OutlineEntry[] | null>(null);
  const [page, setPage] = useState(1);
  const [zoom, setZoom] = useState<number | 'fit'>('fit');
  const [columnWidth, setColumnWidth] = useState(0);
  const [sheet, setSheet] = useState<'contents' | 'paper' | 'cite' | null>(null);
  /** What the paper sheet focuses when it opens for an `asideRequest`. */
  const [sheetFocus, setSheetFocus] = useState<string | null>(null);
  const closeSheet = useCallback(() => {
    setSheet(null);
    setSheetFocus(null);
  }, []);
  const [findOpen, setFindOpen] = useState(false);
  const [query, setQuery] = useState('');
  const [hits, setHits] = useState<Hit[]>([]);
  const [hitIndex, setHitIndex] = useState(0);
  const [scanning, setScanning] = useState(false);
  const [dimPref, setDimPref] = useState<'on' | 'off' | 'auto'>('auto');
  const [night, setNight] = useState(false);
  const [quote, setQuote] = useState<{
    text: string;
    page: number;
    x: number;
    y: number;
    below: boolean;
    /** The selection anchored on its pages; null when it does not start and end inside a page's text. */
    sel: ReaderSelection | null;
  } | null>(null);
  const [said, setSaid] = useState('');
  /** A passage shown from the aside, painted on its page once that page's text layer is drawn. */
  const [marked, setMarked] = useState<(QuoteAt & { text: string }) | null>(null);

  const columnRef = useRef<HTMLDivElement>(null);
  const railRef = useRef<HTMLElement>(null);
  const sheetEls = useRef<(HTMLDivElement | null)[]>([]);
  const findRef = useRef<HTMLInputElement>(null);
  const items = useRef(new Map<number, PageItem[]>());
  const rendered = useRef(new Map<number, number>()); // page -> scale its canvas was drawn at
  const textDone = useRef(new Set<number>());
  const near = useRef(new Set<number>());
  const queue = useRef<number[]>([]);
  const working = useRef(false);
  const scaleRef = useRef(1);
  const pageRef = useRef(1);
  const jumped = useRef(false);

  // ── open the document ──────────────────────────────────────────────────
  useEffect(() => {
    let cancelled = false;
    let task: ReturnType<typeof openPdf> | null = null;
    setStatus({ kind: 'loading' });
    setDoc(null);
    setSizes([]);
    setOutline(null);
    items.current.clear();
    setMarked(null);
    rendered.current.clear();
    textDone.current.clear();
    jumped.current = false;
    void (async () => {
      try {
        const pdfjs = await loadPdfjs();
        if (cancelled) return;
        pdfjsRef.current = pdfjs;
        task = openPdf(pdfjs, source);
        task.onPassword = () => {
          if (cancelled) return;
          setStatus({ kind: 'failed', why: 'password' });
          onFailure?.('password');
          void task?.destroy();
        };
        const pdf = await task.promise;
        if (cancelled) return;
        const first = await pdf.getPage(1);
        const vp = first.getViewport({ scale: 1 });
        if (cancelled) return;
        setSizes(Array.from({ length: pdf.numPages }, () => ({ w: vp.width, h: vp.height })));
        setDoc(pdf);
        setStatus({ kind: 'ready' });
        void readOutline(pdf).then((o) => {
          if (!cancelled) setOutline(o);
        });
      } catch (err) {
        if (cancelled) return;
        const why = errorKind(err);
        setStatus({ kind: 'failed', why });
        onFailure?.(why);
      }
    })();
    return () => {
      cancelled = true;
      // destroy() lives on the loading task, and frees the worker and the document with it.
      void task?.destroy();
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps -- the parent rebuilds `source` only when the document changes
  }, [source]);

  // ── the column's width, for "fit to width" ─────────────────────────────
  useEffect(() => {
    const el = columnRef.current;
    if (!el) return;
    const ro = new ResizeObserver((entries) => {
      const w = entries[0]?.contentRect.width ?? 0;
      setColumnWidth(Math.round(w));
    });
    ro.observe(el);
    return () => ro.disconnect();
  }, [status.kind]);

  const baseWidth = sizes[0]?.w ?? 612;
  const fitScale = columnWidth ? Math.min(2.2, Math.max(0.4, (columnWidth - 2) / baseWidth)) : 1;
  const scale = zoom === 'fit' ? fitScale : zoom;
  scaleRef.current = scale;

  // ── Night and the dimmed pages ─────────────────────────────────────────
  useEffect(() => {
    const stored = readString(DIM_KEY);
    if (stored === 'on' || stored === 'off') setDimPref(stored);
    const html = document.documentElement;
    const read = () => setNight(html.classList.contains('style-graphite'));
    read();
    const mo = new MutationObserver(read);
    mo.observe(html, { attributes: true, attributeFilter: ['class'] });
    return () => mo.disconnect();
  }, []);
  const dim = dimPref === 'auto' ? night : dimPref === 'on';
  const toggleDim = () => {
    const next = dim ? 'off' : 'on';
    setDimPref(next);
    writeString(DIM_KEY, next);
  };

  // ── drawing pages ──────────────────────────────────────────────────────
  const paintFind = useCallback(() => {
    const reg = typeof CSS !== 'undefined' && 'highlights' in CSS ? CSS.highlights : null;
    if (!reg || typeof Highlight === 'undefined') return;
    const needle = foldText(query.trim());
    const all: Range[] = [];
    let active: Range | null = null;
    const activeHit = hits[hitIndex];
    if (needle.length >= 2) {
      sheetEls.current.forEach((sheetEl, i) => {
        const layer = sheetEl?.querySelector('.textLayer');
        if (!layer || !textDone.current.has(i + 1)) return;
        const { joined, locate } = layerText(layer);
        const folded = foldText(joined);
        let at = folded.indexOf(needle);
        let nth = 0;
        while (at !== -1 && all.length < 2000) {
          const a = locate(at);
          const b = locate(at + needle.length - 1);
          if (a && b) {
            const r = document.createRange();
            r.setStart(a[0], a[1]);
            r.setEnd(b[0], Math.min(b[0].length, b[1] + 1));
            all.push(r);
            if (activeHit && activeHit.page === i + 1 && activeHit.nth === nth) active = r;
          }
          nth++;
          at = folded.indexOf(needle, at + needle.length);
        }
      });
    }
    reg.set('rr-find', new Highlight(...all));
    if (active) reg.set('rr-find-now', new Highlight(active));
    else reg.delete('rr-find-now');
  }, [query, hits, hitIndex]);

  const paintFindRef = useRef(paintFind);
  paintFindRef.current = paintFind;

  const paintMark = useCallback(() => {
    const reg = typeof CSS !== 'undefined' && 'highlights' in CSS ? CSS.highlights : null;
    if (!reg || typeof Highlight === 'undefined') return;
    const layer = marked ? sheetEls.current[marked.page - 1]?.querySelector('.textLayer') : null;
    if (!marked || !layer || !textDone.current.has(marked.page)) {
      if (!marked) reg.delete('rr-passage');
      return;
    }
    const { joined, locate } = layerText(layer);
    const at = locateQuote(joined, marked.text, marked.start);
    const a = at ? locate(at[0]) : null;
    const b = at ? locate(at[1] - 1) : null;
    if (!a || !b) {
      reg.delete('rr-passage');
      return;
    }
    const r = document.createRange();
    r.setStart(a[0], a[1]);
    r.setEnd(b[0], Math.min(b[0].length, b[1] + 1));
    reg.set('rr-passage', new Highlight(r));
  }, [marked]);
  const paintMarkRef = useRef(paintMark);
  paintMarkRef.current = paintMark;

  // The member's highlights: each found on its page by its quote and context (the offsets are only a hint, so a
  // copy whose text drifted still finds it), else on the page either side. One not found is not painted; the rail
  // lists it as not found in this copy.
  const paintHighlights = useCallback(() => {
    const reg = typeof CSS !== 'undefined' && 'highlights' in CSS ? CSS.highlights : null;
    if (!reg || typeof Highlight === 'undefined') return;
    const all: Range[] = [];
    let now: Range | null = null;
    const texts = new Map<number, ReturnType<typeof layerText>>();
    const textOf = (n: number) => {
      if (!textDone.current.has(n)) return null;
      const cached = texts.get(n);
      if (cached) return cached;
      const layer = sheetEls.current[n - 1]?.querySelector('.textLayer');
      if (!layer) return null;
      const lt = layerText(layer);
      texts.set(n, lt);
      return lt;
    };
    for (const h of highlights ?? []) {
      for (const n of [h.page, h.page - 1, h.page + 1]) {
        const lt = textOf(n);
        if (!lt) continue;
        const at = reanchor(lt.joined, { exact: h.exact, prefix: h.prefix, suffix: h.suffix, ...(n === h.page ? { start: h.startOffset } : {}) });
        const a = at ? lt.locate(at[0]) : null;
        const b = at ? lt.locate(at[1] - 1) : null;
        if (!a || !b) continue;
        const r = document.createRange();
        r.setStart(a[0], a[1]);
        r.setEnd(b[0], Math.min(b[0].length, b[1] + 1));
        all.push(r);
        if (h.id === activeHighlight) now = r;
        break;
      }
    }
    if (all.length) reg.set('rr-hl', new Highlight(...all));
    else reg.delete('rr-hl');
    if (now) reg.set('rr-hl-now', new Highlight(now));
    else reg.delete('rr-hl-now');
  }, [highlights, activeHighlight]);
  const paintHighlightsRef = useRef(paintHighlights);
  paintHighlightsRef.current = paintHighlights;

  const drawPage = useCallback(
    async (n: number) => {
      const pdf = doc;
      const pdfjs = pdfjsRef.current;
      const el = sheetEls.current[n - 1];
      if (!pdf || !pdfjs || !el) return;
      const want = scaleRef.current;
      const pg = await pdf.getPage(n);
      const unit = pg.getViewport({ scale: 1 });
      setSizes((prev) => {
        const cur = prev[n - 1];
        if (!cur || (Math.abs(cur.w - unit.width) < 0.5 && Math.abs(cur.h - unit.height) < 0.5)) return prev;
        const next = prev.slice();
        next[n - 1] = { w: unit.width, h: unit.height };
        return next;
      });
      if (!near.current.has(n)) return;
      const vp = pg.getViewport({ scale: want });
      let ratio = Math.min(window.devicePixelRatio || 1, 2);
      if (vp.width * vp.height * ratio * ratio > MAX_CANVAS_PIXELS) ratio = Math.sqrt(MAX_CANVAS_PIXELS / (vp.width * vp.height));
      const canvas = el.querySelector('canvas');
      if (!canvas) return;
      // Draw off to the side, then swap, so the old drawing stays up until the new one is ready.
      const fresh = document.createElement('canvas');
      fresh.width = Math.floor(vp.width * ratio);
      fresh.height = Math.floor(vp.height * ratio);
      try {
        await pg.render({ canvas: fresh, viewport: vp, transform: ratio !== 1 ? [ratio, 0, 0, ratio, 0, 0] : undefined }).promise;
      } catch (err) {
        if ((err as { name?: string }).name !== 'RenderingCancelledException') throw err;
        return;
      }
      if (!near.current.has(n)) return;
      canvas.width = fresh.width;
      canvas.height = fresh.height;
      canvas.getContext('2d')?.drawImage(fresh, 0, 0);
      fresh.width = 0;
      fresh.height = 0;
      rendered.current.set(n, want);
      // The text layer is drawn once at scale 1: it sizes itself from --total-scale-factor, so zoom leaves it be.
      if (!textDone.current.has(n)) {
        const layer = el.querySelector<HTMLDivElement>('.textLayer');
        if (layer) {
          layer.replaceChildren();
          const tl = new pdfjs.TextLayer({ textContentSource: pg.streamTextContent(), container: layer, viewport: unit });
          await tl.render();
          textDone.current.add(n);
          paintFindRef.current();
          paintMarkRef.current();
          paintHighlightsRef.current();
        }
      }
    },
    [doc],
  );

  const pump = useCallback(async () => {
    if (working.current) return;
    working.current = true;
    try {
      while (queue.current.length) {
        // Nearest the page being read first.
        queue.current.sort((a, b) => Math.abs(a - pageRef.current) - Math.abs(b - pageRef.current));
        const n = queue.current.shift()!;
        if (!near.current.has(n) || rendered.current.get(n) === scaleRef.current) continue;
        try {
          await drawPage(n);
        } catch {
          // A page that fails to draw stays a blank sheet; the rest of the document still reads.
        }
      }
    } finally {
      working.current = false;
    }
  }, [drawPage]);

  const enqueue = useCallback(
    (n: number) => {
      if (!queue.current.includes(n)) queue.current.push(n);
      void pump();
    },
    [pump],
  );

  const release = (n: number) => {
    const el = sheetEls.current[n - 1];
    const canvas = el?.querySelector('canvas');
    if (canvas) {
      canvas.width = 0;
      canvas.height = 0;
    }
    el?.querySelector('.textLayer')?.replaceChildren();
    rendered.current.delete(n);
    textDone.current.delete(n);
  };

  // Which sheets are near the screen: those hold a drawing.
  useEffect(() => {
    if (!doc) return;
    const io = new IntersectionObserver(
      (entries) => {
        for (const e of entries) {
          const n = Number((e.target as HTMLElement).dataset.page);
          if (e.isIntersecting) {
            near.current.add(n);
            enqueue(n);
          } else {
            near.current.delete(n);
            release(n);
          }
        }
      },
      { rootMargin: '150% 0px' },
    );
    sheetEls.current.forEach((el) => el && io.observe(el));
    return () => io.disconnect();
  }, [doc, enqueue, sizes.length]);

  // The page being read: the sheet across the band just above the middle of the screen.
  useEffect(() => {
    if (!doc) return;
    const inBand = new Set<number>();
    const io = new IntersectionObserver(
      (entries) => {
        for (const e of entries) {
          const n = Number((e.target as HTMLElement).dataset.page);
          if (e.isIntersecting) inBand.add(n);
          else inBand.delete(n);
        }
        if (inBand.size) {
          const n = Math.min(...inBand);
          pageRef.current = n;
          setPage(n);
        }
      },
      { rootMargin: '-35% 0px -60% 0px' },
    );
    sheetEls.current.forEach((el) => el && io.observe(el));
    return () => io.disconnect();
  }, [doc, sizes.length]);

  useEffect(() => {
    if (doc) onPage?.(page, doc.numPages);
    // eslint-disable-next-line react-hooks/exhaustive-deps -- onPage is the parent's; a new one each render must not re-announce the page
  }, [page, doc]);

  // A new scale: redraw the sheets that are near.
  useEffect(() => {
    for (const n of near.current) if (rendered.current.get(n) !== scale) enqueue(n);
  }, [scale, enqueue]);

  const goTo = useCallback((n: number, smooth = true) => {
    const el = sheetEls.current[n - 1];
    if (!el) return;
    const still = document.documentElement.dataset.jellyMotion === 'still';
    el.scrollIntoView({ block: 'start', behavior: smooth && !still ? 'smooth' : 'auto' });
    pageRef.current = n;
    setPage(n);
    setSheet(null);
  }, []);

  // ── the reader's API, lent to the aside and the headings finder ───────────
  /** A page's pdf.js text items, read once: find, passages and headings all join them the same way (`pageText`). */
  const readItems = useCallback(
    async (n: number): Promise<PageItem[]> => {
      const have = items.current.get(n);
      if (have) return have;
      if (!doc) return [];
      const content = await (await doc.getPage(n)).getTextContent();
      const out: PageItem[] = [];
      for (const it of content.items) {
        if (!('str' in it)) continue;
        const tr = it.transform as number[];
        out.push({ s: it.str, x: tr[4] ?? 0, y: tr[5] ?? 0, w: it.width, h: it.height || Math.abs(tr[3] ?? 0), f: it.fontName, eol: it.hasEOL });
      }
      items.current.set(n, out);
      return out;
    },
    [doc],
  );
  const show = useCallback(
    (at: QuoteAt & { text: string }) => {
      setSheet(null);
      setMarked(at);
      goTo(at.page);
    },
    [goTo],
  );
  const goToPage = useCallback(
    (n: number) => {
      setSheet(null);
      goTo(n);
    },
    [goTo],
  );
  const api = useMemo<ReaderApi>(
    () => ({ pages: doc?.numPages ?? 0, readItems, show, goTo: goToPage }),
    [doc, readItems, show, goToPage],
  );
  const asideNode = typeof aside === 'function' ? aside(api) : aside;
  const headings = usePassages(doc ? api : null, `${title}:${doc?.numPages ?? 0}`, 'headings');
  const noOutline = <FoundHeadings state={headings.state} onStart={headings.start} onStop={headings.stop} page={page} onGo={goTo} />;

  // Open at the remembered page once the sheets have their sizes.
  useEffect(() => {
    if (!doc || jumped.current || !columnWidth) return;
    jumped.current = true;
    if (initialPage && initialPage > 1 && initialPage <= doc.numPages) window.setTimeout(() => goTo(initialPage, false), 0);
  }, [doc, columnWidth, initialPage, goTo]);

  // ── find ───────────────────────────────────────────────────────────────
  useEffect(() => {
    const needle = foldText(query.trim());
    if (!doc || needle.length < 2) {
      setHits([]);
      setScanning(false);
      return;
    }
    let cancelled = false;
    const timer = window.setTimeout(async () => {
      setScanning(true);
      const found: Hit[] = [];
      for (let n = 1; n <= doc.numPages && !cancelled && found.length < 500; n++) {
        let text: string;
        try {
          text = pageText(await readItems(n));
        } catch {
          text = '';
        }
        const folded = foldText(text);
        let at = folded.indexOf(needle);
        let nth = 0;
        while (at !== -1 && found.length < 500) {
          const from = Math.max(0, at - 40);
          const to = Math.min(text.length, at + needle.length + 60);
          found.push({ page: n, nth, snippet: `${from > 0 ? '…' : ''}${text.slice(from, to).replace(/\s+/g, ' ')}${to < text.length ? '…' : ''}` });
          nth++;
          at = folded.indexOf(needle, at + needle.length);
        }
        if (n % 8 === 0 && !cancelled) setHits(found.slice());
      }
      if (!cancelled) {
        setHits(found);
        setHitIndex(0);
        setScanning(false);
      }
    }, 250);
    return () => {
      cancelled = true;
      window.clearTimeout(timer);
    };
  }, [query, doc, readItems]);

  useEffect(() => {
    paintFind();
  }, [paintFind]);

  useEffect(() => {
    paintMark();
  }, [paintMark]);

  useEffect(() => {
    paintHighlights();
  }, [paintHighlights]);

  useEffect(() => {
    return () => {
      if (typeof CSS !== 'undefined' && 'highlights' in CSS) {
        CSS.highlights.delete('rr-find');
        CSS.highlights.delete('rr-find-now');
        CSS.highlights.delete('rr-passage');
        CSS.highlights.delete('rr-hl');
        CSS.highlights.delete('rr-hl-now');
      }
    };
  }, []);

  const step = (dir: 1 | -1) => {
    if (!hits.length) return;
    const i = (hitIndex + dir + hits.length) % hits.length;
    setHitIndex(i);
    goTo(hits[i]!.page);
  };

  // ── show the citation: in the rail when it is drawn, otherwise in the paper sheet ──
  const seenCite = useRef(citeRequest);
  useEffect(() => {
    if (citeRequest === seenCite.current) return;
    seenCite.current = citeRequest;
    const rail = railRef.current;
    const inRail = rail && rail.offsetParent !== null ? rail.querySelector<HTMLElement>(CITE_TARGET) : null;
    if (inRail) {
      inRail.scrollIntoView({ block: 'nearest', behavior: 'auto' });
      inRail.focus();
    } else if (aside) {
      setSheet('cite');
    }
  }, [citeRequest, aside]);

  const seenAside = useRef(asideRequest?.n ?? 0);
  useEffect(() => {
    if (!asideRequest || asideRequest.n === seenAside.current) return;
    seenAside.current = asideRequest.n;
    const rail = railRef.current;
    const inRail = rail && rail.offsetParent !== null ? rail.querySelector<HTMLElement>(asideRequest.target) : null;
    if (inRail) {
      inRail.scrollIntoView({ block: 'nearest', behavior: 'auto' });
      inRail.focus();
    } else if (aside) {
      setSheetFocus(asideRequest.target);
      setSheet('paper');
    }
  }, [asideRequest, aside]);

  // ── keys ───────────────────────────────────────────────────────────────
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === 'f' && doc) {
        e.preventDefault();
        setFindOpen(true);
        window.setTimeout(() => findRef.current?.select(), 0);
        return;
      }
      if (isTyping(e.target) || e.metaKey || e.ctrlKey || e.altKey || !doc) return;
      if (e.key === '+' || e.key === '=') setZoom((z) => nearestZoom(z === 'fit' ? fitScale : z, 1));
      else if (e.key === '-') setZoom((z) => nearestZoom(z === 'fit' ? fitScale : z, -1));
      else if (e.key === '0') setZoom('fit');
      else if (e.key === ']') goTo(Math.min(doc.numPages, pageRef.current + 1));
      else if (e.key === '[') goTo(Math.max(1, pageRef.current - 1));
      else return;
      e.preventDefault();
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [doc, fitScale, goTo]);

  // ── a selected passage, copied as a quote with its source, or kept ─────
  const canSelect = !!quoteSource || !!selectionActions?.length;
  useEffect(() => {
    if (!canSelect) return;
    /** Where one end of the selection sits: its page, and its offset into the page's joined text. */
    const endOf = (container: Node, offset: number) => {
      const el = container instanceof Element ? container : container.parentElement;
      const sheetEl = el?.closest<HTMLElement>('[data-page]');
      const layer = sheetEl?.querySelector('.textLayer');
      if (!sheetEl || !layer || !layer.contains(container)) return null;
      const r = document.createRange();
      r.setStart(layer, 0);
      r.setEnd(container, offset);
      return { page: Number(sheetEl.dataset.page), at: r.toString().length, joined: layerText(layer).joined };
    };
    let timer = 0;
    const onSel = () => {
      window.clearTimeout(timer);
      timer = window.setTimeout(() => {
        const picked = document.getSelection();
        const root = columnRef.current;
        if (!picked || picked.isCollapsed || !root || picked.rangeCount === 0) return setQuote(null);
        const range = picked.getRangeAt(0);
        if (!root.contains(range.commonAncestorContainer)) return setQuote(null);
        const text = picked.toString().replace(/\s+/g, ' ').trim();
        if (text.length < 3) return setQuote(null);
        const from = range.startContainer instanceof Element ? range.startContainer : range.startContainer.parentElement;
        const pageNo = Number(from?.closest<HTMLElement>('[data-page]')?.dataset.page ?? pageRef.current);
        const rect = range.getBoundingClientRect();
        // On touch screens the system's own menu sits above a selection, so the button goes below it.
        const below = window.matchMedia('(pointer: coarse)').matches;
        const a = endOf(range.startContainer, range.startOffset);
        const b = endOf(range.endContainer, range.endOffset);
        const exact = a && b && a.page === b.page ? a.joined.slice(a.at, b.at) : text;
        const sel: ReaderSelection | null =
          a && b && (b.page > a.page || (b.page === a.page && b.at > a.at))
            ? {
                text: exact.replace(/\s+/g, ' ').trim().slice(0, 2000),
                page: a.page,
                startOffset: a.at,
                endPage: b.page,
                endOffset: b.at,
                prefix: a.joined.slice(Math.max(0, a.at - 32), a.at),
                suffix: b.joined.slice(b.at, b.at + 32),
              }
            : null;
        setQuote({ text: text.slice(0, 2000), page: pageNo, x: rect.left + rect.width / 2, y: below ? rect.bottom + 10 : rect.top - 10, below, sel });
      }, 180);
    };
    document.addEventListener('selectionchange', onSel);
    return () => {
      document.removeEventListener('selectionchange', onSel);
      window.clearTimeout(timer);
    };
  }, [canSelect]);

  const runAction = (action: SelectionAction) => {
    if (!quote?.sel) return;
    action.run(quote.sel);
    setQuote(null);
    document.getSelection()?.removeAllRanges();
  };

  const copyQuote = async () => {
    if (!quote || !quoteSource) return;
    const text = `“${quote.text}” (${quoteSource(quote.page)})`;
    try {
      await navigator.clipboard.writeText(text);
      setSaid(t('rr-rd-quote-copied', { defaultValue: 'Quote copied with its source.' }));
    } catch {
      setSaid(t('rr-rd-quote-failed', { defaultValue: 'The browser would not let the quote be copied.' }));
    }
    setQuote(null);
    document.getSelection()?.removeAllRanges();
  };

  const total = doc?.numPages ?? 0;
  const progress = total ? page / total : 0;
  const pct = new Intl.NumberFormat(i18n.language, { style: 'percent', maximumFractionDigits: 0 }).format(scale);
  const asideName = asideLabel ?? t('rr-rd-paper', { defaultValue: 'The paper' });
  const hit = hits[hitIndex];

  const pages = useMemo(() => sizes.map((s, i) => ({ ...s, n: i + 1 })), [sizes]);

  if (status.kind === 'failed') return null;

  const pager = <Pager page={page} total={total} onGo={(n) => goTo(n)} />;

  return (
    <div className="rd" data-dim={dim ? 'true' : undefined}>
      <div className="rd-desk">
        <div className="rr-wrap rd-desk-in">
          <div className="rd-desk-group" role="group" aria-label={t('rr-rd-where', { defaultValue: 'Where you are' })}>
            <button type="button" className="rr-word rd-word rd-contents-toggle" onClick={() => setSheet('contents')}>
              <ContentsSign />
              {t('rr-rd-contents', { defaultValue: 'Contents' })}
            </button>
            <div className="rd-desk-pager">{pager}</div>
          </div>
          <div className="rd-desk-group rd-zoom" role="group" aria-labelledby="rd-zoom-k">
            <span className="rd-desk-k" id="rd-zoom-k">
              {t('rr-rd-zoom', { defaultValue: 'Zoom' })}
            </span>
            <button
              type="button"
              className="rr-word rd-word rd-sign"
              onClick={() => setZoom(nearestZoom(scale, -1))}
              disabled={scale <= ZOOMS[0]! + 0.01}
              aria-label={t('rr-rd-zoom-out', { defaultValue: 'Zoom out' })}
            >
              <LessSign />
            </button>
            <button
              type="button"
              className="rr-word rd-word rd-zoom-level rr-num"
              onClick={() => setZoom('fit')}
              aria-pressed={zoom === 'fit'}
              title={t('rr-rd-fit', { defaultValue: 'Fit the page to the width' })}
            >
              <span className="rr-vh">{t('rr-rd-zoom-now', { defaultValue: 'Zoom' })} </span>
              {pct}
            </button>
            <button
              type="button"
              className="rr-word rd-word rd-sign"
              onClick={() => setZoom(nearestZoom(scale, 1))}
              disabled={scale >= ZOOMS[ZOOMS.length - 1]! - 0.01}
              aria-label={t('rr-rd-zoom-in', { defaultValue: 'Zoom in' })}
            >
              <MoreSign />
            </button>
          </div>
          <div className="rd-desk-group rd-desk-tools" role="group" aria-label={t('rr-rd-tools', { defaultValue: 'Reader tools' })}>
            <button
              type="button"
              className="rr-word rd-word"
              onClick={() => {
                setFindOpen((o) => !o);
                window.setTimeout(() => findRef.current?.focus(), 0);
              }}
              aria-expanded={findOpen}
              aria-controls="rd-find-bar"
            >
              <FindSign />
              {t('rr-rdk-find', { defaultValue: 'Find' })}
            </button>
            <button type="button" className="rr-word rd-word" onClick={toggleDim} aria-pressed={dim}>
              <DimSign />
              {t('rr-rdk-dim', { defaultValue: 'Dim' })}
            </button>
            {download ? (
              <a className="rr-word rd-word rd-download" href={download.href} download={download.name}>
                <DownloadSign />
                {t('rr-rdk-download', { defaultValue: 'Download' })}
              </a>
            ) : null}
            {aside ? (
              <button
                type="button"
                className="rr-word rd-word rd-paper-toggle"
                onClick={() => {
                  setSheetFocus(null);
                  setSheet('paper');
                }}
              >
                <PaperSign />
                {asideName}
              </button>
            ) : null}
          </div>
        </div>
        {findOpen ? (
          <div className="rr-wrap rd-find" id="rd-find-bar">
            <div className="rd-find-row">
              <label className="rd-find-k" htmlFor="rd-find">
                {t('rr-rd-find', { defaultValue: 'Find in this PDF' })}
              </label>
              <input
                id="rd-find"
                ref={findRef}
                className="rr-input rd-find-input"
                type="search"
                value={query}
                onChange={(e) => setQuery(e.target.value)}
                onKeyDown={(e) => {
                  if (e.key === 'Enter') {
                    e.preventDefault();
                    step(e.shiftKey ? -1 : 1);
                  } else if (e.key === 'Escape') {
                    setFindOpen(false);
                  }
                }}
                placeholder={t('rr-rd-find-hint', { defaultValue: 'A word or phrase' })}
                autoComplete="off"
              />
              <span className="rd-find-count rr-num" aria-live="polite">
                {query.trim().length < 2
                  ? ''
                  : scanning
                    ? t('rr-rd-find-scanning', { defaultValue: 'Reading the pages…' })
                    : hits.length
                      ? t('rr-rd-find-count', {
                          defaultValue: '{{n}} of {{total}}',
                          n: formatFigure(hitIndex + 1, i18n.language),
                          total: formatFigure(hits.length, i18n.language),
                        })
                      : t('rr-rd-find-none', { defaultValue: 'Not found' })}
              </span>
              <div className="rd-find-steps">
                <button type="button" className="rr-word rd-word" onClick={() => step(-1)} disabled={!hits.length}>
                  {t('rr-rd-find-prev', { defaultValue: 'Previous' })}
                </button>
                <button type="button" className="rr-word rd-word" onClick={() => step(1)} disabled={!hits.length}>
                  {t('rr-rd-find-next', { defaultValue: 'Next' })}
                </button>
                <button type="button" className="rr-word rd-word" onClick={() => setFindOpen(false)}>
                  <CloseSign />
                  {t('rr-close', { defaultValue: 'Close' })}
                </button>
              </div>
            </div>
            {hit ? (
              <p className="rd-find-snippet rr-src">
                <span className="rd-find-where rr-num">{t('rr-rd-page-n', { defaultValue: 'p. {{n}}', n: formatFigure(hit.page, i18n.language) })}</span>{' '}
                {hit.snippet}
              </p>
            ) : null}
          </div>
        ) : null}
        <div className="rd-progress" aria-hidden="true">
          <span style={{ transform: `scaleX(${progress})` }} />
        </div>
      </div>

      <div className="rr-wrap rd-body">
        <nav className="rd-rail rd-rail--contents" aria-labelledby="rd-contents-h">
          <h2 className="rd-rail-h" id="rd-contents-h">
            <span className="rr-tee rr-tee--sm" aria-hidden="true" />
            {t('rr-rd-contents', { defaultValue: 'Contents' })}
          </h2>
          <Contents outline={outline} page={page} onGo={goTo} fallback={noOutline} />
        </nav>

        <div className="rd-column" ref={columnRef}>
          {status.kind === 'loading' ? (
            <div className="rd-loading" role="status">
              <span className="rd-sheet rd-sheet--ghost" />
              <p className="rr-label">{t('rr-rd-opening', { defaultValue: 'Opening the PDF…' })}</p>
            </div>
          ) : (
            <div className={`rd-pages ${arrive}`} aria-label={title} role="document">
              {pages.map((p) => (
                <div
                  key={p.n}
                  ref={(el) => {
                    sheetEls.current[p.n - 1] = el;
                  }}
                  className="rd-sheet"
                  data-page={p.n}
                  style={{ width: Math.floor(p.w * scale), height: Math.floor(p.h * scale), '--total-scale-factor': scale } as CSSProperties}
                  aria-label={t('rr-rd-page-n-of', { defaultValue: 'Page {{n}} of {{total}}', n: p.n, total })}
                  role="region"
                >
                  <canvas className="rd-canvas" aria-hidden="true" />
                  <div className="textLayer" />
                  <span className="rd-sheet-no rr-num" aria-hidden="true">
                    {formatFigure(p.n, i18n.language)}
                  </span>
                </div>
              ))}
            </div>
          )}
        </div>

        {aside ? (
          <aside className="rd-rail rd-rail--paper" aria-label={asideName} ref={railRef}>
            {asideNode}
          </aside>
        ) : null}
      </div>

      {quote && (quoteSource || (quote.sel && selectionActions?.length)) ? (
        <div
          className="rd-quote"
          role="group"
          aria-label={t('rr-rd-sel-label', { defaultValue: 'The selected text' })}
          data-below={quote.below ? 'true' : undefined}
          style={{ left: quote.x, top: quote.y }}
          onMouseDown={(e) => e.preventDefault()}
        >
          {quoteSource ? (
            <button type="button" className="rd-quote-btn" onClick={() => void copyQuote()}>
              <CiteIcon />
              {t('rr-rd-quote', { defaultValue: 'Copy as a quote' })}
            </button>
          ) : null}
          {quote.sel
            ? selectionActions?.map((a) => (
                <button key={a.id} type="button" className="rd-quote-btn" onClick={() => runAction(a)}>
                  {a.label}
                </button>
              ))
            : null}
        </div>
      ) : null}
      <p className="rr-vh" aria-live="polite">
        {said}
      </p>

      <Dock shown={status.kind === 'ready'} label={t('rr-rdk-dock', { defaultValue: 'Reader' })}>
        {pager}
        {dock}
      </Dock>

      {sheet === 'contents' ? (
        <DeskSheet label={t('rr-rd-contents', { defaultValue: 'Contents' })} onClose={closeSheet}>
          <Contents outline={outline} page={page} onGo={goTo} fallback={noOutline} />
        </DeskSheet>
      ) : null}
      {(sheet === 'paper' || sheet === 'cite') && aside ? (
        <DeskSheet
          label={asideName}
          onClose={closeSheet}
          {...(sheet === 'cite' ? { focus: CITE_TARGET } : sheetFocus ? { focus: sheetFocus } : {})}
        >
          {asideNode}
        </DeskSheet>
      ) : null}
    </div>
  );
}
