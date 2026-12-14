/**
 * Finds key passages, stated limitations or headings off the main thread (PR3, F1). The page reads pages with pdf.js
 * and posts their items here one at a time; this worker never loads pdf.js itself, and nothing leaves the browser.
 */
import { findPassages, type FromPassages, type PageItem, type PassageMode, type ToPassages } from '@/lib/rmh-research/passages';

const ctx = self as unknown as { postMessage(m: FromPassages): void; onmessage: ((e: MessageEvent<ToPassages>) => void) | null };

let mode: PassageMode = 'passages';
let total = 0;
let pages: PageItem[][] = [];

ctx.onmessage = (e) => {
  const m = e.data;
  if (m.type === 'start') {
    mode = m.mode;
    total = m.pages;
    pages = [];
    return;
  }
  if (m.type === 'page') {
    pages[m.n - 1] = m.items;
    return;
  }
  try {
    const t0 = performance.now();
    ctx.postMessage({ type: 'progress', phase: 'rank', done: pages.length, total });
    const filled = Array.from({ length: pages.length }, (_, i) => pages[i] ?? []);
    const report = findPassages(filled, mode);
    report.stats.ms = Math.round(performance.now() - t0);
    ctx.postMessage({ type: 'done', report });
  } catch (err) {
    ctx.postMessage({ type: 'error', message: err instanceof Error ? err.message : String(err) });
  }
};
