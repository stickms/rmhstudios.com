import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { zipSync, unzipSync, strToU8 } from 'fflate';
import { beforeAll, describe, expect, it } from 'vitest';
import { archiveKind, archiveStem, openZip, safePath, targetPath } from '../metadata/archive';
import { bundle } from '../metadata/bundle';
import { blobSource } from '../metadata/bytes';
import { loadLibarchive } from '../metadata/libarchive';
import { unpack, type Libarchive } from '../metadata/unpack';

const fixture = (name: string) => new Uint8Array(readFileSync(new URL(`./fixtures/${name.startsWith('archive') ? 'metadata-archives' : 'metadata'}/${name}`, import.meta.url)));
const text = async (b: Blob) => new TextDecoder().decode(await b.arrayBuffer());
const reasonOf = async (work: () => unknown) => {
  try {
    await work();
  } catch (e) {
    return (e as { reason?: string }).reason;
  }
  return 'none';
};

describe('archives by name and content', () => {
  const kind = (bytes: Uint8Array, name: string) => archiveKind(blobSource(new Blob([bytes as BlobPart])), name);

  it('opens a ZIP and leaves the formats that are ZIPs inside alone', async () => {
    const zip = zipSync({ 'a.txt': strToU8('a') });
    expect(await kind(zip, 'Album.ZIP')).toBe('zip');
    expect(await kind(zip, 'book.epub')).toBeNull();
    expect(await kind(zip, 'comic.cbz')).toBeNull();
    expect(await kind(fixture('archive.7z'), 'a.7z')).toBe('other');
    expect(await kind(fixture('archive.tar.xz'), 'a.tar.xz')).toBe('other');
    expect(await kind(strToU8('not an archive'), 'a.zip')).toBeNull();
  });

  it('refuses one part of a RAR that was split', async () => {
    expect(await reasonOf(() => kind(strToU8('Rar!'), 'album.part2.rar'))).toBe('layout');
  });

  it('names the folder after the archive, and keeps paths inside it', () => {
    expect(archiveStem('Harbour Lights.tar.gz')).toBe('Harbour Lights');
    expect(archiveStem('Vol. 2.zip')).toBe('Vol. 2');
    expect(safePath('..\\..\\etc/./passwd')).toBe('etc/passwd');
    expect(safePath('/CD1/01.mp3')).toBe('CD1/01.mp3');
  });

  it('renames a file inside the folder it was in, unless the new name has a folder of its own', () => {
    expect(targetPath('CD1', '01.mp3', null)).toBe('CD1/01.mp3');
    expect(targetPath('CD1', '01.mp3', '01 Intro.mp3')).toBe('CD1/01 Intro.mp3');
    expect(targetPath('CD1', '01.mp3', 'Mara Vell/01 Intro.mp3')).toBe('Mara Vell/01 Intro.mp3');
    expect(targetPath('', '01.mp3', null)).toBe('01.mp3');
  });
});

describe('openZip', () => {
  it('reads stored and compressed files, and names written without saying they are UTF-8', async () => {
    const zip = zipSync({ 'CD1/': new Uint8Array(), 'CD1/夜.txt': [strToU8('n'.repeat(500)), { level: 6 }], 'b.bin': [strToU8('raw'), { level: 0 }] });
    const files = await openZip(new Blob([zip as BlobPart]));
    expect(files.map((f) => [f.path, f.packs])).toEqual([['CD1/夜.txt', true], ['b.bin', false]]);
    expect(await text(files[0]!.data)).toBe('n'.repeat(500));
    expect(await text(files[1]!.data)).toBe('raw');
  });

  it('refuses a file that unpacks to more than the archive says it holds', async () => {
    const zip = zipSync({ 'a.txt': strToU8('x'.repeat(5000)) });
    const v = new DataView(zip.buffer, zip.byteOffset);
    for (let at = 0; at < zip.length - 4; at++) if (v.getUint32(at, true) === 0x02014b50) v.setUint32(at + 24, 10, true);
    expect(await reasonOf(() => openZip(new Blob([zip as BlobPart])))).toBe('damaged');
  });

  it('comes back whole through bundle, compressing only what is worth it', async () => {
    const long = strToU8('lyrics '.repeat(400));
    const again = await bundle([
      { name: 'CD1/notes.txt', data: new Blob([long as BlobPart]), modified: Date.UTC(2024, 4, 3), pack: true },
      { name: 'CD1/tiny.txt', data: new Blob(['x']), modified: 0, pack: true },
      { name: 'CD1/01.mp3', data: new Blob([fixture('tone.mp3') as BlobPart]), modified: 0 },
    ]);
    const out = unzipSync(new Uint8Array(await again.arrayBuffer()));
    expect(out['CD1/notes.txt']).toEqual(long);
    expect(out['CD1/tiny.txt']).toEqual(strToU8('x'));
    expect(out['CD1/01.mp3']).toEqual(fixture('tone.mp3'));
    expect(again.size).toBeLessThan(fixture('tone.mp3').length + 1000);
  });
});

describe('unpack', () => {
  let lib: Libarchive;
  beforeAll(async () => {
    const wasmBinary = readFileSync(createRequire(import.meta.url).resolve('libarchive.js/src/webworker/wasm-gen/libarchive.wasm'));
    lib = await loadLibarchive(wasmBinary);
  });
  const open = (bytes: Uint8Array) => {
    const out: Record<string, string> = {};
    unpack(lib, bytes, (path, data) => (out[path] = new TextDecoder().decode(data)));
    return out;
  };

  it.each(['archive.7z', 'archive.tar.xz', 'archive.tar.bz2', 'archive-4.rar', 'archive-5.rar'])('reads %s, with names in any script', (name) => {
    expect(open(fixture(name))).toEqual({ 'CD1/01 Älv.txt': 'first', 'CD1/02 夜.txt': 'second' });
  });

  it('reads a TAR with and without gzip', () => {
    const dir = new URL('./fixtures/metadata/', import.meta.url).pathname;
    const tar = execFileSync('tar', ['-C', dir, '-c', 'tone.flac']);
    for (const bytes of [tar, execFileSync('gzip', ['-c'], { input: tar })]) expect(Object.keys(open(new Uint8Array(bytes)))).toEqual(['tone.flac']);
  });

  it('says why an archive does not open', async () => {
    expect(await reasonOf(() => open(fixture('archive-locked.7z')))).toBe('encrypted');
    expect(await reasonOf(() => open(fixture('archive.7z').slice(0, 60)))).toBe('damaged');
    expect(await reasonOf(() => open(fixture('archive.tar.xz').slice(0, 90)))).toBe('damaged');
  });
});
