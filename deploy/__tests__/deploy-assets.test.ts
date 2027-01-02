import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { describe, expect, it } from 'vitest';
import { deployCode } from './deploy-code';

const read = (file: string) => readFileSync(resolve(import.meta.dirname, '../..', file), 'utf8');
const workflow = read('.github/workflows/deploy.yml');
const deploySh = deployCode();

/** The text of one top-level job of deploy.yml (from `  name:` to the next job). */
function job(name: string): string {
  const from = workflow.indexOf(`\n  ${name}:\n`);
  if (from < 0) throw new Error(`deploy.yml has no ${name} job`);
  const next = workflow.slice(from + 1).search(/\n {2}[a-z][a-z0-9-]*:\n/);
  return next < 0 ? workflow.slice(from) : workflow.slice(from, from + 1 + next);
}

describe('static assets are published by CI, not by the VPS', () => {
  const assets = job('assets');

  it('publishes the same content hashes the image build bakes into the client', () => {
    expect(assets).toContain("needs.changes.outputs.candidate == 'true'");
    expect(assets).toContain('STATIC_ASSET_VERSIONS=$(node scripts/static-asset-versions.mjs)');
    expect(assets).toContain('node scripts/sync-static-assets-to-r2.mjs');
    // The build job derives the versions the same way; the keys only match the bundle if both do.
    expect(job('build')).toContain('STATIC_ASSET_VERSIONS=$(node scripts/static-asset-versions.mjs)');
  });

  it('reads the R2 credentials from the secrets the other asset workflows use', () => {
    for (const name of ['S3_ENDPOINT', 'S3_ACCESS_KEY_ID', 'S3_SECRET_ACCESS_KEY', 'S3_BUCKET', 'S3_REGION']) {
      expect(assets).toContain(`${name}: \${{ secrets.${name} }}`);
    }
    expect(assets).toContain("S3_FORCE_PATH_STYLE: 'false'");
  });

  it('checks the CDN serves what was published, failing only on a 404', () => {
    expect(assets).toContain('Verify the CDN serves what was published');
    expect(assets).toContain('PROD_VITE_CDN_BASE_URL');
    expect(assets).toMatch(/\[ "\$code" = 404 \]/);
    expect(assets).toContain('inconclusive');
  });

  it('holds the release: the gate waits for the job and a failed publish blocks the deploy', () => {
    const gate = job('deploy-gate');
    expect(gate).toMatch(/needs: \[[^\]]*\bassets\b[^\]]*\]/);
    expect(gate).toContain('ASSETS: ${{ needs.assets.result }}');
    expect(gate).toContain('"$ASSETS" != success');
  });

  it('is gone from deploy.sh, which only records that the phase was reached', () => {
    expect(deploySh).not.toContain('sync-static-assets-to-r2');
    expect(deploySh).not.toContain('BG_R2_PID');
    expect(deploySh).not.toContain('io.rmh.static-asset-versions');
    expect(deploySh).toContain('release_event assets-published');
  });
});
