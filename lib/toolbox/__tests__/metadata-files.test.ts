/**
 * The metadata editor on real files. The fixtures were made by FFmpeg, Pillow, pikepdf, ebooklib and python-docx, so
 * the editor reads what other programs wrote; what it writes was checked against mutagen, ExifTool, ffprobe, pikepdf
 * and pypdf when the engines were made.
 */
import { readFileSync, readdirSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { bytesSource, crc32, partsToBytes } from '@/lib/toolbox/metadata/bytes';
import { detectFormat, type FormatId } from '@/lib/toolbox/metadata/formats';
import { FRONT_COVER, DEFAULT_WRITE_OPTIONS, type FieldId, type Fields, type TagEdit, type WriteOptions } from '@/lib/toolbox/metadata/types';
import { readZip, unzipEntry } from '@/lib/toolbox/metadata/zip';

const FIXTURES = path.join(process.cwd(), 'lib/toolbox/__tests__/fixtures/metadata');
const load = (name: string) => new Uint8Array(readFileSync(path.join(FIXTURES, name)));
const cover = { type: FRONT_COVER, mime: 'image/jpeg', data: load('bare.jpg'), description: '' };

async function open(b: Uint8Array, name: string) {
  const src = bytesSource(b);
  const format = await detectFormat(src, name);
  if (!format) throw new Error(`${name} was not recognised`);
  return {
    format,
    read: () => format.engine.read(src),
    write: async (edit: TagEdit, options: Partial<WriteOptions> = {}) => partsToBytes(src, await format.engine.write(src, edit, { ...DEFAULT_WRITE_OPTIONS, ...options })),
  };
}
const tagsOf = async (b: Uint8Array, name: string) => (await (await open(b, name)).read()).tags;

/** The bytes that are the sound, video or picture itself, which no edit may touch. */
async function content(b: Uint8Array, format: FormatId): Promise<unknown> {
  const latin = Buffer.from(b).toString('latin1');
  const v = new DataView(b.buffer, b.byteOffset, b.byteLength);
  switch (format) {
    case 'mp3': {
      const at = latin.startsWith('ID3') ? 10 + ((b[6]! << 21) | (b[7]! << 14) | (b[8]! << 7) | b[9]!) : 0;
      const end = latin.slice(-128, -125) === 'TAG' ? b.length - 128 : b.length;
      return crc32(b.subarray(at, end));
    }
    case 'flac': {
      let at = 4;
      for (let last = false; !last; ) {
        last = Boolean(b[at]! & 0x80);
        at += 4 + (v.getUint32(at) & 0xffffff);
      }
      return crc32(b.subarray(at));
    }
    case 'mp4':
    case 'mov':
    case 'm4a': {
      // The first bytes of every chunk, found through the index: wrong the moment an offset is not moved.
      const chunks: string[] = [];
      for (let i = latin.indexOf('stco'); i >= 0; i = latin.indexOf('stco', i + 4)) {
        const count = v.getUint32(i + 8);
        for (let n = 0; n < count; n++) {
          const at = v.getUint32(i + 12 + n * 4);
          chunks.push(Buffer.from(b.subarray(at, at + 12)).toString('hex'));
        }
      }
      expect(chunks.length).toBeGreaterThan(0);
      return chunks;
    }
    case 'jpeg':
      return crc32(b.subarray(latin.indexOf('\xff\xda')));
    case 'png': {
      const at = latin.indexOf('IDAT');
      return crc32(b.subarray(at, at + v.getUint32(at - 4)));
    }
    case 'wav': {
      const at = latin.indexOf('data');
      return crc32(b.subarray(at, at + 8 + v.getUint32(at + 4, true)));
    }
    default:
      return null;
  }
}

/** A value of the right kind for every field, with text that is not ASCII. */
const SAMPLE: Fields = {
  date: '2020-05-17', originalDate: '1999', track: '7', trackTotal: '12', disc: '2', discTotal: '3', compilation: '1', rating: '4', gps: '-33.8568, 151.2153', altitude: '12.5', season: '2',
  episode: '5', bpm: '128', mediaKind: '10', keywords: 'one; two', genre: 'Rock; Pop', artist: 'Änna; Bob', seriesIndex: '3', isbn: '9780306406157', modified: '2021-01-02', language: 'fr',
  volume: '4', issueCount: '9', ageRating: 'Teen', manga: 'Yes', url: 'https://example.com/a', lyrics: 'line one\nline two 日本',
};
const DATES: readonly FieldId[] = ['date', 'modified'];

const names = readdirSync(FIXTURES).filter((n) => n !== 'locked.pdf').sort();

describe.each(names)('%s', (name) => {
  it('keeps every field it is given, and leaves the content alone', async () => {
    const original = load(name);
    const file = await open(original, name);
    const fields: Fields = {};
    for (const f of file.format.fields) fields[f] = SAMPLE[f] ?? `New ${f} é`;
    const edit: TagEdit = { fields };
    if (file.format.pictures !== 'none') edit.pictures = [cover];
    if (file.format.custom) edit.custom = [{ key: 'MYTAG', value: 'Värde' }];
    const saved = await file.write(edit);
    const back = await tagsOf(saved, name);
    // Pictures and Office files hold a date only with a time.
    for (const f of DATES) if (back.fields[f]) back.fields[f] = back.fields[f]!.slice(0, 10);
    expect(back.fields).toEqual(fields);
    expect(back.custom).toEqual(edit.custom ?? []);
    expect(back.pictures.map((p) => [p.type, p.mime, crc32(p.data)])).toEqual((edit.pictures ?? []).map((p) => [p.type, p.mime, crc32(p.data)]));
    expect(await content(saved, file.format.id)).toEqual(await content(original, file.format.id));
  });

  it('changes one field and nothing else', async () => {
    const original = load(name);
    const file = await open(original, name);
    const before = (await file.read()).tags;
    const saved = await file.write({ fields: { title: 'Only this' } });
    const after = await tagsOf(saved, name);
    expect(after).toEqual({ ...before, fields: { ...before.fields, title: 'Only this' } });
  });

  it('removes a field when it is emptied', async () => {
    const file = await open(load(name), name);
    const saved = await file.write({ fields: { title: 'Soon gone', artist: 'Someone' } });
    const after = await tagsOf(await (await open(saved, name)).write({ fields: { title: '' } }), name);
    // A book has to have a title, so an EPUB keeps the one it had.
    expect(after.fields.title).toBe(file.format.required.has('title') ? 'Soon gone' : undefined);
    expect(after.fields.artist).toBe('Someone');
  });

  it('removes everything when asked to, or says it cannot', async () => {
    const original = load(name);
    const file = await open(original, name);
    if (!file.format.strip) return expect(file.format.id).toBe('epub');
    const full = await file.write({ fields: { title: 'Private title', artist: 'Secret Person' } });
    const bare = await (await open(full, name)).write({ fields: {}, pictures: [], custom: [], strip: true });
    expect(await tagsOf(bare, name)).toEqual({ fields: {}, pictures: [], custom: [] });
    expect(Buffer.from(bare).toString('latin1')).not.toMatch(/Private title|Secret Person|Secret Author/);
    expect(await content(bare, file.format.id)).toEqual(await content(original, file.format.id));
  });
});

describe('music files', () => {
  it('writes ID3v2.4, and converts back', async () => {
    const two4 = await (await open(load('tone.mp3'), 'tone.mp3')).write({ fields: { date: '2020-05-17', artist: 'A; B' } }, { id3: '2.4', id3v1: 'never' });
    expect(two4[3]).toBe(4);
    expect(Buffer.from(two4.subarray(-128, -125)).toString()).not.toBe('TAG');
    const file = await open(two4, 'a.mp3');
    expect((await file.read()).info.format).toBe('MP3, ID3v2.4');
    const two3 = await file.write({ fields: { title: 'Back' } }, { id3: '2.3', id3v1: 'always' });
    expect(two3[3]).toBe(3);
    expect(await tagsOf(two3, 'a.mp3')).toMatchObject({ fields: { title: 'Back', date: '2020-05-17', artist: 'A; B', track: '2', trackTotal: '7' } });
    expect(Buffer.from(two3.subarray(-128, -125)).toString()).toBe('TAG');
  });

  it('keeps a front cover, a back cover and a note on each', async () => {
    const back = { type: 4, mime: 'image/png', data: load('bare.png'), description: 'Rückseite' };
    for (const name of ['tone.mp3', 'tone.flac', 'tone.ogg', 'tone.wav']) {
      const saved = await (await open(load(name), name)).write({ fields: {}, pictures: [cover, back] });
      expect((await tagsOf(saved, name)).pictures).toEqual([cover, back]);
    }
  });

  it('spreads a cover larger than one Ogg page over several', async () => {
    const data = new Uint8Array(200_000).map((_, i) => (i * 7919) & 255);
    data.set(cover.data);
    const saved = await (await open(load('tone.ogg'), 'tone.ogg')).write({ fields: {}, pictures: [{ ...cover, data }] });
    expect(crc32((await tagsOf(saved, 'tone.ogg')).pictures[0]!.data)).toBe(crc32(data));
  });

  it('knows how long a file plays', async () => {
    for (const name of ['tone.mp3', 'tone.flac', 'tone.ogg', 'tone.opus', 'tone.m4a', 'tone.wv']) {
      const { info } = await (await open(load(name), name)).read();
      expect(info.seconds, name).toBeGreaterThan(0.2);
      expect(info.seconds, name).toBeLessThan(0.45);
    }
  });
});

describe('pictures', () => {
  it('reads what a camera wrote, and keeps what it does not know', async () => {
    const file = await open(load('photo.jpg'), 'photo.jpg');
    const { tags, info } = await file.read();
    expect(tags.fields).toMatchObject({ make: 'Canon', model: 'EOS', date: '2024-03-09T14:05:00', gps: '40.7128, -74.006' });
    expect(info).toMatchObject({ width: 16, height: 12, exposure: '1/250 s, f/2.8, ISO 100' });
    const saved = await file.write({ fields: { gps: '' } });
    expect((await tagsOf(saved, 'photo.jpg')).fields.gps).toBeUndefined();
    expect(Buffer.from(saved).toString('latin1')).toContain('MAKERNOTE-DATA');
  });
});

describe('books, comics and documents', () => {
  it('replaces a cover inside the book, where readers look for it', async () => {
    for (const name of ['two.epub', 'three.epub']) {
      const saved = await (await open(load(name), name)).write({ fields: {}, pictures: [cover] });
      const zip = await readZip(bytesSource(saved));
      expect(zip[0]!.name).toBe('mimetype');
      expect(zip[0]!.method).toBe(0);
      const opf = zip.find((e) => e.name.endsWith('.opf'))!;
      const text = new TextDecoder().decode(await unzipEntry(bytesSource(saved), opf));
      expect(text).toMatch(/<item [^>]*image\/jpeg/);
      expect((await tagsOf(saved, name)).pictures).toHaveLength(1);
    }
  });

  it("shows a comic's first page, which is its cover", async () => {
    const { preview, info } = await (await open(load('issue.cbz'), 'issue.cbz')).read();
    expect(preview?.data).toEqual(cover.data);
    expect(info.pages).toBe(2);
  });

  it('says why it cannot edit a locked PDF', async () => {
    await expect((await open(load('locked.pdf'), 'locked.pdf')).read()).rejects.toMatchObject({ reason: 'encrypted' });
  });
});

describe('files that are cut short', () => {
  it('fail with a reason and never hang', async () => {
    for (const name of names) {
      const whole = load(name);
      for (const part of [0.25, 0.5, 0.9]) {
        const b = whole.subarray(0, Math.floor(whole.length * part));
        const format = await detectFormat(bytesSource(b), name);
        if (!format) continue;
        const outcome = await format.engine.read(bytesSource(b)).then(() => 'read', (e: unknown) => (e as Error).name);
        expect(['read', 'MetadataError'], `${name} at ${part}`).toContain(outcome);
      }
    }
  });
});

it('does not take a file it has no fields for', async () => {
  expect(await detectFormat(bytesSource(new TextEncoder().encode('hello there, just text')), 'notes.txt')).toBeNull();
});
