/**
 * What a page cost this browser, for the colophon at the foot of the sheet (FINAL.md principle 10 and section 13).
 * Measured, never estimated. `usePageCost` counts the requests, bytes, font files and images the browser fetched for
 * the current page: the document and everything after it on a first load, and everything since the navigation began
 * on a later one. It listens for resource entries (a PerformanceObserver), so nothing polls and nothing runs per
 * frame. On the server, and in a browser without Resource Timing, it is null and the colophon prints no figure.
 */
import { useEffect, useState } from 'react';
import { useRouter } from '@tanstack/react-router';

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
