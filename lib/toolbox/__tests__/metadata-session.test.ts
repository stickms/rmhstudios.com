import { describe, expect, it } from 'vitest';
import { unzipSync } from 'fflate';
import { compareFiles, DEFAULT_NUMBERING } from '@/lib/toolbox/metadata/batch';
import { bundle } from '@/lib/toolbox/metadata/bundle';
import { LAYOUTS } from '@/lib/toolbox/metadata/fields';
import { FORMATS, type FormatId } from '@/lib/toolbox/metadata/formats';
import * as S from '@/lib/toolbox/metadata/session';
import type { Fields, Picture } from '@/lib/toolbox/metadata/types';

const pic = (n: number, type = 3): Picture => ({ type, mime: 'image/jpeg', data: Uint8Array.of(0xff, 0xd8, 0xff, n), description: '' });

/** Files made from their fields, already added. */
function setup(list: { fields?: Fields; format?: FormatId; name?: string; pictures?: Picture[]; folder?: string }[]) {
  const files = new Map<string, S.Loaded>();
  list.forEach((f, i) => {
    const format = FORMATS[f.format ?? 'mp3'];
    const id = `f${i}`;
    files.set(id, { id, name: f.name ?? `${i}.mp3`, folder: f.folder ?? '', size: 1, format, family: format.family, info: { format: '' }, tags: { fields: f.fields ?? {}, pictures: f.pictures ?? [], custom: [] } });
  });
  const compare = (a: string, b: string, g: Pick<S.Group, 'family'>) => {
    const l = LAYOUTS[g.family];
    const item = (id: string) => ({ name: files.get(id)!.name, fields: S.placeFields(files.get(id)!, files.get(id)!.tags.fields) });
    return compareFiles(item(a), item(b), 'number', l.order ? { order: l.order, part: l.part } : null);
  };
  return { files, doc: S.addFiles(S.EMPTY_DOC, files, [...files.keys()], compare) };
}
const numbers = (doc: S.Doc, g = 0) => doc.groups[g]!.files.map((id) => [id, doc.drafts[id]!.tags.fields.disc ?? '', doc.drafts[id]!.tags.fields.track ?? ''].join(' '));

describe('grouping', () => {
  it('puts tracks of an album together, in order, and other kinds apart', () => {
    const { doc } = setup([
      { fields: { album: 'One', track: '2' } }, { fields: { album: 'one ', track: '1' } }, { fields: { album: 'Two', track: '1' } }, { format: 'jpeg', name: 'a.jpg' }, { format: 'epub', name: 'b.epub' }, {},
    ]);
    expect(doc.groups.map((g) => [g.family, ...g.files])).toEqual([['audio', 'f1', 'f0'], ['audio', 'f2'], ['image', 'f3'], ['book', 'f4'], ['audio', 'f5']]);
  });

  it('takes disc folders as one album, and numbers the discs from them only when asked', () => {
    const { doc, files } = setup([
      { folder: 'Live/CD2', fields: { album: 'Live', track: '1' } }, { folder: 'Live/CD1', fields: { album: 'Live', track: '2' } }, { folder: 'Live/CD1', fields: { album: 'Live', track: '1' } },
    ]);
    expect(doc.groups.map((g) => g.files)).toEqual([['f2', 'f1', 'f0']]);
    expect(S.editOf(files.get('f0')!, doc.drafts.f0!)).toBeNull();
    const g = doc.groups[0]!;
    expect(numbers(S.setNumbering(doc, files, g.id, S.suggestNumbering(doc, g)))).toEqual(['f2 1 1', 'f1 1 2', 'f0 2 1']);
    expect([S.discOf('A/Disc 02 (Live)'), S.discOf('CD'), S.discOf('Discovery 2'), S.albumFolder('A/disc_1')]).toEqual(['2', undefined, undefined, 'A']);
  });

  it('splits files off and merges them back as one album', () => {
    const { doc, files } = setup([{ fields: { album: 'One', albumArtist: 'A' } }, { fields: { album: 'One', albumArtist: 'A' } }, { fields: { album: 'Two' } }]);
    const split = S.splitOff(doc, files, 'group-f0', new Set(['f1']), 'x');
    expect(split.groups.map((g) => g.files)).toEqual([['f0'], ['f1'], ['f2']]);
    const merged = S.mergeInto(split, files, 'group-f2', 'group-f0');
    expect(merged.groups.map((g) => g.files)).toEqual([['f0', 'f2'], ['f1']]);
    expect(merged.drafts.f2!.tags.fields).toMatchObject({ album: 'One', albumArtist: 'A' });
  });
});

describe('editing many files at once', () => {
  it('sets a field on all, and says when files differ', () => {
    const { doc, files } = setup([{ fields: { album: 'A', genre: 'Rock' } }, { fields: { album: 'A', genre: 'Pop' } }]);
    const ids = doc.groups[0]!.files;
    expect(S.sharedValue(doc, files, ids, 'genre')).toEqual({ value: '', mixed: true });
    const next = S.setFields(doc, files, ids, { genre: 'Jazz', gps: '1, 2' });
    expect(S.sharedValue(next, files, ids, 'genre')).toEqual({ value: 'Jazz', mixed: false });
    expect(next.drafts.f0!.tags.fields.gps).toBeUndefined();
    expect(S.editOf(files.get('f0')!, next.drafts.f0!)).toEqual({ fields: { genre: 'Jazz' } });
  });

  it('writes nothing for a file put back as it was', () => {
    const { doc, files } = setup([{ fields: { title: 'A' } }]);
    const there = S.setFields(doc, files, ['f0'], { title: 'B' });
    expect(S.isChanged(files.get('f0')!, there.drafts.f0!)).toBe(true);
    expect(S.isChanged(files.get('f0')!, S.setFields(there, files, ['f0'], { title: 'A' }).drafts.f0!)).toBe(false);
  });

  it('puts one cover on every track and leaves their other pictures', () => {
    const back = pic(9, 4);
    const { doc, files } = setup([{ fields: { album: 'A' }, pictures: [pic(1), back] }, { fields: { album: 'A' } }]);
    const ids = doc.groups[0]!.files;
    expect(S.sharedCovers(doc, ids)).toMatchObject({ without: 1 });
    const next = S.setCover(doc, files, ids, pic(2, 0));
    expect(next.drafts.f0!.tags.pictures).toEqual([pic(2), back]);
    expect(S.sharedCovers(next, ids)).toEqual({ covers: [pic(2)], without: 0 });
    expect(S.setCover(next, files, ids, null).drafts.f0!.tags.pictures).toEqual([back]);
  });

  it('removes everything, then writes only what is typed after', () => {
    const { doc, files } = setup([{ fields: { title: 'A', artist: 'B' }, pictures: [pic(1)] }]);
    const next = S.setFields(S.stripFiles(doc, files, ['f0']), files, ['f0'], { title: 'New' });
    expect(S.editOf(files.get('f0')!, next.drafts.f0!)).toEqual({ fields: { title: 'New' }, pictures: [], custom: [], strip: true });
  });
});

it('counts a file saved over the original as unchanged, and leaves later edits to it', () => {
  const { doc, files } = setup([{ fields: { title: 'A' } }, { fields: { title: 'B' } }]);
  const saved = S.stripFiles(S.setFields(doc, files, ['f0'], { date: '2020' }), files, ['f1']);
  const later = S.setFields(saved, files, ['f1'], { title: 'Late' });
  const now = new Map(files);
  now.set('f0', { ...files.get('f0')!, tags: { fields: { title: 'A', date: '2020-01-01' }, pictures: [], custom: [] } });
  now.set('f1', { ...files.get('f1')!, tags: { fields: {}, pictures: [], custom: [] } });
  const next = S.settle(later, now, ['f0', 'f1'], saved);
  expect(S.isChanged(now.get('f0')!, next.drafts.f0!)).toBe(false);
  expect(S.editOf(now.get('f1')!, next.drafts.f1!)).toEqual({ fields: { title: 'Late' } });
});

describe('the order of an album', () => {
  const album = (...discs: number[]) => setup(discs.map((d, i) => ({ fields: { album: 'A', disc: String(d), track: String(i + 1) } })));

  it('leaves numbers alone until they follow the order', () => {
    const { doc, files } = album(1, 1, 1);
    const moved = S.moveFile(doc, files, 'group-f0', 'f2', 0);
    expect(numbers(moved)).toEqual(['f2 1 3', 'f0 1 1', 'f1 1 2']);
    expect(numbers(S.setNumbering(moved, files, 'group-f0', DEFAULT_NUMBERING))).toEqual(['f2 1 1', 'f0 1 2', 'f1 1 3']);
  });

  it('puts a track dragged past a disc on that disc', () => {
    const { doc, files } = album(1, 1, 2, 2);
    const on = S.setNumbering(doc, files, 'group-f0', DEFAULT_NUMBERING);
    expect(numbers(S.moveFile(on, files, 'group-f0', 'f1', 2))).toEqual(['f0 1 1', 'f2 2 1', 'f1 2 2', 'f3 2 3']);
    expect(numbers(S.moveFile(on, files, 'group-f0', 'f2', 1))).toEqual(['f0 1 1', 'f2 1 2', 'f1 1 3', 'f3 2 1']);
  });

  it('sees that only part of an album is here', () => {
    const part = setup([5, 6, 7].map((n) => ({ fields: { album: 'A', track: String(n), trackTotal: '12' } })));
    expect(S.suggestNumbering(part.doc, part.doc.groups[0]!)).toEqual({ start: 5, restart: true, totals: false });
    const none = setup([{ fields: { album: 'A' } }, { fields: { album: 'A' } }]);
    expect(S.suggestNumbering(none.doc, none.doc.groups[0]!)).toEqual(DEFAULT_NUMBERING);
  });

  it('starts a disc partway and joins it back', () => {
    const { doc, files } = album(1, 1, 1);
    const on = S.setNumbering(doc, files, 'group-f0', DEFAULT_NUMBERING);
    const two = S.startDisc(on, files, on.groups[0]!, 1);
    expect(numbers(two)).toEqual(['f0 1 1', 'f1 2 1', 'f2 2 2']);
    expect(two.drafts.f0!.tags.fields).toMatchObject({ trackTotal: '1', discTotal: '2' });
    expect(numbers(S.joinDisc(two, files, two.groups[0]!, 1))).toEqual(['f0 1 1', 'f1 1 2', 'f2 1 3']);
  });

  it('closes the gap when a track is taken off the list', () => {
    const { doc, files } = album(1, 1, 1);
    const on = S.setNumbering(doc, files, 'group-f0', DEFAULT_NUMBERING);
    expect(numbers(S.removeFiles(on, files, new Set(['f1'])))).toEqual(['f0 1 1', 'f2 1 2']);
    expect(S.removeFiles(on, files, new Set(['f0', 'f1', 'f2']))).toEqual(S.EMPTY_DOC);
  });
});

describe('undo', () => {
  it('keeps files that were added after the step it goes back to', () => {
    const { doc, files } = setup([{ fields: { album: 'A' } }, { fields: { album: 'B' } }]);
    const early = S.removeFiles(doc, files, new Set(['f1']));
    const edited = S.setFields(early, files, ['f0'], { title: 'T' });
    const [a, b] = [early, edited].map((d) => S.addFiles(d, files, ['f1'], () => 0));
    expect(a!.groups).toEqual(b!.groups);
    expect(a!.groups.map((g) => g.files)).toEqual([['f0'], ['f1']]);
  });

  it('takes a typed word back in one step, and forward again', () => {
    const { doc, files } = setup([{}]);
    let h: S.History = { ...S.newHistory(), doc };
    ['A', 'AB', 'ABC'].forEach((title, i) => (h = S.record(h, S.setFields(h.doc, files, ['f0'], { title }), 'title', i * 100)));
    h = S.record(h, S.setFields(h.doc, files, ['f0'], { artist: 'Z' }), 'artist', 400);
    expect(S.undo(h).doc.drafts.f0!.tags.fields).toEqual({ title: 'ABC' });
    expect(S.undo(S.undo(h)).doc).toBe(doc);
    expect(S.redo(S.redo(S.undo(S.undo(h)))).doc).toEqual(h.doc);
    expect(S.record(h, h.doc, 'x', 0)).toBe(h);
  });
});

it('stores files in a ZIP that other programs open, folders and all', async () => {
  const zip = await bundle([
    { name: 'Ärtist/Album/01 One.mp3', data: new Blob(['one']), modified: Date.UTC(2024, 1, 2) },
    { name: 'two.mp3', data: new Blob([]), modified: 0 },
  ]);
  const out = unzipSync(new Uint8Array(await zip.arrayBuffer()));
  expect(Object.keys(out)).toEqual(['Ärtist/Album/01 One.mp3', 'two.mp3']);
  expect(new TextDecoder().decode(out['Ärtist/Album/01 One.mp3'])).toBe('one');
});
