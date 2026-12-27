/**
 * EXIF, the TIFF block in a JPEG, PNG, WebP or HEIC. An edit appends new directories after the old data and points to
 * them, so a camera maker's private notes, which name places by their distance from the start, still read.
 */
import { concat, fromLatin1, fromUtf16, fromUtf8, isAscii, utf16, utf8, view } from './bytes';
import { formatPlace, parsePlace } from './geo';
import type { FieldId, Fields } from './types';

interface Entry {
  tag: number;
  type: number;
  count: number;
  data: Uint8Array;
}
interface Directory {
  entries: Entry[];
  next: number;
}

export interface Exif {
  bytes: Uint8Array;
  le: boolean;
  main: Directory;
  exif: Directory;
  gps: Directory;
}

const SIZES = [0, 1, 1, 2, 4, 8, 1, 1, 2, 4, 8, 4, 8, 4];
const [ASCII, SHORT, LONG, RATIONAL, UNDEFINED] = [2, 3, 4, 5, 7] as const;
const T = {
  description: 0x010e, make: 0x010f, model: 0x0110, orientation: 0x0112, software: 0x0131, modified: 0x0132, artist: 0x013b, copyright: 0x8298, rating: 0x4746, ratingPercent: 0x4749,
  xpTitle: 0x9c9b, xpComment: 0x9c9c, xpAuthor: 0x9c9d, xpKeywords: 0x9c9e, exif: 0x8769, gps: 0x8825, exposure: 0x829a, aperture: 0x829d, iso: 0x8827, version: 0x9000, taken: 0x9003,
  digitized: 0x9004, focal: 0x920a, userComment: 0x9286, width: 0xa002, height: 0xa003, lens: 0xa434,
} as const;

function readDirectory(b: Uint8Array, at: number, le: boolean): Directory {
  const v = view(b);
  if (at <= 0 || at + 2 > b.length) return { entries: [], next: 0 };
  const count = v.getUint16(at, le);
  const entries: Entry[] = [];
  for (let i = 0; i < count; i++) {
    const e = at + 2 + i * 12;
    if (e + 12 > b.length) return { entries, next: 0 };
    const type = v.getUint16(e + 2, le);
    const n = v.getUint32(e + 4, le);
    const size = (SIZES[type] ?? 0) * n;
    if (!size) continue;
    const from = size <= 4 ? e + 8 : v.getUint32(e + 8, le);
    if (from + size > b.length) continue;
    entries.push({ tag: v.getUint16(e, le), type, count: n, data: b.slice(from, from + size) });
  }
  const after = at + 2 + count * 12;
  return { entries, next: after + 4 <= b.length ? v.getUint32(after, le) : 0 };
}

export function parseExif(b: Uint8Array): Exif | null {
  const order = fromLatin1(b.subarray(0, 2));
  if (b.length < 8 || (order !== 'II' && order !== 'MM')) return null;
  const le = order === 'II';
  const main = readDirectory(b, view(b).getUint32(4, le), le);
  const sub = (tag: number) => {
    const e = main.entries.find((x) => x.tag === tag);
    return readDirectory(b, e ? number(e, le) : 0, le);
  };
  return { bytes: b, le, main, exif: sub(T.exif), gps: sub(T.gps) };
}

export function emptyExif(): Exif {
  const none = () => ({ entries: [], next: 0 });
  return { bytes: Uint8Array.of(0x49, 0x49, 42, 0, 0, 0, 0, 0), le: true, main: none(), exif: none(), gps: none() };
}

function number(e: Entry, le: boolean, index = 0): number {
  const v = view(e.data);
  switch (e.type) {
    case SHORT:
      return v.getUint16(index * 2, le);
    case LONG:
      return v.getUint32(index * 4, le);
    case RATIONAL:
      return v.getUint32(index * 8, le) / (v.getUint32(index * 8 + 4, le) || 1);
    case 10:
      return v.getInt32(index * 8, le) / (v.getInt32(index * 8 + 4, le) || 1);
    case 11:
      return v.getFloat32(index * 4, le);
    case 12:
      return v.getFloat64(index * 8, le);
    default:
      return e.data[index] ?? 0;
  }
}

const has = (d: Directory, tag: number): Entry | undefined => d.entries.find((e) => e.tag === tag);

function text(d: Directory, tag: number): string {
  const e = has(d, tag);
  if (!e) return '';
  const s = fromUtf8(e.data);
  return (s.includes('\ufffd') ? fromLatin1(e.data) : s).replace(/\0.*$/s, '').trim();
}

/** The text fields Windows writes, in UTF-16. */
const wide = (d: Directory, tag: number): string => {
  const e = has(d, tag);
  return e ? fromUtf16(e.data, true).replace(/\0+$/, '').trim() : '';
};

/** "2024:03:09 14:05:00" as "2024-03-09T14:05:00". */
const isoDate = (s: string): string => (/^\d{4}:\d\d:\d\d/.test(s) && !s.startsWith('0000') ? s.replace(/^(\d{4}):(\d\d):(\d\d) ?/, '$1-$2-$3T').replace(/T$/, '') : '');

/** A typed date as EXIF writes it, filled out with midnight and the first of the month. */
export function exifDate(s: string): string {
  const m = /^(\d{4})(?:-(\d\d))?(?:-(\d\d))?(?:[T ](\d\d):(\d\d)(?::(\d\d))?)?/.exec(s);
  return m ? `${m[1]}:${m[2] ?? '01'}:${m[3] ?? '01'} ${m[4] ?? '00'}:${m[5] ?? '00'}:${m[6] ?? '00'}` : '';
}

export function readExif(x: Exif): { fields: Fields; exposure: string } {
  const { le, main, exif, gps } = x;
  const fields: Fields = {};
  const put = (field: FieldId, value: string) => {
    if (value) fields[field] = value;
  };
  put('title', wide(main, T.xpTitle));
  put('description', text(main, T.description));
  put('artist', text(main, T.artist) || wide(main, T.xpAuthor));
  put('copyright', text(main, T.copyright));
  put('keywords', wide(main, T.xpKeywords).replace(/;\s*/g, '; '));
  put('software', text(main, T.software));
  put('make', text(main, T.make));
  put('model', text(main, T.model));
  put('lens', text(exif, T.lens));
  put('date', isoDate(text(exif, T.taken)));
  put('comment', wide(main, T.xpComment) || userComment(has(exif, T.userComment)));
  const rating = has(main, T.rating);
  if (rating && number(rating, le)) put('rating', String(Math.min(5, number(rating, le))));

  const degrees = (tag: number, ref: number, negative: string): number | null => {
    const e = has(gps, tag);
    if (!e || e.count < 3 || e.type !== RATIONAL) return null;
    const n = number(e, le, 0) + number(e, le, 1) / 60 + number(e, le, 2) / 3600;
    return text(gps, ref).toUpperCase() === negative ? -n : n;
  };
  const lat = degrees(2, 1, 'S');
  const lon = degrees(4, 3, 'W');
  if (lat !== null && lon !== null && (lat || lon)) put('gps', formatPlace({ lat, lon }));
  const altitude = has(gps, 6);
  if (altitude) put('altitude', String(Number((number(altitude, le) * (has(gps, 5)?.data[0] === 1 ? -1 : 1)).toFixed(1))));

  const parts: string[] = [];
  const at = (tag: number) => has(exif, tag);
  const seconds = at(T.exposure);
  if (seconds) {
    const s = number(seconds, le);
    if (s > 0) parts.push(s < 0.5 ? `1/${Math.round(1 / s)} s` : `${Number(s.toFixed(1))} s`);
  }
  if (at(T.aperture)) parts.push(`f/${Number(number(at(T.aperture)!, le).toFixed(1))}`);
  if (at(T.iso)) parts.push(`ISO ${number(at(T.iso)!, le)}`);
  if (at(T.focal)) parts.push(`${Number(number(at(T.focal)!, le).toFixed(1))} mm`);
  return { fields, exposure: parts.join(', ') };
}

function userComment(e: Entry | undefined): string {
  if (!e || e.data.length <= 8) return '';
  const kind = fromLatin1(e.data.subarray(0, 8)).replace(/\0.*$/s, '');
  const body = e.data.subarray(8);
  const s = kind === 'UNICODE' ? fromUtf16(body, body[0] !== 0) : fromUtf8(body);
  return s.replace(/\0+$/, '').trim();
}

/* Writing. */

const EXIF_FIELDS: Partial<Record<FieldId, true>> = {
  title: true, description: true, artist: true, copyright: true, keywords: true, software: true, make: true, model: true, lens: true, date: true, comment: true, rating: true, gps: true, altitude: true,
};
export const isExifField = (field: string): boolean => field in EXIF_FIELDS;

/** `x` with the changed fields set, as bytes; null when no tag is left. `keepOrientation` builds from nothing but which way up the picture is. */
export function editExif(x: Exif | null, fields: Fields, strip: boolean): Uint8Array | null {
  const base = strip || !x ? emptyExif() : x;
  const { le } = base;
  if (strip && x) {
    const e = has(x.main, T.orientation);
    // Without it a phone's upright photo falls on its side.
    if (e && number(e, x.le) > 1) base.main.entries.push(short(T.orientation, number(e, x.le), le));
  }
  let [main, exif, gps] = [[...base.main.entries], [...base.exif.entries], [...base.gps.entries]];
  let touched = strip || !x;
  const set = (d: Entry[], entry: Entry | null, ...tags: number[]): Entry[] => {
    touched = true;
    return [...d.filter((e) => !tags.includes(e.tag)), ...(entry ? [entry] : [])];
  };
  const str = (tag: number, value: string): Entry | null => {
    const data = concat([utf8(value), Uint8Array.of(0)]);
    return value ? { tag, type: ASCII, count: data.length, data } : null;
  };
  const xp = (tag: number, value: string): Entry | null => {
    const data = concat([utf16(value, true), new Uint8Array(2)]);
    return value ? { tag, type: 1, count: data.length, data } : null;
  };
  for (const [field, value] of Object.entries(fields) as [FieldId, string][]) {
    switch (field) {
      case 'title':
        main = set(main, xp(T.xpTitle, value), T.xpTitle);
        break;
      case 'description':
        main = set(main, str(T.description, value), T.description);
        break;
      case 'artist':
        main = set(main, str(T.artist, value), T.artist, T.xpAuthor);
        break;
      case 'copyright':
        main = set(main, str(T.copyright, value), T.copyright);
        break;
      case 'keywords':
        main = set(main, xp(T.xpKeywords, value.replace(/;\s+/g, ';')), T.xpKeywords);
        break;
      case 'software':
        main = set(main, str(T.software, value), T.software);
        break;
      case 'make':
        main = set(main, str(T.make, value), T.make);
        break;
      case 'model':
        main = set(main, str(T.model, value), T.model);
        break;
      case 'lens':
        exif = set(exif, str(T.lens, value), T.lens);
        break;
      case 'comment': {
        main = set(main, null, T.xpComment);
        const body = isAscii(value) ? concat([utf8('ASCII\0\0\0'), utf8(value)]) : concat([utf8('UNICODE\0'), utf16(value, le)]);
        exif = set(exif, value ? { tag: T.userComment, type: UNDEFINED, count: body.length, data: body } : null, T.userComment);
        break;
      }
      case 'date': {
        exif = set(exif, str(T.taken, exifDate(value)), T.taken);
        exif = set(exif, str(T.digitized, exifDate(value)), T.digitized);
        // The parts of a second and the time zone belonged to the old time.
        exif = set(exif, null, 0x9291, 0x9292, 0x9011, 0x9012);
        break;
      }
      case 'rating':
        main = set(main, Number(value) ? short(T.rating, Number(value), le) : null, T.rating, T.ratingPercent);
        break;
      case 'gps': {
        const place = value ? parsePlace(value) : null;
        // The whole directory goes with the place: its time, its heading and the area's name say where too.
        gps = place ? gps.filter((e) => ![1, 2, 3, 4].includes(e.tag)) : [];
        touched = true;
        if (place) {
          gps.push(ref(1, place.lat < 0 ? 'S' : 'N'), degrees(2, place.lat, le), ref(3, place.lon < 0 ? 'W' : 'E'), degrees(4, place.lon, le));
        }
        break;
      }
      case 'altitude': {
        const n = Number(value);
        gps = set(gps, null, 5, 6);
        if (value && Number.isFinite(n)) gps.push({ tag: 5, type: 1, count: 1, data: Uint8Array.of(n < 0 ? 1 : 0) }, rational(6, [[Math.round(Math.abs(n) * 100), 100]], le));
        break;
      }
      default:
    }
  }
  if (!touched) return x!.bytes;
  return serialize(base, main, exif, gps, strip || !x);
}

function short(tag: number, n: number, le: boolean): Entry {
  const data = new Uint8Array(2);
  view(data).setUint16(0, n, le);
  return { tag, type: SHORT, count: 1, data };
}

const ref = (tag: number, letter: string): Entry => ({ tag, type: ASCII, count: 2, data: concat([utf8(letter), Uint8Array.of(0)]) });

function rational(tag: number, pairs: [number, number][], le: boolean): Entry {
  const data = new Uint8Array(pairs.length * 8);
  pairs.forEach(([a, b], i) => {
    view(data).setUint32(i * 8, a, le);
    view(data).setUint32(i * 8 + 4, b, le);
  });
  return { tag, type: RATIONAL, count: pairs.length, data };
}

function degrees(tag: number, n: number, le: boolean): Entry {
  const total = Math.round(Math.abs(n) * 3600 * 10000);
  const d = Math.floor(total / 36_000_000);
  const m = Math.floor((total % 36_000_000) / 600_000);
  return rational(tag, [[d, 1], [m, 1], [total % 600_000, 10000]], le);
}

function serialize(x: Exif, main: Entry[], exif: Entry[], gps: Entry[], fresh: boolean): Uint8Array | null {
  const { le } = x;
  const plain = main.filter((e) => e.tag !== T.exif && e.tag !== T.gps);
  if (!plain.length && !exif.length && !gps.length) return null;
  // The old copies of removed text stay readable in appended data, so old values are blanked before anything is added.
  const start = fresh ? x.bytes.slice(0, 8) : blankRemoved(x, main, exif, gps);
  const chunks: Uint8Array[] = [start];
  let size = start.length;
  const write = (b: Uint8Array): number => {
    if (size & 1) {
      chunks.push(new Uint8Array(1));
      size++;
    }
    const at = size;
    chunks.push(b);
    size += b.length;
    return at;
  };
  const directory = (entries: Entry[], next: number): number => {
    const sorted = [...entries].sort((a, b) => a.tag - b.tag);
    const b = new Uint8Array(2 + sorted.length * 12 + 4);
    const v = view(b);
    v.setUint16(0, sorted.length, le);
    sorted.forEach((e, i) => {
      const at = 2 + i * 12;
      v.setUint16(at, e.tag, le);
      v.setUint16(at + 2, e.type, le);
      v.setUint32(at + 4, e.count, le);
      if (e.data.length <= 4) b.set(e.data, at + 8);
      else v.setUint32(at + 8, fresh ? write(e.data) : (placeIn(x.bytes, e) ?? write(e.data)), le);
    });
    v.setUint32(2 + sorted.length * 12, next, le);
    return write(b);
  };
  const pointer = (tag: number, at: number): Entry => {
    const data = new Uint8Array(4);
    view(data).setUint32(0, at, le);
    return { tag, type: LONG, count: 1, data };
  };
  const all = [...plain];
  if (exif.length) {
    if (!exif.some((e) => e.tag === T.version)) exif = [...exif, { tag: T.version, type: UNDEFINED, count: 4, data: utf8('0232') }];
    all.push(pointer(T.exif, directory(exif, 0)));
  }
  if (gps.length) {
    if (!gps.some((e) => e.tag === 0)) gps = [...gps, { tag: 0, type: 1, count: 4, data: Uint8Array.of(2, 3, 0, 0) }];
    all.push(pointer(T.gps, directory(gps, 0)));
  }
  const first = directory(all, x.main.next);
  const out = concat(chunks);
  view(out).setUint32(4, first, le);
  return out;
}

/** Where an unchanged long value already is, so the maker's notes and other large values are not written twice. */
function placeIn(b: Uint8Array, e: Entry): number | null {
  const at = places.get(b)?.get(e);
  return at ?? null;
}

const places = new WeakMap<Uint8Array, Map<Entry, number>>();

/** The old data with every value that is no longer used, and the old directories, set to zero. */
function blankRemoved(x: Exif, main: readonly Entry[], exif: readonly Entry[], gps: readonly Entry[]): Uint8Array {
  const b = x.bytes.slice();
  const v = view(b);
  const kept = new Set<Entry>([...main, ...exif, ...gps]);
  const found = new Map<Entry, number>();
  const keep: [number, number][] = [];
  const blank: [number, number][] = [];
  const walk = (at: number, d: Directory) => {
    if (at <= 0 || at + 2 > b.length) return;
    const count = v.getUint16(at, x.le);
    for (let i = 0; i < count; i++) {
      const e = at + 2 + i * 12;
      if (e + 12 > b.length) break;
      const size = (SIZES[v.getUint16(e + 2, x.le)] ?? 0) * v.getUint32(e + 4, x.le);
      const from = v.getUint32(e + 8, x.le);
      if (size <= 4 || from + size > b.length) continue;
      const entry = d.entries.find((y) => y.tag === v.getUint16(e, x.le));
      if (entry && kept.has(entry)) {
        found.set(entry, from);
        keep.push([from, from + size]);
      } else blank.push([from, from + size]);
    }
    blank.push([at, Math.min(b.length, at + 6 + count * 12)]);
  };
  const pointer = (tag: number) => {
    const e = has(x.main, tag);
    return e ? number(e, x.le) : 0;
  };
  walk(pointer(T.exif), x.exif);
  walk(pointer(T.gps), x.gps);
  walk(v.getUint32(4, x.le), x.main);
  const saved = keep.map(([from, to]) => [from, b.slice(from, to)] as const);
  for (const [from, to] of blank) b.fill(0, from, to);
  for (const [from, data] of saved) b.set(data, from);
  places.set(x.bytes, found);
  return b;
}

/** The size the camera recorded, for formats whose own header the editor does not read. */
export function exifSize(x: Exif): { width: number; height: number } | null {
  const [w, h] = [has(x.exif, T.width), has(x.exif, T.height)];
  return w && h ? { width: number(w, x.le), height: number(h, x.le) } : null;
}

export const orientationOf = (x: Exif | null): number => {
  const e = x && has(x.main, T.orientation);
  return e ? number(e, x.le) : 1;
};
