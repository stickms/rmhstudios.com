import { describe, expect, it } from 'vitest';
import { parseBakeLog, renderBakeTiming } from '../../.github/scripts/bake-timing.mjs';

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
