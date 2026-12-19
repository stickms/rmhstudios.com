/**
 * The reader: the pages of one PDF as leaves laid on the sheet, read top to bottom by scrolling the document (mobile
 * Safari folds its bars away only for document scroll).
 *
 * Each leaf is a canvas with pdf.js's text layer over it, so the words can be selected, copied and found. Only the
 * leaves near the screen hold a canvas; the rest are empty boxes of the right size, so a 400-page thesis costs what
 * a few pages cost. Nothing paints every frame: the page counter moves when a page crosses the middle of the screen
 * (an IntersectionObserver), not on scroll.
 *
 * The strip at the top (ReaderTools.tsx) carries the page field, the contents, find, zoom and the download. What the
 * reader marked sits beside the page it belongs to (`notesFor`), from 861px; under it, `folds` holds what the page
 * adds above the leaves (the citation, the key passages, and on a phone the notes).
 */
import { useCallback, useEffect, useId, useMemo, useRef, useState, type CSSProperties, type ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import { Act } from '../paper/controls';
import { formatFigure } from '../paper/figures';
import { Loading } from '../paper/lists';
import { foldText, loadPdfjs, openPdf, readOutline, type OutlineEntry, type PdfDocument, type PdfSource, type Pdfjs } from './pdfjs';
import { locateQuote, pageText, reanchor } from '@/lib/rmh-research/passages/anchor';
import type { PageItem, QuoteAt } from '@/lib/rmh-research/passages';
import Contents from './Contents';
import FoundHeadings from './FoundHeadings';
import ReaderTools from './ReaderTools';
import { usePassages, type ReaderApi } from './usePassages';
import { useWide } from './useWide';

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
  /** What stands under the strip, before anything else: the small placard. */
  intro?: ReactNode;
  /** In the strip: the paper's title as a link (or the file's name), drawn once the placard has scrolled away. */
  lead?: ReactNode;
  /** In the strip, last: Cite and Keep for a paper, "Open another" for a file. */
  trail?: ReactNode;
  /**
   * Above the leaves: the citation, the key passages and, on a phone, the notes. Given the reader's API (its pages,
   * their text items, and a way to show a passage where it sits) and whether the sheet is wide.
   */
  folds?: (api: ReaderApi, wide: boolean) => ReactNode;
  /** Told the reader's API once the document is open (and again when it changes), for what lives beside the viewer. */
  onApi?: (api: ReaderApi) => void;
  /** Beside the leaf of this page, from 861px: what the reader marked on it. */
  notesFor?: (page: number, api: ReaderApi) => ReactNode;
  download?: { href: string; name: string } | null;
  /** How a copied quote names its source, given its page: "Doudna and Charpentier, 2014, p. 3". */
  quoteSource?: (page: number) => string;
  onFailure?: (kind: ReaderFailure) => void;
  /** More of the selection menu and of the find row: Highlight and Note, for a member reading a paper. */
  selectionActions?: readonly SelectionAction[];
  /** The member's highlights on this paper, painted in the highlighter with an underline. */
  highlights?: readonly ViewerHighlight[];
  /** The highlight being read or edited, painted with a heavier underline. */
  activeHighlight?: string | null;
}

const ZOOMS = [0.5, 0.67, 0.8, 0.9, 1, 1.1, 1.25, 1.5, 1.75, 2, 2.5, 3];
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

/** Where one end of a range sits: its page, and its offset into the page's joined text. */
function endOf(container: Node, offset: number) {
  const el = container instanceof Element ? container : container.parentElement;
  const leaf = el?.closest<HTMLElement>('[data-page]');
  const layer = leaf?.querySelector('.textLayer');
  if (!leaf || !layer || !layer.contains(container)) return null;
  const r = document.createRange();
  r.setStart(layer, 0);
  r.setEnd(container, offset);
  return { page: Number(leaf.dataset.page), at: r.toString().length, joined: layerText(layer).joined };
}

/** A range of the pages' words, anchored as the highlights API stores it; null when it does not sit inside the text. */
function anchorRange(range: Range, fallbackText: string): ReaderSelection | null {
  const a = endOf(range.startContainer, range.startOffset);
  const b = endOf(range.endContainer, range.endOffset);
  if (!a || !b || !(b.page > a.page || (b.page === a.page && b.at > a.at))) return null;
  const exact = a.page === b.page ? a.joined.slice(a.at, b.at) : fallbackText;
  return {
    text: exact.replace(/\s+/g, ' ').trim().slice(0, 2000),
    page: a.page,
    startOffset: a.at,
    endPage: b.page,
    endOffset: b.at,
    prefix: a.joined.slice(Math.max(0, a.at - 32), a.at),
    suffix: b.joined.slice(b.at, b.at + 32),
  };
}

export default function PdfViewer({
  source,
  title,
  initialPage,
  onPage,
  intro,
  lead,
  trail,
  folds,
  notesFor,
  onApi,
  download,
  quoteSource,
  onFailure,
  selectionActions,
  highlights,
  activeHighlight = null,
}: PdfViewerProps) {
  const { t, i18n } = useTranslation('c-rmh-research');
  const [status, setStatus] = useState<Status>({ kind: 'loading' });
  const [doc, setDoc] = useState<PdfDocument | null>(null);
  const pdfjsRef = useRef<Pdfjs | null>(null);
  const [sizes, setSizes] = useState<Size[]>([]);
  const [outline, setOutline] = useState<OutlineEntry[] | null>(null);
  const [page, setPage] = useState(1);
  const [zoom, setZoom] = useState<number | 'fit'>('fit');
  const [columnWidth, setColumnWidth] = useState(0);
  const wide = useWide();
  const [contentsOpen, setContentsOpen] = useState(false);
  const [findOpen, setFindOpen] = useState(false);
  const [query, setQuery] = useState('');
  const [hits, setHits] = useState<Hit[]>([]);
  const [hitIndex, setHitIndex] = useState(0);
  const [scanning, setScanning] = useState(false);
  const [past, setPast] = useState(false);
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
  const contentsId = useId();
  const findId = useId();

  const columnRef = useRef<HTMLDivElement>(null);
  const introRef = useRef<HTMLDivElement>(null);
  const activeFind = useRef<Range | null>(null);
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
  // From 861px the end column (240px and its gap) is beside every leaf when the page has notes to show.
  const room = columnWidth - (wide && notesFor ? 272 : 0);
  const fitScale = room > 0 ? Math.min(2.2, Math.max(0.4, (room - 2) / baseWidth)) : 1;
  const scale = zoom === 'fit' ? fitScale : zoom;
  scaleRef.current = scale;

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
    activeFind.current = active;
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
  }, []);

  // ── the reader's API, lent to the folds, the notes and the headings finder ───────────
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
      setMarked(at);
      goTo(at.page);
    },
    [goTo],
  );
  const goToPage = useCallback((n: number) => goTo(n), [goTo]);
  const api = useMemo<ReaderApi>(
    () => ({ pages: doc?.numPages ?? 0, readItems, show, goTo: goToPage }),
    [doc, readItems, show, goToPage],
  );
  useEffect(() => {
    if (doc) onApi?.(api);
    // eslint-disable-next-line react-hooks/exhaustive-deps -- onApi is the parent's setter; a new one each render must not re-announce
  }, [api, doc]);
  const headings = usePassages(doc ? api : null, `${title}:${doc?.numPages ?? 0}`, 'headings');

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
          found.push({ page: n, nth, snippet: text.slice(from, to).replace(/\s+/g, ' ').trim() });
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

  // ── a selected passage, copied as a quote with its source, or marked ─────
  const canSelect = !!quoteSource || !!selectionActions?.length;
  useEffect(() => {
    if (!canSelect) return;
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
        const box = root.getBoundingClientRect();
        // On touch screens the system's own menu sits above a selection, so the menu goes below it.
        const below = window.matchMedia('(pointer: coarse)').matches;
        // Placed inside the reader's own box (it scrolls with the page, nothing is fixed), kept off its edges.
        const x = Math.min(Math.max(rect.left + rect.width / 2 - box.left, 120), Math.max(120, box.width - 120));
        const y = (below ? rect.bottom + 10 : rect.top - 10) - box.top;
        setQuote({ text: text.slice(0, 2000), page: pageNo, x, y, below, sel: anchorRange(range, text) });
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

  /** Highlight or Note on the match the find is on: the keyboard's way to mark a passage. */
  const markHit = (action: SelectionAction) => {
    const range = activeFind.current;
    const hitNow = hits[hitIndex];
    if (!range || !hitNow) return;
    const sel = anchorRange(range, hitNow.snippet);
    if (sel) action.run(sel);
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

  // The title shows in the strip once the placard has gone up out of sight.
  useEffect(() => {
    const el = introRef.current;
    if (!el || typeof IntersectionObserver === 'undefined') return;
    const io = new IntersectionObserver(([e]) => setPast(!!e && !e.isIntersecting && e.boundingClientRect.top < 0));
    io.observe(el);
    return () => io.disconnect();
  }, [status.kind]);

  const total = doc?.numPages ?? 0;
  const pct = new Intl.NumberFormat(i18n.language, { style: 'percent', maximumFractionDigits: 0 }).format(scale);
  const hit = hits[hitIndex];

  const pages = useMemo(() => sizes.map((s, i) => ({ ...s, n: i + 1 })), [sizes]);

  if (status.kind === 'failed') return null;

  const ready = status.kind === 'ready';
  const closeFind = () => {
    setFindOpen(false);
    document.querySelector<HTMLElement>(`[aria-controls="${findId}"]`)?.focus();
  };
  const toggleFind = () => {
    setFindOpen((o) => !o);
    window.setTimeout(() => findRef.current?.focus(), 0);
  };
  const goFromContents = (n: number) => {
    setContentsOpen(false);
    // the strip is shorter once the block has closed: scroll after it has
    window.setTimeout(() => goTo(n), 0);
  };
  const findCount =
    query.trim().length < 2
      ? ''
      : scanning
        ? t('pp-rd-find-scanning', { defaultValue: 'Reading the pages' })
        : hits.length
          ? t('rr-rd-find-count', {
              defaultValue: '{{n}} of {{total}}',
              n: formatFigure(hitIndex + 1, i18n.language),
              total: formatFigure(hits.length, i18n.language),
            })
          : t('rr-rd-find-none', { defaultValue: 'Not found' });

  return (
    <div className="rd">
      {ready ? (
        <ReaderTools
          lead={lead}
          trail={trail}
          page={page}
          total={total}
          onGo={(n) => goTo(n)}
          past={past}
          download={download ?? null}
          contents={{ open: contentsOpen, toggle: () => setContentsOpen((o) => !o), controls: contentsId }}
          find={{ open: findOpen, toggle: toggleFind, controls: findId }}
          zoom={{
            pct,
            fit: zoom === 'fit',
            canLess: scale > ZOOMS[0]! + 0.01,
            canMore: scale < ZOOMS[ZOOMS.length - 1]! - 0.01,
            less: () => setZoom(nearestZoom(scale, -1)),
            more: () => setZoom(nearestZoom(scale, 1)),
            reset: () => setZoom('fit'),
          }}
        >
          {findOpen ? (
            <div className="rd-find" id={findId} data-rd-tool-open="" role="search" aria-label={t('rr-rd-find', { defaultValue: 'Find in this PDF' })}>
              <div className="rd-find-row">
                <div className="pp-field rd-find-field">
                  <label className="pp-vh" htmlFor={`${findId}-q`}>
                    {t('rr-rd-find', { defaultValue: 'Find in this PDF' })}
                  </label>
                  <input
                    id={`${findId}-q`}
                    ref={findRef}
                    className="pp-field-input"
                    type="search"
                    value={query}
                    onChange={(e) => setQuery(e.target.value)}
                    onKeyDown={(e) => {
                      if (e.key === 'Enter') {
                        e.preventDefault();
                        step(e.shiftKey ? -1 : 1);
                      } else if (e.key === 'Escape') {
                        e.stopPropagation();
                        closeFind();
                      }
                    }}
                    placeholder={t('rr-rd-find-hint', { defaultValue: 'A word or phrase' })}
                    autoComplete="off"
                    enterKeyHint="search"
                  />
                </div>
                <span className="rd-find-count" role="status" aria-live="polite">
                  {findCount}
                </span>
                <Act onClick={() => step(-1)} disabled={!hits.length}>
                  {t('rr-rd-find-prev', { defaultValue: 'Previous' })}
                </Act>
                <Act onClick={() => step(1)} disabled={!hits.length}>
                  {t('rr-rd-find-next', { defaultValue: 'Next' })}
                </Act>
                {hit && selectionActions?.length
                  ? selectionActions.map((a) => (
                      <Act key={a.id} onClick={() => markHit(a)}>
                        {a.label}
                      </Act>
                    ))
                  : null}
                <Act onClick={closeFind}>{t('rr-close', { defaultValue: 'Close' })}</Act>
              </div>
              {hit ? (
                <p className="rd-find-snippet">
                  <span className="rd-find-where">{t('rr-rd-page-n', { defaultValue: 'p. {{n}}', n: formatFigure(hit.page, i18n.language) })}</span>{' '}
                  <bdi dir="auto">{hit.snippet}</bdi>
                </p>
              ) : null}
            </div>
          ) : null}
          {contentsOpen ? (
            <div
              className="rd-contents-block"
              id={contentsId}
              data-rd-tool-open=""
              role="region"
              aria-label={t('rr-rd-contents', { defaultValue: 'Contents' })}
              onKeyDown={(e) => {
                if (e.key === 'Escape') setContentsOpen(false);
              }}
            >
              <Contents outline={outline} page={page} onGo={goFromContents} fallback={<FoundHeadings state={headings.state} onStart={headings.start} onStop={headings.stop} page={page} onGo={goFromContents} />} />
            </div>
          ) : null}
        </ReaderTools>
      ) : null}

      <div ref={introRef}>{intro}</div>

      {ready && folds ? <div className="rd-folds">{folds(api, wide)}</div> : null}

      <div className="rd-stage" ref={columnRef} data-notes={wide && notesFor ? '' : undefined}>
        {status.kind === 'loading' ? (
          <Loading lines={4} label={t('pp-rd-opening', { defaultValue: 'Opening the PDF' })} />
        ) : (
          <div className="rd-pages" aria-label={title} role="document">
            {pages.map((p) => (
              <div key={p.n} className="rd-row">
                <div
                  ref={(el) => {
                    sheetEls.current[p.n - 1] = el;
                  }}
                  className="rd-leaf"
                  data-page={p.n}
                  style={{ width: Math.floor(p.w * scale), height: Math.floor(p.h * scale), '--total-scale-factor': scale } as CSSProperties}
                  aria-label={t('rr-rd-page-n-of', { defaultValue: 'Page {{n}} of {{total}}', n: p.n, total })}
                  role="region"
                >
                  <canvas className="rd-canvas" aria-hidden="true" />
                  <div className="textLayer" />
                  <span className="rd-leaf-no" aria-hidden="true">
                    {formatFigure(p.n, i18n.language)}
                  </span>
                </div>
                {wide && notesFor ? <div className="rd-notes">{notesFor(p.n, api)}</div> : null}
              </div>
            ))}
          </div>
        )}

        {quote && (quoteSource || (quote.sel && selectionActions?.length)) ? (
          <div
            className="rd-quote"
            data-rd-tool-open=""
            role="group"
            aria-label={t('rr-rd-sel-label', { defaultValue: 'The selected text' })}
            data-below={quote.below ? 'true' : undefined}
            style={{ left: quote.x, top: quote.y }}
            onMouseDown={(e) => e.preventDefault()}
          >
            {quoteSource ? (
              <button type="button" className="pp-act" onClick={() => void copyQuote()}>
                {t('rr-rd-quote', { defaultValue: 'Copy as a quote' })}
              </button>
            ) : null}
            {quote.sel
              ? selectionActions?.map((a) => (
                  <button key={a.id} type="button" className="pp-act" onClick={() => runAction(a)}>
                    {a.label}
                  </button>
                ))
              : null}
          </div>
        ) : null}
      </div>
      <p className="pp-vh" aria-live="polite">
        {said}
      </p>
    </div>
  );
}
