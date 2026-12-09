/**
 * scripts/check-ssr-css-hash.mjs is the image build's check that the server render links the entry sheets the client
 * build wrote (vite.config.ts tierSheetUrlsFromClient makes them agree; this proves it on the real output). It used
 * to patch the bundle and pass silently when it found nothing to patch, which is the failure that renders every page
 * unstyled. So every way of not matching must be a problem, and only the consistent build passes.
 */
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { checkSsrCssHashes } from '../../scripts/check-ssr-css-hash.mjs';

let out: string;

function put(rel: string, data = '') {
  mkdirSync(dirname(join(out, rel)), { recursive: true });
  writeFileSync(join(out, rel), data);
}

/** A consistent build: both sheets in the client assets, and the render chunk links both. */
function consistentBuild() {
  put('public/assets/site-tier-AbC_1.css', 'a{}');
  put('public/assets/app-tier-Zz-9.css', 'b{}');
  put('public/assets/other-1.css', 'c{}');
  put(
    'server/_ssr/router-x.mjs',
    'const a = "/assets/site-tier-AbC_1.css"; const b = "/assets/app-tier-Zz-9.css";',
  );
}

beforeEach(() => {
  out = mkdtempSync(join(tmpdir(), 'ssr-css-'));
});
afterEach(() => {
  rmSync(out, { recursive: true, force: true });
});

describe('check-ssr-css-hash', () => {
  it('passes a build whose render links the client sheets', () => {
    consistentBuild();
    // Nitro's public-asset manifest lists every file and proves nothing; it is not read.
    put('server/index.mjs', '"/assets/site-tier-OLD.css"');
    // Bundled dependencies are not the render's references.
    put('server/_ssr/node_modules/pkg/index.mjs', '"site-tier-OLD.css"');
    expect(checkSsrCssHashes(out)).toEqual([]);
  });

  it('fails when the render links another hash', () => {
    consistentBuild();
    put('server/_ssr/chunk/other.mjs', 'const c = "/assets/site-tier-STALE.css";');
    expect(checkSsrCssHashes(out)).toEqual([
      'site-tier: the server render links site-tier-STALE.css, but the client build wrote site-tier-AbC_1.css',
    ]);
  });

  it('fails when the render references a sheet nowhere', () => {
    consistentBuild();
    put('server/_ssr/router-x.mjs', 'const b = "/assets/app-tier-Zz-9.css";');
    expect(checkSsrCssHashes(out)).toEqual(['site-tier: the server render references no site-tier-<hash>.css at all']);
  });

  it('fails when the client build is missing a sheet or has two', () => {
    consistentBuild();
    rmSync(join(out, 'public/assets/app-tier-Zz-9.css'));
    put('public/assets/site-tier-second.css');
    expect(checkSsrCssHashes(out)).toEqual([
      'site-tier: expected one site-tier-<hash>.css in the client build, found 2',
      'app-tier: expected one app-tier-<hash>.css in the client build, found 0',
    ]);
  });

  it('passes when every other sheet the render links is in the client assets', () => {
    consistentBuild();
    put('public/assets/RmhCard-x_9Ab-Cd.css', 'd{}');
    put('public/assets/deeplink-math-DJJp-Iwp.css', 'e{}');
    // A source map, a sheet outside /assets/ and an unhashed name (a comment kept in the bundle) are not sheet links.
    put(
      'server/_ssr/card.mjs',
      'const c = "/assets/RmhCard-x_9Ab-Cd.css"; const f = `/assets/deeplink-math-DJJp-Iwp.css`; ' +
        'const m = "/assets/RmhCard-ZZZZZZZZ.css.map"; const o = "/fonts/self-ZZZZZZZZ.css"; ' +
        '/* an inline `<style data-rmh-css="/assets/x.css">` */',
    );
    expect(checkSsrCssHashes(out)).toEqual([]);
  });

  it('fails when the render links any other sheet the client build did not write (a sheet with Tailwind syntax)', () => {
    consistentBuild();
    // The client ran Tailwind on foo.css and wrote one name; the ssr build compiled the raw text and links another.
    put('public/assets/foo-CLIENT00.css', 'f{}');
    put('server/_ssr/foo.mjs', 'const a = "/assets/foo-SERVER00.css"; const b = "/assets/zz-gone-AAAA_BBB.css";');
    // Under a CDN base the link is absolute; the path part is what matters.
    put('server/_ssr/bar.mjs', 'const c = "https://cdn.example/assets/bar-SERVER00.css";');
    expect(checkSsrCssHashes(out)).toEqual([
      'bar-SERVER00.css: the server render links /assets/bar-SERVER00.css, which the client build did not write',
      'foo-SERVER00.css: the server render links /assets/foo-SERVER00.css, which the client build did not write',
      'zz-gone-AAAA_BBB.css: the server render links /assets/zz-gone-AAAA_BBB.css, which the client build did not write',
    ]);
  });

  it('reports a wrong entry-sheet hash once, by its own rule', () => {
    consistentBuild();
    put('server/_ssr/chunk/other.mjs', 'const c = "/assets/app-tier-STALE.css";');
    expect(checkSsrCssHashes(out)).toEqual([
      'app-tier: the server render links app-tier-STALE.css, but the client build wrote app-tier-Zz-9.css',
    ]);
  });

  it('fails when the output has no client assets or no render chunks', () => {
    expect(checkSsrCssHashes(out)[0]).toMatch(/run vite build first/);
    put('public/assets/site-tier-1.css');
    expect(checkSsrCssHashes(out)[0]).toMatch(/the server render's chunks moved/);
  });
});
