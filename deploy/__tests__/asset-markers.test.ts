/**
 * The static-asset fast path of a promoted push: scripts/sync-static-assets-to-r2.mjs writes each namespace's
 * completion marker only after every file of it is in the bucket, and .github/scripts/asset-markers.mjs reads the
 * markers from the public CDN, answering "published" only when every namespace the release names has one. Anything
 * else falls back to the full sync (deploy.yml's `assets` job).
 */
import { spawnSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, readFileSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { describe, expect, it } from 'vitest';
import { ASSET_DIRS, assetMarkerBody, assetMarkerKey, checkMarkers, parseVersions } from '../../.github/scripts/asset-markers.mjs';
import { STATIC_ASSET_DIRS, staticAssetVersions } from '../../scripts/static-asset-versions.mjs';
import { syncStaticAssets } from '../../scripts/sync-static-assets-to-r2.mjs';

const hash = (c: string) => c.repeat(64);
const versions = JSON.stringify({ music: hash('a'), models: hash('b') });
const cdn = 'https://cdn.example.test';

/** A CDN that serves the given markers (key -> body) and answers 404 for anything else. */
function fakeCdn(markers: Record<string, unknown>, requests: string[] = []) {
  return (async (url: string) => {
    requests.push(url);
    const key = url.slice(`${cdn}/`.length);
    if (!(key in markers)) return new Response('not found', { status: 404 });
    const body = markers[key];
    return new Response(typeof body === 'string' ? body : JSON.stringify(body), { status: 200 });
  }) as typeof fetch;
}
const both = {
  [assetMarkerKey(hash('a'), 'music')]: assetMarkerBody(hash('a'), 'music', 3),
  [assetMarkerKey(hash('b'), 'models')]: assetMarkerBody(hash('b'), 'models', 1),
};

describe('reading the markers on the CDN', () => {
  it('knows the same namespaces the image build hashes', () => {
    expect(ASSET_DIRS).toEqual(STATIC_ASSET_DIRS);
    expect(assetMarkerKey(hash('a'), 'music')).toBe(`static/${hash('a')}/music.complete.json`);
  });

  it('answers complete only when every namespace of the release has its marker', async () => {
    const requests: string[] = [];
    expect((await checkMarkers(`${cdn}/`, versions, fakeCdn(both, requests))).complete).toBe(true);
    expect(requests.sort()).toEqual([`${cdn}/static/${hash('a')}/music.complete.json`, `${cdn}/static/${hash('b')}/models.complete.json`]);
    const one = { [assetMarkerKey(hash('a'), 'music')]: both[assetMarkerKey(hash('a'), 'music')] };
    const result = await checkMarkers(cdn, versions, fakeCdn(one));
    expect(result.complete).toBe(false);
    expect(result.lines.find((line) => line.startsWith('models:'))).toContain('missing (HTTP 404)');
    expect(result.missing).toBe(true);
  });

  // release-promoted's recheck runs after the probe saw every marker, with the full sync no longer possible in the run:
  // only a definite miss may fail the release there.
  it.each([
    ['a 404', 404, 'not found', true],
    ['a 410', 410, 'gone', true],
    ['a marker for another namespace', 200, JSON.stringify(assetMarkerBody(hash('b'), 'music', 1)), true],
    ['a 403 challenge for the runner', 403, 'Just a moment…', false],
    ['a 5xx', 503, 'unavailable', false],
    ['an HTML page with a 200', 200, '<html>Just a moment…</html>', false],
  ])('tells %s apart: missing=%s', async (_label, status, body, missing) => {
    const fetchImpl = (async (url: string) =>
      url.includes('/models.complete.json')
        ? new Response(body, { status })
        : new Response(JSON.stringify(both[assetMarkerKey(hash('a'), 'music')]), { status: 200 })) as typeof fetch;
    const result = await checkMarkers(cdn, versions, fetchImpl);
    expect(result.complete).toBe(false);
    expect(result.missing).toBe(missing);
  });

  it('calls a timeout or a network error inconclusive, never missing', async () => {
    const failing = (async () => {
      throw new Error('The operation was aborted due to timeout');
    }) as typeof fetch;
    expect(await checkMarkers(cdn, versions, failing)).toMatchObject({ complete: false, missing: false });
  });

  it.each([
    ['a marker for another namespace', { ...both, [assetMarkerKey(hash('b'), 'models')]: assetMarkerBody(hash('b'), 'music', 1) }],
    ['a marker for another hash', { ...both, [assetMarkerKey(hash('b'), 'models')]: assetMarkerBody(hash('c'), 'models', 1) }],
    ['a marker that is not complete', { ...both, [assetMarkerKey(hash('b'), 'models')]: { ...assetMarkerBody(hash('b'), 'models', 1), complete: 'yes' } }],
    ['an HTML challenge page', { ...both, [assetMarkerKey(hash('b'), 'models')]: '<html>Just a moment…</html>' }],
  ])('refuses %s', async (_label, markers) => {
    expect((await checkMarkers(cdn, versions, fakeCdn(markers))).complete).toBe(false);
  });

  it('refuses without asking when the versions or the CDN base are unusable, and never throws', async () => {
    const requests: string[] = [];
    const fetchImpl = fakeCdn(both, requests);
    for (const value of ['', '{}', '[]', 'nope', JSON.stringify({ library: hash('a') }), JSON.stringify({ music: 'short' })])
      expect(await checkMarkers(cdn, value, fetchImpl), value).toMatchObject({ complete: false, missing: true });
    for (const base of ['', 'cdn.example.test', 'file:///etc', undefined])
      expect(await checkMarkers(base, versions, fetchImpl), String(base)).toMatchObject({ complete: false, missing: true });
    expect(requests).toEqual([]);
    const failing = (async () => {
      throw new Error('getaddrinfo ENOTFOUND');
    }) as typeof fetch;
    const result = await checkMarkers(cdn, versions, failing);
    expect(result.complete).toBe(false);
    expect(result.lines.join('\n')).toContain('ENOTFOUND');
  });

  it('parses only what the image build writes', () => {
    expect(parseVersions(versions)).toEqual([
      ['music', hash('a')],
      ['models', hash('b')],
    ]);
    expect(parseVersions(undefined)).toBeNull();
  });

  it('probe never fails; recheck fails on a definite miss and only warns on an inconclusive answer', () => {
    const run = (mode: string, cdnBase = '') => {
      const output = join(mkdtempSync(join(tmpdir(), 'markers-')), 'out');
      writeFileSync(output, '');
      const result = spawnSync(process.execPath, [resolve('.github/scripts/asset-markers.mjs'), mode], {
        env: { PATH: process.env.PATH, GITHUB_OUTPUT: output, CDN_BASE: cdnBase, STATIC_ASSET_VERSIONS: versions },
        encoding: 'utf8',
        timeout: 30_000,
      });
      return { status: result.status, output: readFileSync(output, 'utf8'), stdout: result.stdout };
    };
    expect(run('probe')).toMatchObject({ status: 0, output: 'published=false\n' });
    // No usable CDN base: definite.
    const missing = run('recheck');
    expect(missing).toMatchObject({ status: 1, output: 'published=false\n' });
    expect(missing.stdout).toContain('::error::');
    // Nothing listens on port 9: a network error is inconclusive.
    const unreachable = run('recheck', 'http://127.0.0.1:9');
    expect(unreachable).toMatchObject({ status: 0, output: 'published=false\n' });
    expect(unreachable.stdout).toContain('::warning::');
    expect(run('require').status).toBe(2);
  });
});

describe('writing the markers', () => {
  type Sent = { command: string; input: { Key?: string; Body?: unknown; Prefix?: string; ContentType?: string; CacheControl?: string } };
  function publicDir() {
    const dir = mkdtempSync(join(tmpdir(), 'public-'));
    mkdirSync(join(dir, 'music/a'), { recursive: true });
    mkdirSync(join(dir, 'models'), { recursive: true });
    writeFileSync(join(dir, 'music/a/one.mp3'), 'one');
    writeFileSync(join(dir, 'music/two.mp3'), 'two');
    writeFileSync(join(dir, 'models/m.glb'), 'model');
    return dir;
  }
  /** An S3 client with an empty bucket; `failOn` makes the PUT of that key fail. */
  function client(failOn?: string) {
    const sent: Sent[] = [];
    return {
      sent,
      send: async (command: { constructor: { name: string }; input: Sent['input'] }) => {
        sent.push({ command: command.constructor.name, input: command.input });
        if (command.constructor.name === 'ListObjectsV2Command') return { Contents: [] };
        if (failOn && command.input.Key === failOn) throw new Error('SlowDown');
        return {};
      },
    };
  }
  const puts = (sent: Sent[]) => sent.filter((s) => s.command === 'PutObjectCommand').map((s) => s.input.Key!);

  it('writes each namespace’s marker after all of its files, with the files counted', async () => {
    const dir = publicDir();
    const parsed = staticAssetVersions(dir) as Record<string, string>;
    const s3 = client();
    const result = await syncStaticAssets({ client: s3, bucket: 'b', publicDir: dir, versions: parsed, log: () => {} });
    expect(result).toMatchObject({ uploaded: 3, markers: 2 });
    const keys = puts(s3.sent);
    const musicMarker = assetMarkerKey(parsed.music!, 'music');
    expect(keys.indexOf(musicMarker)).toBeGreaterThan(keys.indexOf(`static/${parsed.music}/music/a/one.mp3`));
    expect(keys.indexOf(musicMarker)).toBeGreaterThan(keys.indexOf(`static/${parsed.music}/music/two.mp3`));
    const marker = s3.sent.find((s) => s.input.Key === musicMarker)!.input;
    expect(JSON.parse(String(marker.Body))).toEqual(assetMarkerBody(parsed.music!, 'music', 2));
    expect(marker.ContentType).toBe('application/json');
    expect(marker.CacheControl).toContain('immutable');
    expect(keys).toContain(assetMarkerKey(parsed.models!, 'models'));
  });

  it('writes no marker for a namespace whose upload failed', async () => {
    const dir = publicDir();
    const parsed = staticAssetVersions(dir) as Record<string, string>;
    const s3 = client(`static/${parsed.music}/music/two.mp3`);
    await expect(syncStaticAssets({ client: s3, bucket: 'b', publicDir: dir, versions: parsed, log: () => {} })).rejects.toThrow('SlowDown');
    expect(puts(s3.sent).filter((key) => key.endsWith('.complete.json'))).toEqual([]);
  });

  it('writes markers only for the namespaces it publishes, and none without versions', async () => {
    const dir = publicDir();
    const parsed = staticAssetVersions(dir) as Record<string, string>;
    const s3 = client();
    await syncStaticAssets({ client: s3, bucket: 'b', publicDir: dir, versions: { music: parsed.music! }, log: () => {} });
    expect(puts(s3.sent).filter((key) => key.endsWith('.complete.json'))).toEqual([assetMarkerKey(parsed.music!, 'music')]);
    const unversioned = client();
    await syncStaticAssets({ client: unversioned, bucket: 'b', publicDir: dir, log: () => {} });
    expect(puts(unversioned.sent).filter((key) => key.endsWith('.complete.json'))).toEqual([]);
  });
});
