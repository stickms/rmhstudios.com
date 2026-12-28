/* eslint-disable no-console -- CI report */
/**
 * Per-step timing of a `docker buildx bake --progress=plain` log, as a markdown table for the job summary.
 *
 * The image build is one opaque step in the Actions log. This shows which BuildKit steps (the Vite build, server
 * bundles, Go, layer export, push, cache import) take the time, and how many were cache hits, so the next
 * optimisation is chosen from a measurement. Plain progress prints `#<id> <step name>` when a step starts and
 * `#<id> DONE <seconds>s` or `#<id> CACHED` when it ends.
 *
 * A line may start with the epoch time it was read at (`<seconds.fraction> #<id> ...`; candidate-image.yml stamps
 * its bake log so). Then the summary also says how long after the bake's first line the Vite build started: the
 * web image's critical chain is deps -> the vite-builder RUN, and every second before that RUN is on it. It also says,
 * from any log, which step of deps first missed the cache.
 */
import { readFileSync, appendFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { pathToFileURL } from 'node:url';
import { cpus, totalmem } from 'node:os';

/** A line without its optional leading epoch stamp, and the stamp in seconds (null without one). */
function unstamp(line) {
  const stamped = /^(\d+[.,]\d+) (.*)$/.exec(line);
  return stamped ? { at: Number(stamped[1].replace(',', '.')), line: stamped[2] } : { at: null, line };
}

export function parseBakeLog(text) {
  const names = new Map();
  const steps = new Map();
  for (const raw of text.split('\n')) {
    const { line } = unstamp(raw);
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

/**
 * The web image's critical chain: each deps step's outcome, and, from a stamped log, the seconds from the first line to
 * the vite-builder RUN's first line. Outcomes: 'cached' when BuildKit said CACHED for the step at any point (a hit whose layer is fetched
 * later prints a DONE after it); 'ran' when the step printed command output (`#<id> <seconds> <text>`: a RUN that
 * executed); 'done' when it ended otherwise. Plain progress cannot tell a COPY that executed from a hit whose layers
 * were fetched under the step's own number, so 'done' is either.
 */
export function parseCriticalChain(text) {
  const names = new Map();
  const cached = new Set();
  const ended = new Set();
  const printed = new Set();
  let first = null;
  let viteStart = null;
  for (const raw of text.split('\n')) {
    const { at, line } = unstamp(raw);
    if (at !== null && first === null) first = at;
    const match = /^#(\d+) (.*)$/.exec(line);
    if (!match) continue;
    const [, id, rest] = match;
    if (!names.has(id)) {
      names.set(id, rest.trim());
      if (viteStart === null && at !== null && /^\[web vite-builder \d+\/\d+\] RUN /.test(rest)) viteStart = at;
    }
    if (rest.trim() === 'CACHED') cached.add(id);
    else if (/^DONE /.test(rest)) ended.add(id);
    else if (/^\d+\.\d+ /.test(rest)) printed.add(id);
  }
  const chain = [];
  for (const [id, name] of names) {
    const step = /^\[web (deps) (\d+)\/(\d+)\]/.exec(name);
    if (!step || (!cached.has(id) && !ended.has(id))) continue;
    const outcome = cached.has(id) ? 'cached' : printed.has(id) ? 'ran' : 'done';
    chain.push({ stage: step[1], step: Number(step[2]), of: Number(step[3]), outcome });
  }
  chain.sort((a, b) => a.step - b.step);
  const viteAfter = first !== null && viteStart !== null ? viteStart - first : null;
  return { chain, viteAfter };
}

/** The critical chain as markdown, or nothing when the log has no web deps steps. */
export function renderCriticalChain({ chain, viteAfter }) {
  if (!chain.length) return '';
  const firstMiss = chain.find((step) => step.outcome !== 'cached');
  return [
    '### Image build — the web critical chain',
    '',
    `- first deps step not reported CACHED: ${firstMiss ? `${firstMiss.stage} ${firstMiss.step}/${firstMiss.of}` : 'none'}`,
    `- ${chain.map((step) => `${step.stage} ${step.step}/${step.of} ${step.outcome}`).join(', ')}`,
    `- Vite build started ${viteAfter === null ? 'at an unknown time (the log has no timestamps)' : `${viteAfter.toFixed(0)} s after the bake's first line`}`,
    '',
    '',
  ].join('\n');
}

/**
 * The machine the bake ran on. The same Vite build took 61-68 s on some arm64 runners and 97-108 s on others with the
 * same modules (2026-12-09), so a build's timing says little without its CPU: this line lets the summaries be grouped
 * by runner before trialling a larger ARM64_BUILD_RUNNER.
 */
export function renderRunner(cpus, totalBytes) {
  const models = [...new Set(cpus.map((cpu) => (cpu.model || '').trim()).filter(Boolean))];
  const model = models.length ? models.join(', ') : 'model not reported';
  return `- runner: ${cpus.length} CPUs (${model}), ${(totalBytes / 2 ** 30).toFixed(0)} GB memory\n\n`;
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
  const text = readFileSync(file, 'utf8');
  const markdown =
    renderCriticalChain(parseCriticalChain(text)) +
    renderRunner(cpus(), totalmem()) +
    renderBakeTiming(parseBakeLog(text));
  console.log(markdown);
  if (process.env.GITHUB_STEP_SUMMARY) appendFileSync(process.env.GITHUB_STEP_SUMMARY, markdown);
}
