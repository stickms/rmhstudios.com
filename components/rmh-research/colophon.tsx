/**
 * The colophon's two inputs (FINAL.md principle 10 and section 13): what this page read, from which source and
 * when, and what it cost this browser. Both are measured, never estimated.
 *
 *  - Reads. A page that has data from a source says so with `useColophonRead('OpenAlex', readAt)`. The colophon
 *    names each source once with the latest time it was read. A page that reports nothing shows no read line.
 *  - Cost. `usePageCost` counts the requests, bytes, font files and images the browser fetched for the current page:
 *    the document and everything after it on a first load, and everything since the navigation began on a later one.
 *    It listens for resource entries (a PerformanceObserver), so nothing polls and nothing runs per frame. On the
 *    server, and in a browser without Resource Timing, it is null and the colophon prints no figure for it.
 */
import { createContext, useCallback, useContext, useEffect, useMemo, useState, type ReactNode } from 'react';
import { useRouter } from '@tanstack/react-router';

// ── cost ─────────────────────────────────────────────────────────────────

/** The fields of a Resource Timing or Navigation Timing entry the summary reads. */
export interface ResourceLike {
  name: string;
  entryType: string;
  initiatorType?: string;
  startTime: number;
  transferSize?: number;
  encodedBodySize?: number;
}

export interface PageCost {
  /** Requests the browser made for the page, the document included on a first load. */
  requests: number;
  /** Bytes over the network (transfer size: a file served from the browser's cache counts 0). */
  bytes: number;
  /** Font files the page used. */
  fonts: number;
  /** Their size as files (encoded body size, so a cached font still counts its weight). */
  fontBytes: number;
  /** Pictures the page fetched: img and image elements, and picture files fetched any other way. */
  images: number;
}

const FONT_FILE = /\.(?:woff2?|ttf|otf)(?:[?#]|$)/i;
const PICTURE_FILE = /\.(?:png|jpe?g|gif|webp|avif|svg|ico|bmp)(?:[?#]|$)/i;

/** Sum what the browser fetched from `since` (ms on the performance clock) onwards. Pure, so it is tested alone. */
export function summariseResources(entries: readonly ResourceLike[], since: number): PageCost {
  const cost: PageCost = { requests: 0, bytes: 0, fonts: 0, fontBytes: 0, images: 0 };
  for (const e of entries) {
    if (e.entryType !== 'resource' && e.entryType !== 'navigation') continue;
    if (e.startTime < since) continue;
    cost.requests += 1;
    cost.bytes += Math.max(0, e.transferSize ?? 0);
    if (FONT_FILE.test(e.name)) {
      cost.fonts += 1;
      cost.fontBytes += Math.max(0, e.encodedBodySize ?? 0);
    } else if (e.initiatorType === 'img' || e.initiatorType === 'image' || PICTURE_FILE.test(e.name)) {
      cost.images += 1;
    }
  }
  return cost;
}

/** Kilobytes for the colophon: whole numbers, 1 KB for anything above 0 and under 1 KB. */
export function kilobytes(bytes: number): number {
  if (bytes <= 0) return 0;
  return Math.max(1, Math.round(bytes / 1024));
}

function sameCost(a: PageCost | null, b: PageCost): boolean {
  return (
    !!a && a.requests === b.requests && a.bytes === b.bytes && a.fonts === b.fonts && a.fontBytes === b.fontBytes && a.images === b.images
  );
}

/** What the current page cost this browser, or null before it is measured (always null on the server). */
export function usePageCost(): PageCost | null {
  const router = useRouter();
  const [cost, setCost] = useState<PageCost | null>(null);
  useEffect(() => {
    if (typeof performance === 'undefined' || typeof PerformanceObserver === 'undefined') return;
    if (typeof performance.getEntriesByType !== 'function') return;
    let since = 0;
    let seen: ResourceLike[] = [
      ...(performance.getEntriesByType('navigation') as unknown as ResourceLike[]),
      ...(performance.getEntriesByType('resource') as unknown as ResourceLike[]),
    ];
    const update = () => {
      const next = summariseResources(seen, since);
      setCost((prev) => (sameCost(prev, next) ? prev : next));
    };
    const observer = new PerformanceObserver((list) => {
      seen = seen.concat(list.getEntries() as unknown as ResourceLike[]);
      update();
    });
    observer.observe({ type: 'resource' });
    // A later page counts from the moment its navigation begins, so its loader's requests are its own.
    const unsubscribe = router.subscribe('onBeforeNavigate', () => {
      since = performance.now();
      seen = [];
      update();
    });
    update();
    return () => {
      observer.disconnect();
      unsubscribe();
    };
  }, [router]);
  return cost;
}

// ── reads ────────────────────────────────────────────────────────────────

export interface ColophonRead {
  source: string;
  readAt: string;
}

interface ColophonContext {
  reads: readonly ColophonRead[];
  report: (read: ColophonRead) => () => void;
}

const Ctx = createContext<ColophonContext | null>(null);

/** Holds what the page reports it read. The layout renders it around the page and the colophon. */
export function ColophonProvider({ children }: { children: ReactNode }) {
  const [reads, setReads] = useState<readonly ColophonRead[]>([]);
  const report = useCallback((read: ColophonRead) => {
    setReads((prev) => [...prev, read]);
    return () =>
      setReads((prev) => {
        const i = prev.indexOf(read);
        return i < 0 ? prev : [...prev.slice(0, i), ...prev.slice(i + 1)];
      });
  }, []);
  const value = useMemo(() => ({ reads, report }), [reads, report]);
  return <Ctx.Provider value={value}>{children}</Ctx.Provider>;
}

/**
 * A page says it read `source` at `readAt` (an ISO time from the response). Nothing is reported while either is
 * missing; the report is withdrawn when the page unmounts or the read changes.
 */
export function useColophonRead(source: string | null | undefined, readAt: string | null | undefined): void {
  const ctx = useContext(Ctx);
  const report = ctx?.report;
  useEffect(() => {
    if (!report || !source || !readAt) return;
    return report({ source, readAt });
  }, [report, source, readAt]);
}

/** Each source once, with the latest time it was read, in the order the sources were first reported. */
export function latestReads(reads: readonly ColophonRead[]): ColophonRead[] {
  const by = new Map<string, ColophonRead>();
  for (const r of reads) {
    const had = by.get(r.source);
    if (!had || Date.parse(r.readAt) > Date.parse(had.readAt)) by.set(r.source, r);
  }
  return [...by.values()];
}

/** The reads the page has reported, for the colophon. Empty outside the provider. */
export function useColophonReads(): readonly ColophonRead[] {
  return useContext(Ctx)?.reads ?? [];
}
