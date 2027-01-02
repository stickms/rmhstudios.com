#!/usr/bin/env node
/* eslint-disable no-console -- CI script */
/**
 * Opens one GitHub issue when a page has been over its speed budget on two runs in a row, keeps it up to date while
 * that lasts, and closes it when every page is back inside. One slow run alone says nothing: the probe crosses the
 * public internet.
 *
 *   node scripts/ci/synthetic-perf-issue.mjs <today's summary.json> <the run before's summary.json>
 */
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import { pathToFileURL } from 'node:url';

const TITLE = 'Pages over their speed budget';
const MARK = '<!-- synthetic-perf -->';

/** The measures over budget on both runs, by page. A run with samples missing says nothing about speed. */
export function overTwice(today, before) {
  const measured = (row) => row.breaches.filter((name) => !/missing$|^Samples /.test(name));
  return today.flatMap((row) => {
    const last = before.find((other) => other.routePath === row.routePath);
    const both = last ? measured(row).filter((name) => measured(last).includes(name)) : [];
    return both.length ? [{ ...row, breaches: both }] : [];
  });
}

/** Whether every page was measured whole and is inside its budget. */
export function allInside(today) {
  return today.length > 0 && today.every((row) => row.breaches.length === 0);
}

export function issueBody(slow, runUrl) {
  const pages = slow.map(({ routePath, merged, thresholds, breaches, elements }) => {
    const lcp = `largest paint ${Math.round(merged.lcpMs)} ms (budget ${thresholds.lcpMs} ms)`;
    const element = elements[0] ? `, largest element \`${elements[0]}\`` : '';
    return `- \`${routePath}\`: over on ${breaches.join(', ')}; ${lcp}${element}`;
  });
  return [
    MARK,
    'These pages were over budget on the last two daily runs of `synthetic-perf`:',
    '',
    ...pages,
    '',
    `Latest run: ${runUrl}`,
    '',
    'This issue is updated by each run and closes itself when every page is inside its budget.',
  ].join('\n');
}

function read(file) {
  try {
    return JSON.parse(fs.readFileSync(file, 'utf8'));
  } catch {
    return [];
  }
}

function main() {
  const [today, before] = process.argv.slice(2).map(read);
  const gh = (...args) => execFileSync('gh', args, { encoding: 'utf8' });
  const listed = gh('issue', 'list', '--state', 'open', '--limit', '200', '--json', 'number,body');
  const open = JSON.parse(listed).find((issue) => issue.body.startsWith(MARK));
  const slow = overTwice(today, before);
  if (slow.length) {
    const { GITHUB_SERVER_URL, GITHUB_REPOSITORY, GITHUB_RUN_ID } = process.env;
    const body = issueBody(slow, `${GITHUB_SERVER_URL}/${GITHUB_REPOSITORY}/actions/runs/${GITHUB_RUN_ID}`);
    if (open) gh('issue', 'edit', String(open.number), '--body', body);
    else gh('issue', 'create', '--title', TITLE, '--body', body);
  } else if (open && allInside(today)) {
    gh('issue', 'close', String(open.number), '--comment', 'Every page was inside its budget on the latest run.');
  }
  console.log(slow.length ? `over budget twice: ${slow.map((row) => row.routePath).join(', ')}` : 'nothing to report');
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) main();
