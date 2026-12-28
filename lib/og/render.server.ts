import { cpuGate } from '@/lib/images/cpu-gate.server';

/**
 * perf: a link-unfurl burst (Discord/Slack/crawlers hitting the same card URL concurrently) used to draw the card once
 * PER request on a cache miss. Concurrent callers for the same key now share one render; the entry is removed when it
 * settles, so a failure is never memoized.
 *
 * Every render runs through the process-wide {@link cpuGate}: the cards, the sharp tile and the art encodes share the
 * libuv threadpool with DNS, fs and crypto, and the image-variant routes were the only ones gated. A full queue rejects
 * with `CpuGateFullError`, which `defineHandler` answers as 503 + Retry-After.
 */
const inflight = new Map<string, Promise<Buffer>>();

export function dedupeOgRender(key: string, render: () => Promise<Buffer>): Promise<Buffer> {
  const existing = inflight.get(key);
  if (existing) return existing;
  const p = cpuGate.run(render).finally(() => {
    if (inflight.get(key) === p) inflight.delete(key);
  });
  inflight.set(key, p);
  return p;
}
