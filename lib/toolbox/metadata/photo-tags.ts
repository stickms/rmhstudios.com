/** What the picture formats share: a photo's fields live in EXIF, XMP and IPTC at once, and must agree after an edit. */
import { ascii, concat, fromLatin1, fromUtf8, joinValues, startsWith, view } from './bytes';
import { editExif, isExifField, parseExif, readExif, type Exif } from './exif';
import { editXmp, PHOTO_XMP, readXmp, wrapXmp } from './xmp';
import type { FieldId, Fields, FileInfo } from './types';

export interface PhotoBlocks {
  exif: Uint8Array | null;
  xmp: string | null;
}

/** EXIF knows when, where and with what a photo was taken; XMP is trusted for the words. */
const EXIF_FIRST: readonly FieldId[] = ['date', 'gps', 'make', 'model', 'lens', 'software', 'altitude'];

export function readPhoto(blocks: PhotoBlocks, other: Fields = {}): { fields: Fields; info: Partial<FileInfo>; exif: Exif | null } {
  const exif = blocks.exif && parseExif(blocks.exif);
  const { fields: fromExif, exposure } = exif ? readExif(exif) : { fields: {} as Fields, exposure: '' };
  const fields: Fields = { ...other, ...fromExif, ...(blocks.xmp ? readXmp(blocks.xmp, PHOTO_XMP) : {}) };
  for (const f of EXIF_FIRST) {
    const value = fromExif[f];
    if (value) fields[f] = value;
  }
  return { fields, exif, info: exposure ? { exposure } : {} };
}

/** Fields worth starting an XMP packet for. The rest are written to one only when it is already there. */
const WORDS: readonly FieldId[] = ['title', 'description', 'artist', 'copyright', 'keywords', 'rating'];

export function editPhoto(blocks: PhotoBlocks, fields: Fields, strip: boolean): PhotoBlocks {
  const old = blocks.exif && parseExif(blocks.exif);
  const exifFields = Object.fromEntries(Object.entries(fields).filter(([f, v]) => isExifField(f) && (v || old))) as Fields;
  const exif = strip || Object.keys(exifFields).length ? editExif(old, exifFields, strip) : blocks.exif;
  const base = strip ? null : blocks.xmp;
  const wanted = base !== null ? Object.keys(fields).length > 0 : WORDS.some((f) => fields[f]);
  const next = wanted ? editXmp(base, fields, PHOTO_XMP) : base;
  return { exif, xmp: next && wrapXmp(next) };
}

/* IPTC, the oldest of the three. It is read, and an edit takes out what the edit made wrong. */

const IPTC: Partial<Record<FieldId, readonly number[]>> = { title: [5, 105], description: [120], artist: [80], copyright: [116], keywords: [25], date: [55, 60] };

interface Resource {
  id: number;
  data: Uint8Array;
  raw: Uint8Array;
}

const PHOTOSHOP = 'Photoshop 3.0\0';

function resources(b: Uint8Array): Resource[] {
  const out: Resource[] = [];
  const v = view(b);
  let at = PHOTOSHOP.length;
  while (at + 12 <= b.length && ascii(b, at, 4) === '8BIM') {
    const name = b[at + 6]! + 1;
    const size = at + 6 + name + (name & 1);
    if (size + 4 > b.length) break;
    const length = v.getUint32(size);
    const end = Math.min(b.length, size + 4 + length + (length & 1));
    out.push({ id: v.getUint16(at + 4), data: b.slice(size + 4, size + 4 + length), raw: b.slice(at, end) });
    at = end;
  }
  return out;
}

function datasets(b: Uint8Array): { record: number; set: number; data: Uint8Array; raw: Uint8Array }[] {
  const out = [];
  let at = 0;
  while (at + 5 <= b.length && b[at] === 0x1c) {
    const size = (b[at + 3]! << 8) | b[at + 4]!;
    if (size & 0x8000) break;
    out.push({ record: b[at + 1]!, set: b[at + 2]!, data: b.slice(at + 5, at + 5 + size), raw: b.slice(at, at + 5 + size) });
    at += 5 + size;
  }
  return out;
}

const IPTC_RESOURCE = 0x0404;
const IPTC_DIGEST = 0x0425;

export function readIptc(segment: Uint8Array): Fields {
  const block = startsWith(segment, PHOTOSHOP) ? resources(segment).find((r) => r.id === IPTC_RESOURCE) : undefined;
  const fields: Fields = {};
  if (!block) return fields;
  const list = datasets(block.data).filter((d) => d.record === 2);
  for (const [field, sets] of Object.entries(IPTC) as [FieldId, readonly number[]][]) {
    if (field === 'date') continue;
    const value = joinValues(list.filter((d) => d.set === sets[0]).map((d) => {
      const s = fromUtf8(d.data);
      return s.includes('\ufffd') ? fromLatin1(d.data) : s;
    }));
    if (value) fields[field] = value;
  }
  return fields;
}

/** The Photoshop segment without the IPTC entries for the changed fields. */
export function dropIptc(segment: Uint8Array, fields: Fields): Uint8Array {
  const gone = (Object.keys(fields) as FieldId[]).flatMap((f) => IPTC[f] ?? []);
  if (!gone.length || !startsWith(segment, PHOTOSHOP)) return segment;
  const list = resources(segment);
  if (!list.some((r) => r.id === IPTC_RESOURCE)) return segment;
  const parts = list.flatMap((r) => {
    if (r.id === IPTC_DIGEST) return [];
    if (r.id !== IPTC_RESOURCE) return [r.raw];
    const data = concat(datasets(r.data).filter((d) => d.record !== 2 || !gone.includes(d.set)).map((d) => d.raw));
    const head = Uint8Array.of(0x38, 0x42, 0x49, 0x4d, r.id >> 8, r.id & 255, 0, 0, data.length >>> 24, (data.length >>> 16) & 255, (data.length >>> 8) & 255, data.length & 255);
    return [concat([head, data, new Uint8Array(data.length & 1)])];
  });
  return concat([segment.subarray(0, PHOTOSHOP.length), ...parts]);
}
