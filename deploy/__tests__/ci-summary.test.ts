import { spawnSync } from 'node:child_process';
import { resolve } from 'node:path';
import { describe, expect, it } from 'vitest';

import { ciSummary } from '../ci-summary.mjs';

const script = resolve(import.meta.dirname, '../ci-summary.mjs');
const deploySh = resolve(import.meta.dirname, '../../deploy.sh');

const ciRows = [
  '✅ Typecheck · 1m 02s',
  '✅ Lint · 48s',
  '✅ Unit tests 1/3 · 4m 10s',
  '⏭️ Dependency audit',
  '✅ Images built + pushed · 3m 30s',
].join('\n');

const message = {
  timestamp: '2026-12-07T15:00:00.000000+00:00',
  edited_timestamp: '2026-12-07T15:07:12.000000+00:00',
  embeds: [{ title: 'handing off', fields: [{ name: 'CI', value: ciRows }] }],
};

describe('ci-summary', () => {
  it('folds the CI checklist into one line with the build-to-handoff time', () => {
    expect(ciSummary(message)).toEqual({ name: 'CI', value: '✅ 4/5 checks passed · ⏭️ 1 skipped · 7m 12s' });
  });

  it('flags a row that did not pass', () => {
    const failed = { ...message, embeds: [{ fields: [{ name: 'CI', value: '✅ Lint\n❌ Typecheck' }] }] };
    expect(ciSummary(failed)?.value).toBe('⚠️ 1/2 checks passed · 7m 12s');
  });

  it('gives nothing when the embed has no CI field', () => {
    expect(ciSummary({ embeds: [{ fields: [{ name: 'Pipeline', value: '⬜ Fetch code' }] }] })).toBeNull();
    expect(ciSummary({})).toBeNull();
  });

  it('prints the field as JSON, and nothing for a body that is not JSON', () => {
    const ok = spawnSync('node', [script], { input: JSON.stringify(message), encoding: 'utf8' });
    expect(JSON.parse(ok.stdout)).toEqual(ciSummary(message));
    const bad = spawnSync('node', [script], { input: '<html>502</html>', encoding: 'utf8' });
    expect(bad.status).toBe(0);
    expect(bad.stdout).toBe('');
  });

  it('keeps the CI line above the deploy Pipeline field in deploy.sh', () => {
    const run = (ciField: string) =>
      spawnSync(
        'bash',
        [
          '-c',
          `eval "$(sed -n '/^STAGE_KEYS=/,/^DEPLOY_ANNOUNCED=0/p;/^fmt_dur()/,/^}/p;/^stage_fields_json()/,/^}/p' "$1")"
           DEPLOY_CI_FIELD="$2"; stage_fields_json running`,
          'bash',
          deploySh,
          ciField,
        ],
        { encoding: 'utf8' },
      ).stdout;
    const field = JSON.stringify({ name: 'CI', value: '✅ 9/9 checks passed · 7m 12s' });
    const withCi = JSON.parse(run(field));
    expect(withCi.map((f: { name: string }) => f.name)).toEqual(['CI', 'Pipeline']);
    expect(JSON.parse(run('')).map((f: { name: string }) => f.name)).toEqual(['Pipeline']);
  });
});
