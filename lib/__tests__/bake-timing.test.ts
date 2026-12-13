import { describe, expect, it } from 'vitest';
import { parseBakeLog, parseCriticalChain, renderBakeTiming, renderCriticalChain, renderRunner } from '../../.github/scripts/bake-timing.mjs';

const log = [
  '#1 [internal] load build definition from Dockerfile',
  '#1 DONE 0.1s',
  '#7 [web vite-builder 6/9] RUN rm -rf .output && pnpm exec vite build',
  '#7 0.412 vite v8 building for production...',
  '#7 DONE 118.4s',
  '#8 [web deps 3/6] COPY package.json ./',
  '#8 CACHED',
  '#9 exporting to image',
  '#9 pushing layers 9.8s done',
  '#9 DONE 12.3s',
  '#10 [web a | b 1/2] RUN echo hi',
  '#10 DONE 2.0s',
].join('\n');

describe('bake timing', () => {
  it('pairs each step name with its DONE time and counts cache hits', () => {
    const steps = parseBakeLog(log);
    expect(steps.find((step) => step.id === '7')).toMatchObject({ seconds: 118.4, cached: false });
    expect(steps.find((step) => step.id === '8')).toMatchObject({ seconds: 0, cached: true });
    expect(steps).toHaveLength(5);
  });
  it('lists the slowest steps first and keeps table cells intact', () => {
    const markdown = renderBakeTiming(parseBakeLog(log));
    expect(markdown).toContain('5 steps, 1 cached');
    expect(markdown.indexOf('118.4')).toBeLessThan(markdown.indexOf('12.3'));
    expect(markdown).toContain('a \\| b');
    expect(markdown).not.toContain('COPY package.json');
  });
});

/** candidate-image.yml stamps each line with the epoch time it was read at. */
const stamp = (lines: Array<[number, string]>) => lines.map(([at, line]) => `${(1765270000 + at).toFixed(6)} ${line}`).join('\n');

describe('the web critical chain', () => {
  it('says prisma generate ran, which step first missed, and when the Vite build started', () => {
    const missed = stamp([
      [0, '#1 [internal] load local bake definitions'],
      [10, '#70 [web deps 6/6] RUN --mount=type=cache pnpm install --frozen-lockfile'],
      [10, '#70 CACHED'],
      [10, '#72 [web prisma-generate 1/3] COPY prisma/schema ./prisma/schema'],
      [10, '#72 CACHED'],
      [10, '#82 [web prisma-generate 2/3] COPY prisma.config.ts ./'],
      [12, '#82 extracting sha256:ffb2a7e7 0.2s done'],
      [17, '#82 DONE 7.0s'],
      [27, '#84 [web prisma-generate 3/3] RUN pnpm exec prisma generate'],
      [62, '#84 35.60 ✔ Generated Prisma Client (v7.10.1) to ./node_modules/.pnpm/@prisma+client'],
      [63, '#84 DONE 37.0s'],
      [64, '#89 [web vite-builder 5/5] RUN pnpm exec vite build'],
      [65, '#89 0.412 vite v8 building for production...'],
    ]);
    const chain = parseCriticalChain(missed);
    expect(chain.generated).toBe(true);
    expect(chain.viteAfter).toBeCloseTo(64);
    expect(chain.chain).toEqual([
      { stage: 'deps', step: 6, of: 6, outcome: 'cached' },
      { stage: 'prisma-generate', step: 1, of: 3, outcome: 'cached' },
      { stage: 'prisma-generate', step: 2, of: 3, outcome: 'done' },
      { stage: 'prisma-generate', step: 3, of: 3, outcome: 'ran' },
    ]);
    const markdown = renderCriticalChain(chain);
    expect(markdown).toContain('prisma generate: **ran**');
    expect(markdown).toContain('not reported CACHED: prisma-generate 2/3');
    expect(markdown).toContain('Vite build started 64 s after');
    // The stamps do not change the per-step table.
    expect(parseBakeLog(missed).find((step) => step.id === '84')).toMatchObject({ seconds: 37, cached: false });
  });

  it('counts a hit whose layer is fetched later as cached, and needs stamps only for the start time', () => {
    const hit = [
      '#83 [web prisma-generate 3/3] RUN pnpm exec prisma generate',
      '#83 CACHED',
      '#83 [web prisma-generate 3/3] RUN pnpm exec prisma generate',
      '#83 sha256:ffb2a7e7 359.55MB / 359.55MB 6.0s done',
      '#83 DONE 6.7s',
      '#89 [web vite-builder 5/5] RUN pnpm exec vite build',
    ].join('\n');
    const chain = parseCriticalChain(hit);
    expect(chain).toMatchObject({ generated: false, viteAfter: null, chain: [{ stage: 'prisma-generate', step: 3, outcome: 'cached' }] });
    expect(renderCriticalChain(chain)).toContain('not reported CACHED: none');
    expect(renderCriticalChain(chain)).toContain('unknown time');
  });

  it('says nothing for a log without the web chain (a reuse, or the exchange alone)', () => {
    const exchange = ['#5 [exchange deps 2/4] RUN cargo build --release', '#5 CACHED', '#9 exporting to image', '#9 DONE 3.1s'].join('\n');
    expect(renderCriticalChain(parseCriticalChain(exchange))).toBe('');
  });

  it('names the runner the bake ran on, even when the CPU reports no model', () => {
    const neoverse = { model: 'Neoverse-N2' } as never;
    expect(renderRunner([neoverse, neoverse, neoverse, neoverse], 16 * 2 ** 30)).toBe('- runner: 4 CPUs (Neoverse-N2), 16 GB memory\n\n');
    expect(renderRunner([{ model: '' } as never, { model: '' } as never], 8 * 2 ** 30)).toBe(
      '- runner: 2 CPUs (model not reported), 8 GB memory\n\n',
    );
  });
});
