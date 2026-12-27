/**
 * PDF. A change is added to the end of the file as an update, the way the format provides for, so pages, forms and
 * links are not touched. The old values are blanked where they stood: an update alone would leave a removed name in
 * the file for anyone who looks.
 */
import { unzlibSync, zlibSync } from 'fflate';
import { concat, fromLatin1, fromUtf16, fromUtf8, indexOf, isAscii, joinValues, lastIndexOf, latin1, readExact, splitValues, startsWith, u32be, utf16, utf8 } from './bytes';
import { MetadataError, type CustomTag, type Engine, type FieldId, type Fields, type Source } from './types';
import { editXmp, PDF_XMP, readXmp, wrapXmp } from './xmp';

/* Reading PDF syntax. Values are kept as the bytes they are and looked into only when needed. */

const SPACE = new Set([0, 9, 10, 12, 13, 32]);
const DELIMITER = new Set(Array.from('()<>[]{}/%', (c) => c.charCodeAt(0)));
const isDigit = (c: number | undefined): boolean => c !== undefined && c >= 48 && c <= 57;
const damaged = (what: string): never => {
  throw new MetadataError('damaged', what);
};

function skipSpace(b: Uint8Array, at: number): number {
  for (;;) {
    while (at < b.length && SPACE.has(b[at]!)) at++;
    if (b[at] !== 37) return at;
    while (at < b.length && b[at] !== 10 && b[at] !== 13) at++;
  }
}

function tokenEnd(b: Uint8Array, at: number): number {
  while (at < b.length && !SPACE.has(b[at]!) && !DELIMITER.has(b[at]!)) at++;
  return at;
}

/** Where the value that starts at `at` ends. */
function valueEnd(b: Uint8Array, at: number, depth = 0): number {
  if (depth > 100 || at >= b.length) return damaged('value');
  const c = b[at];
  if (c === 47) return tokenEnd(b, at + 1);
  if (c === 40) {
    let open = 0;
    for (let i = at; i < b.length; i++) {
      if (b[i] === 92) i++;
      else if (b[i] === 40) open++;
      else if (b[i] === 41 && --open === 0) return i + 1;
    }
    return damaged('string');
  }
  if (c === 60 && b[at + 1] === 60) {
    let i = skipSpace(b, at + 2);
    while (!(b[i] === 62 && b[i + 1] === 62)) i = skipSpace(b, valueEnd(b, i, depth + 1));
    return i + 2;
  }
  if (c === 60) {
    const end = b.indexOf(62, at);
    return end === -1 ? damaged('hex') : end + 1;
  }
  if (c === 91) {
    let i = skipSpace(b, at + 1);
    while (b[i] !== 93) i = skipSpace(b, valueEnd(b, i, depth + 1));
    return i + 1;
  }
  const end = tokenEnd(b, at);
  if (end === at) return damaged('token');
  // "12 0 R" is one value of three tokens.
  if (isDigit(c)) {
    const gen = skipSpace(b, end);
    const genEnd = tokenEnd(b, gen);
    const r = skipSpace(b, genEnd);
    if (isDigit(b[gen]) && b[r] === 82 && tokenEnd(b, r) === r + 1) return r + 1;
  }
  return end;
}

type Dict = Map<string, Uint8Array>;

function parseDict(b: Uint8Array, at = 0): { dict: Dict; end: number } {
  const start = skipSpace(b, at);
  if (b[start] !== 60 || b[start + 1] !== 60) return damaged('dictionary');
  const dict: Dict = new Map();
  let i = skipSpace(b, start + 2);
  while (!(b[i] === 62 && b[i + 1] === 62)) {
    const nameEnd = tokenEnd(b, i + 1);
    const from = skipSpace(b, nameEnd);
    const to = valueEnd(b, from);
    const name = fromLatin1(b.subarray(i + 1, nameEnd)).replace(/#([\da-f]{2})/gi, (_, h: string) => String.fromCharCode(parseInt(h, 16)));
    dict.set(name, b.slice(from, to));
    i = skipSpace(b, to);
  }
  return { dict, end: i + 2 };
}

const pdfName = (s: string): string => s.replace(/[^\w.:-]/g, (c) => Array.from(utf8(c), (x) => `#${x.toString(16).padStart(2, '0')}`).join(''));
const buildDict = (dict: Dict): Uint8Array => concat([latin1('<<'), ...[...dict].flatMap(([k, v]) => [latin1(`\n/${pdfName(k)} `), v]), latin1('\n>>')]);

const toNumber = (raw: Uint8Array | undefined): number => (raw ? Number(fromLatin1(raw)) : NaN);
const toRef = (raw: Uint8Array | undefined): { num: number; gen: number } | null => {
  const m = raw && /^(\d+)\s+(\d+)\s+R$/.exec(fromLatin1(raw).trim());
  return m ? { num: Number(m[1]), gen: Number(m[2]) } : null;
};

/** The characters PDF's own encoding has where Latin-1 has control codes. */
const PDF_DOC = '\u2022\u2020\u2021\u2026\u2014\u2013\u0192\u2044\u2039\u203a\u2212\u2030\u201e\u201c\u201d\u2018\u2019\u201a\u2122\ufb01\ufb02\u0141\u0152\u0160\u0178\u017d\u0131\u0142\u0153\u0161\u017e';

function decodeString(raw: Uint8Array): string | null {
  let bytes: number[] = [];
  if (raw[0] === 60 && raw[1] !== 60) {
    const hex = fromLatin1(raw.subarray(1, -1)).replace(/\s/g, '');
    bytes = (hex.length % 2 ? `${hex}0` : hex).match(/../g)?.map((h) => parseInt(h, 16)) ?? [];
  } else if (raw[0] === 40) {
    const escapes: Record<number, number> = { 110: 10, 114: 13, 116: 9, 98: 8, 102: 12 };
    for (let i = 1; i < raw.length - 1; i++) {
      const c = raw[i]!;
      if (c !== 92) {
        bytes.push(c);
        continue;
      }
      const next = raw[++i]!;
      if (next >= 48 && next <= 55) {
        let n = next - 48;
        for (let k = 0; k < 2 && raw[i + 1]! >= 48 && raw[i + 1]! <= 55; k++) n = n * 8 + raw[++i]! - 48;
        bytes.push(n & 255);
      } else if (next === 13) {
        if (raw[i + 1] === 10) i++;
      } else if (next !== 10) bytes.push(escapes[next] ?? next);
    }
  } else return null;
  const b = Uint8Array.from(bytes);
  if (startsWith(b, [0xfe, 0xff]) || startsWith(b, [0xff, 0xfe])) return fromUtf16(b, false);
  if (startsWith(b, [0xef, 0xbb, 0xbf])) return fromUtf8(b.subarray(3));
  return fromLatin1(b).replace(/[\u0080-\u009e]/g, (c) => PDF_DOC[c.charCodeAt(0) - 128] ?? c);
}

function encodeString(s: string): Uint8Array {
  if (isAscii(s)) return latin1(`(${s.replace(/[\\()]/g, '\\$&').replace(/\r/g, '\\r').replace(/\n/g, '\\n')})`);
  return latin1(`<FEFF${Array.from(utf16(s, false), (x) => x.toString(16).padStart(2, '0')).join('')}>`);
}

/** "D:20240309140500+01'00'" as "2024-03-09T14:05:00+01:00", and back. */
export function fromPdfDate(s: string): string {
  const m = /^(?:D:)?(\d{4})(\d\d)?(\d\d)?(\d\d)?(\d\d)?(\d\d)?(Z|[+-]\d\d)?'?(\d\d)?/.exec(s);
  if (!m) return s;
  const day = [m[1], m[2], m[3]].filter(Boolean).join('-');
  if (!m[4]) return day;
  const zone = m[7] === 'Z' ? 'Z' : m[7] ? `${m[7]}:${m[8] ?? '00'}` : '';
  return `${day}T${m[4]}:${m[5] ?? '00'}:${m[6] ?? '00'}${zone}`;
}
export function toPdfDate(s: string): string {
  const m = /^(\d{4})(?:-(\d\d))?(?:-(\d\d))?(?:[T ](\d\d):(\d\d)(?::(\d\d))?(?:\.\d+)?(Z|[+-]\d\d:?\d\d)?)?$/.exec(s.trim());
  if (!m) return '';
  const zone = m[7] === 'Z' ? 'Z' : m[7] ? `${m[7].slice(0, 3)}'${m[7].slice(-2)}'` : '';
  return `D:${m[1]}${m[2] ?? '01'}${m[3] ?? '01'}${m[4] ? `${m[4]}${m[5]}${m[6] ?? '00'}${zone}` : ''}`;
}

/* The file: where each object is, by its table of contents and any earlier ones. */

type Place = { offset: number } | { stream: number; index: number };

interface Pdf {
  b: Uint8Array;
  places: Map<number, Place>;
  trailer: Dict;
  startxref: number;
  /** Whether the newest table of contents is itself a stream, which the update's must match. */
  streamed: boolean;
}

interface PdfObject {
  /** Where the object's value is: in the file, or in the object stream it was unpacked from. */
  b: Uint8Array;
  start: number;
  end: number;
}

function objectAt(b: Uint8Array, offset: number, num?: number): PdfObject {
  const m = /^\s*(\d+)\s+\d+\s+obj/.exec(fromLatin1(b.subarray(offset, offset + 40)));
  if (!m || (num !== undefined && Number(m[1]) !== num)) return damaged(`object at ${offset}`);
  const start = skipSpace(b, offset + m[0].length);
  return { b, start, end: valueEnd(b, start) };
}

/** A stream's raw data: after the dictionary and the word "stream". */
function streamRange(b: Uint8Array, dictEnd: number, length: number): { start: number; end: number } | null {
  let at = skipSpace(b, dictEnd);
  if (!startsWith(b, 'stream', at)) return null;
  at += 6;
  if (b[at] === 13) at++;
  if (b[at] === 10) at++;
  const end = Number.isFinite(length) && startsWith(b, 'endstream', skipSpace(b, at + length)) ? at + length : indexOf(b, 'endstream', at);
  return end < at ? null : { start: at, end };
}

function unpack(dict: Dict, raw: Uint8Array): Uint8Array {
  const filter = fromLatin1(dict.get('Filter') ?? new Uint8Array(0)).replace(/[[\]\s]/g, '');
  let data = raw;
  if (filter === '/FlateDecode') {
    try {
      data = unzlibSync(raw);
    } catch {
      return damaged('stream');
    }
  } else if (filter) throw new MetadataError('layout', filter);
  const params = dict.get('DecodeParms');
  if (!params || params[0] !== 60) return data;
  const p = parseDict(params).dict;
  if ((toNumber(p.get('Predictor')) || 1) < 10) return data;
  // The PNG filters, one byte per pixel, as tables of contents use them.
  const width = toNumber(p.get('Columns')) || 1;
  const out = new Uint8Array(Math.floor(data.length / (width + 1)) * width);
  for (let row = 0; row * (width + 1) + width < data.length; row++) {
    const kind = data[row * (width + 1)]!;
    for (let i = 0; i < width; i++) {
      const x = data[row * (width + 1) + 1 + i]!;
      const left = i ? out[row * width + i - 1]! : 0;
      const up = row ? out[(row - 1) * width + i]! : 0;
      const corner = row && i ? out[(row - 1) * width + i - 1]! : 0;
      const [pa, pb, pc] = [Math.abs(up - corner), Math.abs(left - corner), Math.abs(left + up - 2 * corner)];
      const paeth = pa <= pb && pa <= pc ? left : pb <= pc ? up : corner;
      out[row * width + i] = x + (kind === 1 ? left : kind === 2 ? up : kind === 3 ? (left + up) >> 1 : kind === 4 ? paeth : 0);
    }
  }
  return out;
}

async function open(src: Source): Promise<Pdf> {
  const b = await readExact(src, 0, src.size);
  if (indexOf(b.subarray(0, 1024), '%PDF-') === -1) return damaged('no PDF header');
  const mark = lastIndexOf(b, 'startxref');
  const startxref = mark === -1 ? NaN : parseInt(fromLatin1(b.subarray(mark + 9, mark + 40)).trim(), 10);
  if (!(startxref > 0 && startxref < b.length)) return damaged('no startxref');
  const pdf: Pdf = { b, places: new Map(), trailer: new Map(), startxref, streamed: false };
  const seen = new Set<number>();
  const queue = [startxref];
  while (queue.length) {
    const at = queue.shift()!;
    if (!(at >= 0 && at < b.length) || seen.has(at)) continue;
    seen.add(at);
    const dict = readTable(pdf, skipSpace(b, at));
    if (seen.size === 1) pdf.trailer = dict;
    for (const key of ['XRefStm', 'Prev']) {
      const next = toNumber(dict.get(key));
      if (Number.isFinite(next)) queue.push(next);
    }
  }
  if (!toRef(pdf.trailer.get('Root'))) return damaged('no Root');
  if (pdf.trailer.has('Encrypt')) throw new MetadataError('encrypted');
  return pdf;
}

function readTable(pdf: Pdf, start: number): Dict {
  const { b, places } = pdf;
  const add = (num: number, place: Place) => {
    if (!places.has(num)) places.set(num, place);
  };
  if (startsWith(b, 'xref', start)) {
    let at = skipSpace(b, start + 4);
    while (isDigit(b[at])) {
      const m = /^(\d+)\s+(\d+)\s*/.exec(fromLatin1(b.subarray(at, at + 40)));
      if (!m) return damaged('xref');
      at += m[0].length;
      const [first, count] = [Number(m[1]), Number(m[2])];
      for (let i = 0; i < count; i++, at += 20) {
        const line = fromLatin1(b.subarray(at, at + 18));
        // A free entry still hides an older table's.
        if (line[17] === 'n') add(first + i, { offset: Number(line.slice(0, 10)) });
        else add(first + i, { offset: -1 });
      }
      at = skipSpace(b, at);
    }
    if (!startsWith(b, 'trailer', at)) return damaged('trailer');
    return parseDict(b, at + 7).dict;
  }
  const obj = objectAt(b, start);
  const { dict, end } = parseDict(b, obj.start);
  const range = streamRange(b, end, toNumber(dict.get('Length')));
  if (!range || !dict.has('W')) return damaged('xref stream');
  if (start === skipSpace(b, pdf.startxref)) pdf.streamed = true;
  const data = unpack(dict, b.subarray(range.start, range.end));
  const list = (key: string) => fromLatin1(dict.get(key) ?? new Uint8Array(0)).match(/\d+/g)?.map(Number);
  const w = list('W') ?? [1, 2, 1];
  const index = list('Index') ?? [0, toNumber(dict.get('Size'))];
  let at = 0;
  const read = (size: number, fallback: number) => {
    let n = size ? 0 : fallback;
    for (let i = 0; i < size; i++) n = n * 256 + (data[at++] ?? 0);
    return n;
  };
  for (let s = 0; s + 1 < index.length; s += 2) {
    for (let i = 0; i < index[s + 1]! && at < data.length; i++) {
      const [type, a, c] = [read(w[0]!, 1), read(w[1]!, 0), read(w[2]!, 0)];
      add(index[s]! + i, type === 1 ? { offset: a } : type === 2 ? { stream: a, index: c } : { offset: -1 });
    }
  }
  return dict;
}

interface ObjectStream {
  dict: Dict;
  data: Uint8Array;
  /** Each object's number and where its value starts in `data`. */
  list: { num: number; at: number }[];
  range: { start: number; end: number };
}

function objectStream(pdf: Pdf, num: number): ObjectStream {
  const place = pdf.places.get(num);
  if (!place || !('offset' in place)) return damaged('object stream');
  const obj = objectAt(pdf.b, place.offset, num);
  const { dict, end } = parseDict(pdf.b, obj.start);
  const range = streamRange(pdf.b, end, lengthOf(pdf, dict));
  if (!range) return damaged('object stream');
  const data = unpack(dict, pdf.b.subarray(range.start, range.end));
  const first = toNumber(dict.get('First'));
  const numbers = fromLatin1(data.subarray(0, first)).match(/\d+/g)?.map(Number) ?? [];
  const list = [];
  for (let i = 0; i + 1 < numbers.length; i += 2) list.push({ num: numbers[i]!, at: first + numbers[i + 1]! });
  return { dict, data, list, range };
}

function getObject(pdf: Pdf, num: number): PdfObject | null {
  const place = pdf.places.get(num);
  if (!place) return null;
  if ('offset' in place) return place.offset > 0 ? objectAt(pdf.b, place.offset, num) : null;
  const { data, list } = objectStream(pdf, place.stream);
  const entry = list.find((x) => x.num === num);
  if (!entry) return null;
  const start = skipSpace(data, entry.at);
  return { b: data, start, end: valueEnd(data, start) };
}

function lengthOf(pdf: Pdf, dict: Dict): number {
  const ref = toRef(dict.get('Length'));
  if (!ref) return toNumber(dict.get('Length'));
  const obj = getObject(pdf, ref.num);
  return obj ? toNumber(obj.b.subarray(obj.start, obj.end)) : NaN;
}

function dictOf(pdf: Pdf, raw: Uint8Array | undefined): Dict | null {
  if (!raw) return null;
  const ref = toRef(raw);
  if (!ref) return raw[0] === 60 && raw[1] === 60 ? parseDict(raw).dict : null;
  const obj = getObject(pdf, ref.num);
  return obj && obj.b[obj.start] === 60 && obj.b[obj.start + 1] === 60 ? parseDict(obj.b, obj.start).dict : null;
}

/* The document's two sets of tags. */

const INFO: Partial<Record<FieldId, string>> = { title: 'Title', artist: 'Author', subject: 'Subject', keywords: 'Keywords', software: 'Creator', producer: 'Producer', date: 'CreationDate', modified: 'ModDate' };
const isDate = (field: FieldId): boolean => field === 'date' || field === 'modified';
const infoField = (key: string): FieldId | null => (Object.entries(INFO) as [FieldId, string][]).find(([, k]) => k === key)?.[0] ?? null;

function readInfo(info: Dict | null): { fields: Fields; custom: CustomTag[] } {
  const fields: Fields = {};
  const custom: CustomTag[] = [];
  for (const [key, raw] of info ?? []) {
    const value = decodeString(raw)?.trim();
    if (!value) continue;
    const field = infoField(key);
    if (field) fields[field] = isDate(field) ? fromPdfDate(value) : field === 'keywords' && !value.includes(';') && value.includes(',') ? joinValues(value.split(',')) : value;
    else custom.push({ key, value });
  }
  return { fields, custom };
}

interface Packet {
  num: number;
  gen: number;
  text: string;
  range: { start: number; end: number };
}

function xmpOf(pdf: Pdf, root: Dict): Packet | null {
  const ref = toRef(root.get('Metadata'));
  const place = ref && pdf.places.get(ref.num);
  if (!ref || !place || !('offset' in place) || place.offset <= 0) return null;
  const obj = objectAt(pdf.b, place.offset, ref.num);
  const { dict, end } = parseDict(pdf.b, obj.start);
  const range = streamRange(pdf.b, end, lengthOf(pdf, dict));
  return range && { ...ref, range, text: fromUtf8(unpack(dict, pdf.b.subarray(range.start, range.end))) };
}

export const pdfEngine: Engine = {
  async read(src) {
    const pdf = await open(src);
    const root = dictOf(pdf, pdf.trailer.get('Root')) ?? damaged('no catalog');
    const { fields, custom } = readInfo(dictOf(pdf, pdf.trailer.get('Info')));
    const packet = xmpOf(pdf, root);
    const pages = toNumber(dictOf(pdf, root.get('Pages'))?.get('Count'));
    const version = /%PDF-(\d\.\d)/.exec(fromLatin1(pdf.b.subarray(0, 1024)))?.[1] ?? '';
    const xmp = packet ? readXmp(packet.text, PDF_XMP) : {};
    delete xmp.language;
    return {
      tags: { fields: { ...xmp, ...fields }, custom, pictures: [] },
      info: { format: `PDF ${version}`.trim(), ...(Number.isFinite(pages) ? { pages } : {}) },
    };
  },

  async write(src, edit) {
    const pdf = await open(src);
    const { b, trailer } = pdf;
    if (indexOf(b, '/ByteRange') !== -1) throw new MetadataError('signed');
    const root = dictOf(pdf, trailer.get('Root')) ?? damaged('no catalog');
    const infoRef = toRef(trailer.get('Info'));
    const packet = xmpOf(pdf, root);
    let size = toNumber(trailer.get('Size'));
    const objects: { num: number; gen: number; body: Uint8Array }[] = [];
    const blanks: { start: number; end: number }[] = [];

    const info: Dict = edit.strip ? new Map() : new Map(dictOf(pdf, trailer.get('Info')) ?? []);
    for (const [field, key] of Object.entries(INFO) as [FieldId, string][]) {
      const value = edit.fields[field];
      if (value === undefined) continue;
      const text = isDate(field) ? toPdfDate(value) : field === 'keywords' ? splitValues(value).join(', ') : value;
      if (text) info.set(key, encodeString(text));
      else info.delete(key);
    }
    if (edit.custom) {
      for (const [key, raw] of [...info]) if (!infoField(key) && decodeString(raw) !== null) info.delete(key);
      for (const { key, value } of edit.custom) if (key.trim() && value) info.set(key.trim(), encodeString(value));
    }
    const infoNum = infoRef?.num ?? size++;
    if (infoRef) erase(pdf, infoRef.num, blanks, objects);
    objects.push({ num: infoNum, gen: infoRef?.gen ?? 0, body: buildDict(info) });

    // Copyright has no place in the plain set of tags, so it is worth an XMP packet of its own.
    if (packet || edit.fields.copyright) {
      const changes: Fields = { ...edit.fields };
      for (const f of ['date', 'modified'] as const) if (changes[f]) changes[f] = fromPdfDate(toPdfDate(changes[f]));
      const xml = editXmp(edit.strip ? null : (packet?.text ?? null), changes, PDF_XMP);
      const data = utf8(wrapXmp(xml ?? '<x:xmpmeta xmlns:x="adobe:ns:meta/"><rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"/></x:xmpmeta>'));
      const num = packet?.num ?? size++;
      const head = latin1(`<</Type /Metadata /Subtype /XML /Length ${data.length}>>\nstream\n`);
      objects.push({ num, gen: packet?.gen ?? 0, body: concat([head, data, latin1('\nendstream')]) });
      if (packet) blanks.push(packet.range);
      else {
        const rootRef = toRef(trailer.get('Root'))!;
        objects.push({ ...rootRef, body: buildDict(new Map([...root, ['Metadata', latin1(`${num} 0 R`)]])) });
      }
    }
    return [...blanked(b, blanks), appendix(pdf, objects, size, infoNum, infoRef?.gen ?? 0)];
  },
};

/** Take an object's old value out of the file. One packed among others means writing those others again without it. */
function erase(pdf: Pdf, num: number, blanks: { start: number; end: number }[], objects: { num: number; gen: number; body: Uint8Array }[]): void {
  const place = pdf.places.get(num);
  if (!place) return;
  if ('offset' in place) {
    if (place.offset <= 0) return;
    const obj = objectAt(pdf.b, place.offset, num);
    if (obj.end - obj.start > 4) blanks.push({ start: obj.start + 2, end: obj.end - 2 });
    return;
  }
  const { data, list, dict, range } = objectStream(pdf, place.stream);
  const entry = list.find((x) => x.num === num);
  if (!entry) return;
  const start = skipSpace(data, entry.at);
  const clean = data.slice();
  clean.fill(32, start + 2, valueEnd(data, start) - 2);
  const packed = zlibSync(clean);
  const next: Dict = new Map([...dict].filter(([k]) => k !== 'DecodeParms'));
  next.set('Filter', latin1('/FlateDecode'));
  next.set('Length', latin1(String(packed.length)));
  objects.push({ num: place.stream, gen: 0, body: concat([buildDict(next), latin1('\nstream\n'), packed, latin1('\nendstream')]) });
  blanks.push(range);
}

function blanked(b: Uint8Array, ranges: { start: number; end: number }[]): (Uint8Array | { start: number; end: number })[] {
  const out: (Uint8Array | { start: number; end: number })[] = [];
  let at = 0;
  for (const r of ranges.sort((x, y) => x.start - y.start)) {
    if (r.start < at) continue;
    out.push({ start: at, end: r.start }, new Uint8Array(r.end - r.start).fill(32));
    at = r.end;
  }
  out.push({ start: at, end: b.length });
  return out;
}

/** The update: the new objects, a table of contents for them, and a pointer back to the old one. */
function appendix(pdf: Pdf, objects: { num: number; gen: number; body: Uint8Array }[], size: number, infoNum: number, infoGen: number): Uint8Array {
  const out: Uint8Array[] = [latin1('\n')];
  let at = pdf.b.length + 1;
  const push = (b: Uint8Array) => {
    out.push(b);
    at += b.length;
  };
  const rows: { num: number; gen: number; offset: number }[] = [];
  for (const o of objects) {
    rows.push({ num: o.num, gen: o.gen, offset: at });
    push(concat([latin1(`${o.num} ${o.gen} obj\n`), o.body, latin1('\nendobj\n')]));
  }
  const trailer: Dict = new Map();
  for (const key of ['Root', 'ID']) {
    const raw = pdf.trailer.get(key);
    if (raw) trailer.set(key, raw);
  }
  trailer.set('Info', latin1(`${infoNum} ${infoGen} R`));
  trailer.set('Prev', latin1(String(pdf.startxref)));
  const table = at;
  if (pdf.streamed) {
    const num = size++;
    rows.push({ num, gen: 0, offset: table });
    rows.sort((a, b) => a.num - b.num);
    const data = concat(rows.flatMap((r) => [Uint8Array.of(1), u32be(r.offset), Uint8Array.of(r.gen >> 8, r.gen & 255)]));
    trailer.set('Type', latin1('/XRef'));
    trailer.set('Size', latin1(String(size)));
    trailer.set('W', latin1('[1 4 2]'));
    trailer.set('Index', latin1(`[${rows.map((r) => `${r.num} 1`).join(' ')}]`));
    trailer.set('Length', latin1(String(data.length)));
    push(concat([latin1(`${num} 0 obj\n`), buildDict(trailer), latin1('\nstream\n'), data, latin1('\nendstream\nendobj\n')]));
  } else {
    rows.sort((a, b) => a.num - b.num);
    trailer.set('Size', latin1(String(size)));
    const lines = rows.map((r) => `${r.num} 1\n${String(r.offset).padStart(10, '0')} ${String(r.gen).padStart(5, '0')} n \n`).join('');
    push(concat([latin1(`xref\n${lines}trailer\n`), buildDict(trailer), latin1('\n')]));
  }
  push(latin1(`startxref\n${table}\n%%EOF\n`));
  return concat(out);
}

