/**
 * One flush per frame for the stream. A WebSocket delivers every message in a task of its own, so a 250 ms tick of
 * tickers, book deltas, trades and candles was dozens of store writes, each its own React commit. Queued here and
 * run together in one frame callback, React batches them into one commit. Nothing is dropped or merged: every
 * message reaches its handler, in arrival order, at most one frame late. A hidden tab gets no frames, so a timer
 * flushes too (whichever comes first), which keeps the queue bounded.
 */
import type { ExchangeSource, StreamHandler } from './source';

/** The timer's flush when no frame comes (a hidden tab; browsers stretch it to about a second there). */
const FALLBACK_MS = 100;

export function frameBatched<S extends ExchangeSource>(source: S): S {
  const queue: (() => void)[] = [];
  let frame: number | null = null;
  let timer: ReturnType<typeof setTimeout> | null = null;

  const flush = () => {
    if (frame !== null) cancelAnimationFrame(frame);
    if (timer !== null) clearTimeout(timer);
    frame = timer = null;
    for (const run of queue.splice(0)) run();
  };
  const schedule = () => {
    if (timer !== null) return;
    timer = setTimeout(flush, FALLBACK_MS);
    // One frame per batch, never re-requested from its own callback (lib/__tests__/raf-loop-allowlist.test.ts).
    if (typeof requestAnimationFrame === 'function') frame = requestAnimationFrame(flush);
  };

  const subscribe = source.subscribe.bind(source);
  source.subscribe = (channels: string[], onMessage: StreamHandler) => {
    let live = true;
    const off = subscribe(channels, (msg) => {
      queue.push(() => {
        if (live) onMessage(msg);
      });
      schedule();
    });
    return () => {
      live = false;
      off();
    };
  };
  return source;
}
