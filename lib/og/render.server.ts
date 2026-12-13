import { renderAsync } from '@resvg/resvg-js';
import { cpuGate } from '@/lib/images/cpu-gate.server';

/**
 * perf: shared PNG-render plumbing for the OG card renderers.
 *
 * 1. `dedupeOgRender` — a link-unfurl burst (Discord/Slack/crawlers hitting the
 *    same card URL concurrently) used to run satori + resvg once PER request on
 *    a cache miss. Concurrent callers for the same key now share one render; the
 *    entry is removed when it settles, so a failure is never memoized.
 * 2. `svgToPng` — `new Resvg(svg).render()` is synchronous and blocks the event
 *    loop for the whole rasterization; `renderAsync` does the same work (same
 *    options, same `.asPng()`) on the libuv threadpool.
 * 3. `loadSystemFonts: false` — satori embeds glyphs as `<path>` outlines (it is
 *    never called with `embedFont: false`), so resvg has no `<text>` to resolve
 *    and the default system-font scan is pure construction cost. Measured on
 *    real satori output (scripts/perf-ws6/svgtopng-fonts-bench.mts, interleaved
 *    runs, median of 13): 1200x630 144 -> 56 ms, 1080x1920 141 -> 91 ms, PNG
 *    bytes identical. If a card ever needs `<text>`, drop the option.
 * 4. Every render runs through the process-wide {@link cpuGate}: satori, the sharp tile and art encodes and resvg
 *    share the libuv threadpool with DNS, fs and crypto, and the image-variant routes were the only ones gated. A
 *    full queue rejects with `CpuGateFullError`, which `defineHandler` answers as 503 + Retry-After.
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

/** Rasterize an SVG to a PNG at `width`, off the event loop. */
export async function svgToPng(svg: string, width: number): Promise<Buffer> {
  const rendered = await renderAsync(svg, {
    fitTo: { mode: 'width', value: width },
    font: { loadSystemFonts: false },
  });
  return Buffer.from(rendered.asPng());
}
