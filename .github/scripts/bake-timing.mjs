/* eslint-disable no-console -- CI report */
/**
 * Per-step timing of a `docker buildx bake --progress=plain` log, as a markdown table for the job summary.
 *
 * The image build is one opaque step in the Actions log. This shows which BuildKit steps (the Vite build, server
 * bundles, Go, layer export, push, cache import) take the time, and how many were cache hits, so the next
 * optimisation is chosen from a measurement. Plain progress prints `#<id> <step name>` when a step starts and
 * `#<id> DONE <seconds>s` or `#<id> CACHED` when it ends.
 */
import { readFileSync, appendFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

export function parseBakeLog(text) {
  const names = new Map();
  const steps = new Map();
  for (const line of text.split('\n')) {
    const match = /^#(\d+) (.*)$/.exec(line);
    if (!match) continue;
    const [, id, rest] = match;
    if (!names.has(id)) names.set(id, rest.trim());
    const done = /^DONE ([\d.]+)s/.exec(rest);
    if (done) steps.set(id, { seconds: Number(done[1]), cached: false });
    else if (rest.trim() === 'CACHED') steps.set(id, { seconds: 0, cached: true });
  }
  return [...steps].map(([id, step]) => ({ id, name: names.get(id) ?? `#${id}`, ...step }));
}

export function renderBakeTiming(steps, top = 15) {
  const timed = steps.filter((step) => !step.cached).sort((a, b) => b.seconds - a.seconds);
  const cached = steps.length - timed.length;
  const total = timed.reduce((sum, step) => sum + step.seconds, 0);
  const cell = (text) => text.replace(/\|/g, '\\|').replace(/\s+/g, ' ').slice(0, 110);
  return [
    '### Image build — slowest BuildKit steps',
    '',
    `${steps.length} steps, ${cached} cached. Summed step time ${total.toFixed(0)} s (steps overlap, so this is more than wall-clock).`,
    '',
    '| Seconds | Step |',
    '| ---: | --- |',
    ...timed.slice(0, top).map((step) => `| ${step.seconds.toFixed(1)} | ${cell(step.name)} |`),
    '',
  ].join('\n');
}

if (process.argv[1] && pathToFileURL(resolve(process.argv[1])).href === import.meta.url) {
  const file = process.argv[2];
  if (!file) throw new Error('usage: bake-timing.mjs <bake-progress.log>');
  const markdown = renderBakeTiming(parseBakeLog(readFileSync(file, 'utf8')));
  console.log(markdown);
  if (process.env.GITHUB_STEP_SUMMARY) appendFileSync(process.env.GITHUB_STEP_SUMMARY, markdown);
}
