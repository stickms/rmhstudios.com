import { strFromU8, strToU8, unzipSync, zipSync } from 'fflate';
import { describe, expect, it } from 'vitest';
import { detectRoot, importZip, ImportError } from '../zip/import';
import { buildInfoVdf, exportZip, slugify } from '../zip/export';
import { sha1Hex, sha1OfText } from '../util/sha1';
import { contentBytes, textContent } from '../project/model';
import { buildManifest } from '../cloud';
import type { BaseIndex } from '../project/types';

const base: BaseIndex = {
  version: 1,
  source: {
    repo: 'r',
    commit: 'c',
    license: 'GPL-3.0-only',
  },
  files: new Map([
    [
      'resource/ui/a.res',
      {
        size: 5,
        sha1: sha1OfText('"a" {}'),
      },
    ],
  ]),
};

async function makeZip(files: Record<string, string | Uint8Array>): Promise<Uint8Array> {
  const entries: Record<string, Uint8Array> = {};
  for (const [k, v] of Object.entries(files)) entries[k] = typeof v === 'string' ? strToU8(v) : v;
  return zipSync(entries);
}

describe('zip import', () => {
  it('finds a nested HUD root, normalises case and drops unchanged files', async () => {
    const data = await makeZip({
      'tf/custom/myhud/Resource/UI/A.res': '"a" {}',
      'tf/custom/myhud/resource/ui/b.res': '"b" {}',
      'tf/custom/myhud/materials/hud/x.png': new Uint8Array([1, 2, 3]),
      'tf/custom/myhud/info.vdf': '"hud" { }',
      '__MACOSX/._junk': 'x',
      'tf/custom/myhud/scripts/run.exe': 'MZ',
    });
    const r = await importZip(data, base);
    expect(r.root).toBe('tf/custom/myhud');
    expect(r.unchanged).toBe(1);
    expect([...r.overlay.keys()].sort()).toEqual(['materials/hud/x.png', 'resource/ui/b.res']);
    expect(r.infoVdf).toContain('hud');
    expect(r.warnings.join(' ')).toMatch(/unsupported/);
  });

  it('skips traversal and absolute paths', async () => {
    const r = await importZip(
      zipSync({
        'resource/ui/ok.res': strToU8('"x" {}'),
        '../../evil.res': strToU8('x'),
        '/abs/evil.res': strToU8('x'),
      }),
      base,
    );
    expect([...r.overlay.keys()]).toEqual(['resource/ui/ok.res']);
    // Both the `..` path and the absolute path are refused outright (jszip used to strip the leading slash).
    expect(r.warnings.join(' ')).toMatch(/2 file\(s\) with unsafe paths were skipped/);
  });

  it('names a text that is not UTF-8 by what it holds now, and still knows the base’s own', async () => {
    const latin = new Uint8Array([0x22, 0xe9, 0x22]);
    const data = await makeZip({ 'resource/ui/a.res': latin });
    const { overlay } = await importZip(data, base);
    const [entry] = buildManifest(overlay);
    const held = contentBytes(overlay.get('resource/ui/a.res')!);
    expect(new TextDecoder().decode(held)).toBe('"\ufffd"');
    expect(entry).toMatchObject({ sha1: sha1Hex(held), size: held.length });

    const same = new Map([['resource/ui/a.res', { size: 3, sha1: sha1Hex(latin) }]]);
    const again = await importZip(data, { ...base, files: same });
    expect([again.unchanged, again.overlay.size]).toEqual([1, 0]);
  });

  it('rejects zip bombs, huge entry counts, non-zips and non-HUD archives', async () => {
    const bomb = await makeZip({
      'resource/ui/zeros.res': new Uint8Array(200_000),
    });
    await expect(
      importZip(bomb, base, {
        maxEntries: 10,
        maxFileBytes: 1000,
        maxTotalBytes: 1e9,
      }),
    ).rejects.toMatchObject({
      code: 'too-large',
    });

    const many = await makeZip({
      'resource/a.res': 'a',
      'resource/b.res': 'b',
      'resource/c.res': 'c',
    });
    await expect(
      importZip(many, base, {
        maxEntries: 2,
        maxFileBytes: 1e6,
        maxTotalBytes: 1e9,
      }),
    ).rejects.toMatchObject({
      code: 'too-many-entries',
    });

    await expect(importZip(new Uint8Array([1, 2, 3, 4]), base)).rejects.toBeInstanceOf(ImportError);
    await expect(
      importZip(
        await makeZip({
          'notes.txt': 'hi',
        }),
        base,
      ),
    ).rejects.toMatchObject({
      code: 'no-hud',
    });
  });

  it('detects the root with the most HUD folders', () => {
    expect(detectRoot(['a/resource/x.res', 'a/scripts/y.txt', 'b/resource/z.res'])).toBe('a');
    expect(detectRoot(['resource/x.res'])).toBe('');
  });
});

describe('zip export', () => {
  it('lays out a TF2 custom folder with licence and info.vdf', async () => {
    const blob = await exportZip({
      meta: {
        name: 'Cool HUD!',
        description: 'd',
        author: 'me',
        tags: [],
      },
      files: new Map([['resource/ui/a.res', textContent('"a" {}')]]),
      licenseText: 'GPL',
      scope: 'full',
      baseCommit: 'b0635b402419f602c72dfaa9835b3a0795622623',
    });
    const zip = unzipSync(new Uint8Array(await blob.arrayBuffer()));
    expect(
      Object.keys(zip)
        .filter((n) => !n.endsWith('/'))
        .sort(),
    ).toEqual(['cool_hud/LICENSE', 'cool_hud/README.txt', 'cool_hud/info.vdf', 'cool_hud/resource/ui/a.res']);
    expect(strFromU8(zip['cool_hud/info.vdf'])).toBe(
      buildInfoVdf({
        name: 'Cool HUD!',
        description: 'd',
        author: 'me',
        tags: [],
      }),
    );
  });

  it('slugifies hostile names', () => {
    expect(slugify('../../Évil / Name')).toBe('evil_name');
    expect(slugify('')).toBe('my_hud');
  });
});
