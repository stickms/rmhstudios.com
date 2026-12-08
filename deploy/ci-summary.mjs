#!/usr/bin/env node
// One-line CI result for the deploy's Discord embed.
//
// GitHub Actions fills the embed with a "CI" checklist field (ci-checklist.sh), one row per check. When the VPS takes
// the embed over, deploy.sh replaces the fields with its own Pipeline checklist, which used to drop every CI row. Before
// its first edit, deploy.sh fetches the message and pipes it here; this prints the field to keep, folded to one line:
//
//   {"name":"CI","value":"✅ 9/9 checks passed · 7m 12s"}
//
// The time is build start (the message was posted) to the gate's hand-off (its last edit). Prints nothing when the
// message has no CI field (a manual deploy, or Discord unreachable), so the embed just goes without the line.
//
// Usage: node deploy/ci-summary.mjs < message.json

import { pathToFileURL } from 'node:url';

function fmt(secs) {
  return secs >= 60 ? `${Math.floor(secs / 60)}m ${String(secs % 60).padStart(2, '0')}s` : `${secs}s`;
}

export function ciSummary(message) {
  const field = (message?.embeds?.[0]?.fields ?? []).find((f) => f?.name === 'CI');
  if (!field || typeof field.value !== 'string') return null;
  const rows = field.value.split('\n').filter((row) => row.trim() !== '');
  if (rows.length === 0) return null;
  const passed = rows.filter((row) => row.startsWith('✅')).length;
  const skipped = rows.filter((row) => row.startsWith('⏭️')).length;
  const other = rows.length - passed - skipped;

  const parts = [`${other === 0 ? '✅' : '⚠️'} ${passed}/${rows.length} checks passed`];
  if (skipped > 0) parts.push(`⏭️ ${skipped} skipped`);
  const start = Date.parse(message.timestamp ?? '');
  const end = Date.parse(message.edited_timestamp ?? '');
  if (Number.isFinite(start) && Number.isFinite(end) && end > start) parts.push(fmt(Math.round((end - start) / 1000)));
  return { name: 'CI', value: parts.join(' · ') };
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  let input = '';
  process.stdin.setEncoding('utf8');
  process.stdin.on('data', (chunk) => (input += chunk));
  process.stdin.on('end', () => {
    try {
      const field = ciSummary(JSON.parse(input));
      if (field) process.stdout.write(`${JSON.stringify(field)}\n`);
    } catch {
      // Not JSON (an error page, an empty body): no CI line, never a failed deploy.
    }
  });
}
