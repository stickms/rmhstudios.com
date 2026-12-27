/**
 * MP4, M4A, M4B, M4V and MOV. The tags sit in the index (`moov`), either as iTunes items (`udta/meta/ilst`) or, in
 * QuickTime files, as named keys (`meta/keys`). When the index comes before the media and changes size, every chunk
 * offset in it moves by the difference; the media is copied as it is.
 */
import { ascii, concat, fromUtf16, fromUtf8, joinValues, latin1, readExact, sniffImage, toInt, u16be, u32be, u64be, utf8, view } from './bytes';
import { GENRES } from './genres';
import { formatPlace, parseIso6709, parsePlace, toIso6709 } from './geo';
import { FRONT_COVER, MetadataError, type CustomTag, type Engine, type FieldId, type Fields, type FileInfo, type Part, type Picture, type Source, type TagEdit } from './types';

interface Atom {
  type: string;
  start: number;
  /** Where its content starts, past the 8 or 16 byte header. */
  body: number;
  end: number;
}

/** The atoms inside `b` from `start` to `end`. */
function atoms(b: Uint8Array, start = 0, end = b.length): Atom[] {
  const out: Atom[] = [];
  const v = view(b);
  let at = start;
  while (at + 8 <= end) {
    let size = v.getUint32(at);
    let body = at + 8;
    if (size === 1 && at + 16 <= end) {
      size = v.getUint32(at + 8) * 2 ** 32 + v.getUint32(at + 12);
      body = at + 16;
    } else if (size === 0) size = end - at;
    if (size < body - at || at + size > end) break;
    out.push({ type: ascii(b, at + 4, 4), start: at, body, end: at + size });
    at += size;
  }
  return out;
}

/** The file's top-level atoms, read from their headers alone. */
async function topAtoms(src: Source): Promise<Atom[]> {
  const out: Atom[] = [];
  let at = 0;
  while (at + 8 <= src.size) {
    const head = await src.read(at, at + 16);
    const v = view(head);
    let size = v.getUint32(0);
    let body = at + 8;
    if (size === 1 && head.length === 16) {
      size = v.getUint32(8) * 2 ** 32 + v.getUint32(12);
      body = at + 16;
    } else if (size === 0) size = src.size - at;
    if (size < body - at) throw new MetadataError('damaged', `atom of ${size} bytes`);
    // A download that stopped early still has whole atoms before the cut.
    out.push({ type: ascii(head, 4, 4), start: at, body, end: Math.min(src.size, at + size) });
    at += size;
  }
  return out;
}

const atom = (type: string, ...body: Uint8Array[]): Uint8Array => {
  const data = concat(body);
  return concat([u32be(data.length + 8), latin1(type), data]);
};

const copy = (b: Uint8Array, a: Atom): Uint8Array => b.slice(a.start, a.end);
const inner = (b: Uint8Array, a: Atom | undefined): Uint8Array => (a ? b.slice(a.body, a.end) : new Uint8Array(0));
const find = (b: Uint8Array, type: string): Atom | undefined => atoms(b).find((a) => a.type === type);

/* iTunes items. */

interface Item {
  type: string;
  /** For `----` items: the full name, such as "com.apple.iTunes:ISRC". */
  mean?: string;
  name?: string;
  data: { type: number; value: Uint8Array }[];
  /** The atom as it was read, written back while it is not edited. */
  raw?: Uint8Array;
}

const TEXT_ITEMS: Partial<Record<FieldId, readonly string[]>> = {
  title: ['©nam'], artist: ['©ART'], album: ['©alb'], albumArtist: ['aART'], composer: ['©wrt'], date: ['©day'], comment: ['©cmt'], lyrics: ['©lyr'],
  copyright: ['cprt', '©cpy'], encodedBy: ['©enc'], grouping: ['©grp'], description: ['desc', '©des'], longDescription: ['ldes'], titleSort: ['sonm'],
  artistSort: ['soar'], albumSort: ['soal'], albumArtistSort: ['soaa'], composerSort: ['soco'], show: ['tvsh'], network: ['tvnn'], narrator: ['©nrt'],
  director: ['©dir'], keywords: ['keyw', '©key'], publisher: ['©pub'],
};

const NAMED_ITEMS: Partial<Record<FieldId, readonly string[]>> = {
  publisher: ['LABEL', 'PUBLISHER'], conductor: ['CONDUCTOR'], lyricist: ['LYRICIST'], remixer: ['REMIXER'], mood: ['MOOD'], catalog: ['CATALOGNUMBER'],
  isrc: ['ISRC'], barcode: ['BARCODE', 'UPC'], language: ['LANGUAGE'], discSubtitle: ['DISCSUBTITLE'], originalDate: ['ORIGINALDATE', 'ORIGINALYEAR'],
  key: ['initialkey', 'KEY'], series: ['SERIES'], seriesIndex: ['SERIES-PART'], url: ['WWW', 'URL'], narrator: ['NARRATOR'],
};

const NUMBER_ITEMS = { bpm: ['tmpo', 2], compilation: ['cpil', 1], season: ['tvsn', 4], episode: ['tves', 4], mediaKind: ['stik', 1] } as const;
const ITUNES = 'com.apple.iTunes';
const TEXT = 1;
const INTEGER = 21;

function parseItems(ilst: Uint8Array): Item[] {
  return atoms(ilst).map((a) => {
    const body = inner(ilst, a);
    const item: Item = { type: a.type, data: [], raw: copy(ilst, a) };
    for (const c of atoms(body)) {
      const content = inner(body, c);
      if (c.type === 'data' && content.length >= 8) item.data.push({ type: view(content).getUint32(0) & 0xffffff, value: content.slice(8) });
      else if (c.type === 'mean') item.mean = fromUtf8(content.subarray(4));
      else if (c.type === 'name') item.name = fromUtf8(content.subarray(4));
    }
    return item;
  });
}

const dataAtom = (type: number, value: Uint8Array): Uint8Array => atom('data', u32be(type), u32be(0), value);

function buildItem(item: Item): Uint8Array {
  if (item.raw) return item.raw;
  const label = item.type === '----' ? [atom('mean', u32be(0), utf8(item.mean ?? ITUNES)), atom('name', u32be(0), utf8(item.name ?? ''))] : [];
  return atom(item.type, ...label, ...item.data.map((d) => dataAtom(d.type, d.value)));
}

const itemText = (item: Item): string => joinValues(item.data.map((d) => (d.type === 2 ? fromUtf16(d.value, false) : fromUtf8(d.value)).replace(/\0+$/, '')));
const itemNumber = (item: Item): number => (item.data[0]?.value ?? new Uint8Array(0)).reduce((n, x) => n * 256 + x, 0);

const nameField = (name: string): FieldId | null => {
  for (const [field, names] of Object.entries(NAMED_ITEMS) as [FieldId, readonly string[]][]) if (names.some((n) => n.toLowerCase() === name.toLowerCase())) return field;
  return null;
};

/** Whether `item` holds `field`. Track and disc pairs are matched by their number's field. */
function holds(item: Item, field: FieldId): boolean {
  if (item.type === '----') return nameField(item.name ?? '') === field;
  if (field === 'genre') return item.type === '©gen' || item.type === 'gnre';
  if (field === 'track' || field === 'trackTotal') return item.type === 'trkn';
  if (field === 'disc' || field === 'discTotal') return item.type === 'disk';
  if (field in NUMBER_ITEMS) return item.type === NUMBER_ITEMS[field as keyof typeof NUMBER_ITEMS][0];
  return TEXT_ITEMS[field]?.includes(item.type) ?? false;
}

/** iTunes' own bookkeeping, which is kept but is not something to edit. */
const isInternal = (name: string): boolean => /^(iTun|Encoding Params$|cdec$)/i.test(name);

function readItems(items: readonly Item[]): { fields: Fields; pictures: Picture[]; custom: CustomTag[] } {
  const fields: Fields = {};
  const pictures: Picture[] = [];
  const custom: CustomTag[] = [];
  const put = (field: FieldId, value: string) => {
    if (value) fields[field] ??= value;
  };
  for (const item of items) {
    const first = item.data[0];
    if (item.type === 'covr') {
      for (const d of item.data) if (d.value.length) pictures.push({ type: pictures.length ? 0 : FRONT_COVER, mime: sniffImage(d.value) ?? 'image/jpeg', data: d.value, description: '' });
    } else if (!first) continue;
    else if (item.type === '----') {
      const field = nameField(item.name ?? '');
      if (field) put(field, itemText(item));
      else if (item.name && !isInternal(item.name) && first.type === TEXT) custom.push({ key: item.name, value: itemText(item) });
    } else if (item.type === 'trkn' || item.type === 'disk') {
      if (first.value.length < 6) continue;
      const v = view(first.value);
      const [n, total] = [v.getUint16(2), v.getUint16(4)];
      put(item.type === 'trkn' ? 'track' : 'disc', n ? String(n) : '');
      put(item.type === 'trkn' ? 'trackTotal' : 'discTotal', total ? String(total) : '');
    } else if (item.type === 'gnre') put('genre', GENRES[itemNumber(item) - 1] ?? '');
    else if (item.type === '©gen') fields.genre = itemText(item);
    else {
      const number = (Object.keys(NUMBER_ITEMS) as (keyof typeof NUMBER_ITEMS)[]).find((f) => NUMBER_ITEMS[f][0] === item.type);
      if (number) {
        const n = itemNumber(item);
        put(number, n || number === 'mediaKind' ? String(n) : '');
        continue;
      }
      const field = (Object.keys(TEXT_ITEMS) as FieldId[]).find((f) => TEXT_ITEMS[f]!.includes(item.type));
      if (field) put(field, itemText(item));
    }
  }
  return { fields, pictures, custom };
}

function numberBytes(n: number, size: number): Uint8Array {
  return size === 1 ? Uint8Array.of(n & 255) : size === 2 ? u16be(Math.min(65535, n)) : u32be(n);
}

function newItem(field: FieldId, value: string): Item | null {
  if (field === 'genre') return { type: '©gen', data: [{ type: TEXT, value: utf8(value) }] };
  if (field in NUMBER_ITEMS) {
    const [type, size] = NUMBER_ITEMS[field as keyof typeof NUMBER_ITEMS];
    const n = field === 'bpm' ? Math.round(Number(value)) || 0 : (toInt(value) ?? 0);
    return n || field === 'mediaKind' ? { type, data: [{ type: INTEGER, value: numberBytes(n, size) }] } : null;
  }
  const text = TEXT_ITEMS[field]?.[0];
  // The label is one thing in iTunes ("©pub" is a book's publisher) and another everywhere else, so it goes by name.
  if (text && field !== 'publisher') return { type: text, data: [{ type: TEXT, value: utf8(value) }] };
  const name = NAMED_ITEMS[field]?.[0];
  return name ? { type: '----', mean: ITUNES, name, data: [{ type: TEXT, value: utf8(value) }] } : null;
}

const PAIRS = [['track', 'trackTotal', 'trkn', 8], ['disc', 'discTotal', 'disk', 6]] as const;

function editItems(items: readonly Item[], edit: TagEdit): Item[] {
  let out = edit.strip ? [] : [...items];
  const before = readItems(out).fields;
  const { fields } = edit;
  for (const [first, second, type, size] of PAIRS) {
    if (fields[first] === undefined && fields[second] === undefined) continue;
    const n = toInt(fields[first] ?? before[first]) ?? 0;
    const total = toInt(fields[second] ?? before[second]) ?? 0;
    out = out.filter((i) => i.type !== type);
    if (!n && !total) continue;
    const value = new Uint8Array(size);
    view(value).setUint16(2, Math.min(65535, n));
    view(value).setUint16(4, Math.min(65535, total));
    out.push({ type, data: [{ type: 0, value }] });
  }
  for (const [field, value] of Object.entries(fields) as [FieldId, string][]) {
    if (value === undefined || PAIRS.some(([a, b]) => a === field || b === field)) continue;
    out = out.filter((i) => !holds(i, field));
    const item = value ? newItem(field, value) : null;
    if (item) out.push(item);
  }
  if (edit.custom) {
    out = out.filter((i) => i.type !== '----' || nameField(i.name ?? '') || isInternal(i.name ?? '') || i.data[0]?.type !== TEXT);
    const means = new Map(items.filter((i) => i.type === '----').map((i) => [i.name, i.mean]));
    for (const { key, value } of edit.custom) {
      if (key.trim() && value) out.push({ type: '----', mean: means.get(key) ?? ITUNES, name: key.trim(), data: [{ type: TEXT, value: utf8(value) }] });
    }
  }
  if (edit.pictures) {
    out = out.filter((i) => i.type !== 'covr');
    const front = [...edit.pictures].sort((a, b) => Number(b.type === FRONT_COVER) - Number(a.type === FRONT_COVER));
    if (front.length) out.push({ type: 'covr', data: front.map((p) => ({ type: p.mime === 'image/png' ? 14 : p.mime === 'image/bmp' ? 27 : 13, value: p.data })) });
  }
  return out;
}

/* QuickTime keys. */

const QT = 'com.apple.quicktime.';
const KEYS: Partial<Record<FieldId, readonly string[]>> = {
  title: [`${QT}title`, 'title'], artist: [`${QT}artist`, 'artist'], album: [`${QT}album`, 'album'], description: [`${QT}description`, 'description'],
  comment: [`${QT}comment`, 'comment'], copyright: [`${QT}copyright`, 'copyright'], date: [`${QT}creationdate`, `${QT}year`, 'date'],
  director: [`${QT}director`, 'director'], genre: [`${QT}genre`, 'genre'], keywords: [`${QT}keywords`], publisher: [`${QT}publisher`], make: [`${QT}make`, 'com.android.manufacturer'],
  model: [`${QT}model`, 'com.android.model'], software: [`${QT}software`, 'encoder'], gps: [`${QT}location.ISO6709`, 'location'],
};
const ARTWORK = `${QT}artwork`;

/** The fields a MOV can hold. */
export const MOV_FIELDS = Object.keys(KEYS) as FieldId[];

interface KeyValue {
  key: string;
  /** The item's content: one or more `data` atoms. */
  body: Uint8Array;
}

function parseKeys(meta: Uint8Array): KeyValue[] {
  const keys = inner(meta, find(meta, 'keys'));
  const names = atoms(keys, 8).map((a) => fromUtf8(inner(keys, a)));
  const ilst = inner(meta, find(meta, 'ilst'));
  return atoms(ilst).flatMap((a) => {
    const key = names[view(ilst).getUint32(a.start + 4) - 1];
    return key ? [{ key, body: inner(ilst, a) }] : [];
  });
}

function keyData(kv: KeyValue): { type: number; value: Uint8Array } | null {
  const data = inner(kv.body, find(kv.body, 'data'));
  return data.length >= 8 ? { type: view(data).getUint32(0), value: data.slice(8) } : null;
}

const keyText = (kv: KeyValue): string => {
  const d = keyData(kv);
  return d?.type === TEXT ? fromUtf8(d.value) : d?.type === 2 ? fromUtf16(d.value, false) : '';
};

const keyField = (key: string): FieldId | null => {
  for (const [field, names] of Object.entries(KEYS) as [FieldId, readonly string[]][]) if (names.includes(key)) return field;
  return null;
};

const isIso = (field: FieldId): boolean => field === 'gps';
const fromIso = (text: string): string => {
  const place = parseIso6709(text);
  return place ? formatPlace(place) : '';
};

function buildKeys(list: readonly KeyValue[], versioned: boolean): Uint8Array {
  if (!list.length) return new Uint8Array(0);
  const names = [...new Set(list.map((k) => k.key))];
  const hdlr = atom('hdlr', new Uint8Array(8), latin1('mdta'), new Uint8Array(13));
  const keys = atom('keys', u32be(0), u32be(names.length), ...names.map((n) => atom('mdta', utf8(n))));
  const ilst = atom('ilst', ...list.map((k) => concat([u32be(k.body.length + 8), u32be(names.indexOf(k.key) + 1), k.body])));
  return atom('meta', new Uint8Array(versioned ? 4 : 0), hdlr, keys, ilst);
}

/* Camera and QuickTime text in `udta` itself. */

const UDTA_TEXT: Partial<Record<FieldId, readonly string[]>> = {
  title: ['©nam'], artist: ['©ART', '©aut'], album: ['©alb'], date: ['©day'], comment: ['©cmt'], copyright: ['©cpy'], description: ['©des', '©inf'], genre: ['©gen'],
  director: ['©dir'], keywords: ['©key'], make: ['©mak'], model: ['©mod'], software: ['©swr'], gps: ['©xyz', 'loci'],
};

function udtaText(body: Uint8Array): string {
  // A 16-bit length and a 16-bit language, then the text.
  if (body.length < 4) return '';
  return fromUtf8(body.subarray(4, 4 + view(body).getUint16(0))).replace(/\0+$/, '');
}

const udtaField = (type: string): FieldId | null => {
  for (const [field, types] of Object.entries(UDTA_TEXT) as [FieldId, readonly string[]][]) if (types.includes(type)) return field;
  return null;
};

/* The index as a whole. */

interface Index {
  moov: Uint8Array;
  /** `udta` children other than `meta`, as they are. */
  udta: { type: string; raw: Uint8Array; body: Uint8Array }[];
  items: Item[];
  keys: KeyValue[];
  /** Whether the keys' `meta` has the 4 bytes of version and flags ISO files give it. */
  keysVersioned: boolean;
  quicktime: boolean;
}

/** A `meta` atom's children start 4 bytes in, except in QuickTime files, where they start at once. */
const metaBody = (b: Uint8Array): Uint8Array => (b.length >= 12 && ascii(b, 4, 4) === 'hdlr' ? b : b.subarray(4));

function parseIndex(moov: Uint8Array, quicktime: boolean): Index {
  if (find(moov, 'cmov')) throw new MetadataError('layout', 'compressed index');
  const udta = inner(moov, find(moov, 'udta'));
  const children = atoms(udta);
  const meta = children.find((a) => a.type === 'meta');
  const own = meta ? metaBody(inner(udta, meta)) : new Uint8Array(0);
  const keysAtom = atoms(moov).find((a) => a.type === 'meta');
  // Phones put the named keys beside `udta`; FFmpeg puts them inside it, where iTunes' items go in an MP4. They are
  // written back beside it, which every reader looks at.
  const named = find(own, 'keys') ? parseKeys(own) : null;
  return {
    moov,
    quicktime,
    udta: children.filter((a) => a.type !== 'meta').map((a) => ({ type: a.type, raw: copy(udta, a), body: inner(udta, a) })),
    items: named ? [] : parseItems(inner(own, find(own, 'ilst'))),
    keys: [...(keysAtom ? parseKeys(metaBody(inner(moov, keysAtom))) : []), ...(named ?? [])],
    keysVersioned: keysAtom ? ascii(moov, keysAtom.body + 4, 4) !== 'hdlr' : !quicktime,
  };
}

function readIndex(index: Index) {
  const tags = readItems(index.items);
  for (const kv of index.keys) {
    const field = keyField(kv.key);
    if (field) {
      const text = isIso(field) ? fromIso(keyText(kv)) : keyText(kv);
      if (text) tags.fields[field] ??= text;
    } else if (kv.key === ARTWORK) {
      const data = keyData(kv)?.value;
      if (data && sniffImage(data)) tags.pictures.push({ type: tags.pictures.length ? 0 : FRONT_COVER, mime: sniffImage(data)!, data, description: '' });
    } else if (index.quicktime && keyText(kv)) tags.custom.push({ key: kv.key, value: keyText(kv) });
  }
  for (const a of index.udta) {
    const field = udtaField(a.type);
    if (!field || a.type === 'loci') continue;
    const text = isIso(field) ? fromIso(udtaText(a.body)) : udtaText(a.body);
    if (text) tags.fields[field] ??= text;
  }
  return tags;
}

function editIndex(index: Index, edit: TagEdit): Uint8Array {
  const changed = Object.keys(edit.fields) as FieldId[];
  let keys = edit.strip ? [] : index.keys.filter((k) => !changed.includes(keyField(k.key) as FieldId));
  // Whatever `udta` said about a changed field is now wrong, so it goes.
  const udta = edit.strip ? [] : index.udta.filter((a) => !changed.includes(udtaField(a.type) as FieldId)).map((a) => a.raw);
  let items = index.items;
  const textKey = (key: string, text: string): KeyValue => ({ key, body: dataAtom(TEXT, utf8(text)) });
  const place = edit.fields.gps ? parsePlace(edit.fields.gps) : null;
  if (index.quicktime) {
    items = editItems(items, { fields: Object.fromEntries(changed.map((f) => [f, ''])), ...(edit.pictures ? { pictures: [] } : {}), ...(edit.strip ? { strip: true } : {}) });
    for (const field of changed) {
      const name = KEYS[field]?.[0];
      const value = edit.fields[field];
      if (!name || !value) continue;
      if (!isIso(field)) keys.push(textKey(name, value));
      else if (place) keys.push(textKey(name, toIso6709(place)));
    }
    if (edit.custom) {
      keys = keys.filter((k) => keyField(k.key) || k.key === ARTWORK || !keyText(k));
      for (const { key, value } of edit.custom) if (key.trim() && value) keys.push(textKey(key.trim(), value));
    }
    if (edit.pictures) {
      keys = keys.filter((k) => k.key !== ARTWORK);
      for (const p of edit.pictures) keys.push({ key: ARTWORK, body: dataAtom(p.mime === 'image/png' ? 14 : 13, p.data) });
    }
  } else {
    items = editItems(items, edit);
    if (edit.pictures) keys = keys.filter((k) => k.key !== ARTWORK);
    if (place) {
      const text = utf8(toIso6709(place));
      udta.push(atom('©xyz', u16be(text.length), u16be(0x15c7), text));
    }
  }

  const out: Uint8Array[] = [];
  for (const a of atoms(index.moov)) {
    if (a.type === 'udta' || a.type === 'meta') continue;
    out.push(edit.strip ? stripAtom(index.moov, a) : copy(index.moov, a));
  }
  const keyed = buildKeys(keys, index.keysVersioned);
  if (keyed.length) out.push(keyed);
  if (items.length) {
    const hdlr = atom('hdlr', new Uint8Array(8), latin1('mdirappl'), new Uint8Array(9));
    udta.push(atom('meta', u32be(0), hdlr, atom('ilst', ...items.map(buildItem))));
  }
  if (udta.length) out.push(atom('udta', ...udta));
  return atom('moov', ...out);
}

/** A track without its own tags, and the index's clock times cleared. */
function stripAtom(b: Uint8Array, a: Atom): Uint8Array {
  if (a.type === 'trak' || a.type === 'mdia') {
    const body = inner(b, a);
    return atom(a.type, ...atoms(body).filter((c) => c.type !== 'udta' && c.type !== 'meta').map((c) => stripAtom(body, c)));
  }
  const raw = copy(b, a);
  if (['mvhd', 'tkhd', 'mdhd'].includes(a.type)) raw.fill(0, a.body - a.start + 4, a.body - a.start + (raw[a.body - a.start] === 1 ? 20 : 12));
  return raw;
}

/** Move every chunk offset at or past `from` by `delta`, in place. */
function shiftOffsets(b: Uint8Array, start: number, end: number, from: number, delta: number): void {
  const v = view(b);
  for (const a of atoms(b, start, end)) {
    if (['trak', 'mdia', 'minf', 'stbl'].includes(a.type)) shiftOffsets(b, a.body, a.end, from, delta);
    else if (a.type === 'stco' || a.type === 'co64') {
      const wide = a.type === 'co64';
      const count = v.getUint32(a.body + 4);
      for (let i = 0; i < count; i++) {
        const at = a.body + 8 + i * (wide ? 8 : 4);
        if (at + (wide ? 8 : 4) > a.end) break;
        const offset = wide ? v.getUint32(at) * 2 ** 32 + v.getUint32(at + 4) : v.getUint32(at);
        if (offset < from) continue;
        const next = offset + delta;
        if (!wide && next > 0xffffffff) throw new MetadataError('layout', 'chunk offset past 4 GB');
        if (wide) b.set(u64be(next), at);
        else v.setUint32(at, next);
      }
    }
  }
}

/** Fragments that name absolute places in the file cannot be moved here. Most do not: they count from themselves. */
async function checkFragments(src: Source, top: readonly Atom[]): Promise<void> {
  for (const a of top.filter((x) => x.type === 'moof')) {
    const b = await src.read(a.body, a.end);
    for (const traf of atoms(b).filter((x) => x.type === 'traf')) {
      const tfhd = atoms(b, traf.body, traf.end).find((x) => x.type === 'tfhd');
      if (tfhd && b[tfhd.body + 3]! & 1) throw new MetadataError('layout', 'fragments with absolute offsets');
    }
  }
}

/** The index of fragments at the end, moved by `delta`. */
function shiftFragmentIndex(b: Uint8Array, delta: number): Uint8Array {
  const v = view(b);
  for (const a of atoms(b, 8)) {
    if (a.type !== 'tfra') continue;
    const wide = b[a.body] === 1;
    const sizes = v.getUint32(a.body + 8);
    const tail = 3 + ((sizes >> 4) & 3) + ((sizes >> 2) & 3) + (sizes & 3);
    const count = v.getUint32(a.body + 12);
    for (let i = 0, at = a.body + 16; i < count && at + (wide ? 16 : 8) + tail <= a.end; i++, at += (wide ? 16 : 8) + tail) {
      if (wide) b.set(u64be(v.getUint32(at + 8) * 2 ** 32 + v.getUint32(at + 12) + delta), at + 8);
      else v.setUint32(at + 4, v.getUint32(at + 4) + delta);
    }
  }
  return b;
}

async function open(src: Source): Promise<{ top: Atom[]; at: Atom; index: Index; brand: string }> {
  const top = await topAtoms(src);
  const at = top.find((a) => a.type === 'moov');
  if (!at) throw new MetadataError('damaged', 'no index');
  const ftyp = top.find((a) => a.type === 'ftyp');
  const brand = ftyp ? ascii(await src.read(ftyp.body, ftyp.body + 4), 0, 4) : 'qt  ';
  return { top, at, brand, index: parseIndex(await readExact(src, at.body, at.end), brand === 'qt  ') };
}

export const mp4Engine: Engine = {
  async read(src) {
    const { index, brand } = await open(src);
    const facts = movieInfo(index.moov, src.size);
    const kind = index.quicktime ? 'QuickTime' : /^M4B/.test(brand) ? 'M4B' : /^M4A/.test(brand) || !facts.video ? 'M4A' : 'MP4';
    return { tags: readIndex(index), info: { ...facts.info, format: kind }, family: facts.video ? 'video' : 'audio' };
  },
  async write(src, edit) {
    const { top, at, index } = await open(src);
    const next = editIndex(index, edit);
    // Free space right after the index can take up the difference, and then nothing else has to move.
    const following = top[top.indexOf(at) + 1];
    const rest = following && (following.type === 'free' || following.type === 'skip') ? following.end : at.end;
    const spare = rest - at.start - next.length;
    const media = top.some((a) => a.start >= rest && (a.type === 'mdat' || a.type === 'moof'));
    const absorbed = media && (spare === 0 || spare >= 8);
    const delta = media && !absorbed ? -spare : 0;
    if (delta) {
      await checkFragments(src, top);
      shiftOffsets(next, 8, next.length, rest, delta);
    }
    const out: Part[] = [];
    for (const a of top) {
      if (a === at) out.push(next, ...(absorbed && spare ? [blank(spare)] : []));
      else if (a.start > at.start && a.end <= rest) continue;
      // Tags outside the index (an XMP packet) become free space of the same size, so nothing after them moves.
      else if (edit.strip && (a.type === 'uuid' || a.type === 'meta')) out.push(blank(a.end - a.start));
      else if (a.type === 'mfra' && delta) out.push(shiftFragmentIndex(await readExact(src, a.start, a.end), delta));
      else out.push({ start: a.start, end: a.end });
    }
    return out;
  },
};

const blank = (size: number): Uint8Array => atom('free', new Uint8Array(size - 8));

function movieInfo(moov: Uint8Array, bytes: number): { info: Omit<FileInfo, 'format'>; video: boolean } {
  const info: Omit<FileInfo, 'format'> = {};
  const v = view(moov);
  const mvhd = find(moov, 'mvhd');
  if (mvhd) {
    const wide = moov[mvhd.body] === 1;
    const scale = v.getUint32(mvhd.body + (wide ? 20 : 12));
    const duration = wide ? v.getUint32(mvhd.body + 24) * 2 ** 32 + v.getUint32(mvhd.body + 28) : v.getUint32(mvhd.body + 16);
    if (scale && duration) Object.assign(info, { seconds: duration / scale, bitrate: Math.round((bytes * 8 * scale) / duration) });
  }
  let video = false;
  for (const trak of atoms(moov).filter((a) => a.type === 'trak')) {
    const body = inner(moov, trak);
    const mdia = inner(body, find(body, 'mdia'));
    const hdlr = inner(mdia, find(mdia, 'hdlr'));
    const kind = ascii(hdlr, 8, 4);
    const minf = inner(mdia, find(mdia, 'minf'));
    const stbl = inner(minf, find(minf, 'stbl'));
    const stsd = inner(stbl, find(stbl, 'stsd'));
    if (kind === 'vide' && stsd.length >= 8 + 36) {
      // A cover some files keep as a one-picture track is not a film.
      if (['jpeg', 'png '].includes(ascii(stsd, 12, 4))) continue;
      video = true;
      info.width ??= view(stsd).getUint16(8 + 32);
      info.height ??= view(stsd).getUint16(8 + 34);
    } else if (kind === 'soun' && stsd.length >= 8 + 36) {
      info.channels ??= view(stsd).getUint16(8 + 24);
      info.sampleRate ??= view(stsd).getUint32(8 + 32) >>> 16;
    }
  }
  return { info, video };
}

