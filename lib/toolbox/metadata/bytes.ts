/** Byte helpers the metadata engines share: reading, building, text encodings and checksums. Pure. */
import { MetadataError, type Part, type Source } from './types';

export function concat(parts: readonly Uint8Array[]): Uint8Array {
  let size = 0;
  for (const p of parts) size += p.length;
  const out = new Uint8Array(size);
  let at = 0;
  for (const p of parts) {
    out.set(p, at);
    at += p.length;
  }
  return out;
}

export const view = (b: Uint8Array): DataView => new DataView(b.buffer, b.byteOffset, b.byteLength);

export function u16be(n: number): Uint8Array {
  return Uint8Array.of((n >>> 8) & 255, n & 255);
}
export function u32be(n: number): Uint8Array {
  return Uint8Array.of((n >>> 24) & 255, (n >>> 16) & 255, (n >>> 8) & 255, n & 255);
}
export function u16le(n: number): Uint8Array {
  return Uint8Array.of(n & 255, (n >>> 8) & 255);
}
export function u32le(n: number): Uint8Array {
  return Uint8Array.of(n & 255, (n >>> 8) & 255, (n >>> 16) & 255, (n >>> 24) & 255);
}
export function u64be(n: number): Uint8Array {
  return concat([u32be(Math.floor(n / 2 ** 32)), u32be(n >>> 0)]);
}

const utf8Encoder = new TextEncoder();
const utf8Decoder = new TextDecoder('utf-8');

export const utf8 = (s: string): Uint8Array => utf8Encoder.encode(s);
export const fromUtf8 = (b: Uint8Array): string => utf8Decoder.decode(b);

/** One byte per character; anything past U+00FF becomes "?". */
export function latin1(s: string): Uint8Array {
  const chars = Array.from(s);
  const out = new Uint8Array(chars.length);
  chars.forEach((c, i) => {
    const code = c.codePointAt(0) ?? 63;
    out[i] = code < 256 ? code : 63;
  });
  return out;
}

export function fromLatin1(b: Uint8Array): string {
  let s = '';
  for (let i = 0; i < b.length; i += 8192) s += String.fromCharCode(...b.subarray(i, i + 8192));
  return s;
}

export const isLatin1 = (s: string): boolean => {
  for (let i = 0; i < s.length; i++) if (s.charCodeAt(i) > 255) return false;
  return true;
};

export const isAscii = (s: string): boolean => {
  for (let i = 0; i < s.length; i++) if (s.charCodeAt(i) > 126) return false;
  return true;
};

/** UTF-16 without a byte order mark. */
export function utf16(s: string, littleEndian: boolean): Uint8Array {
  const out = new Uint8Array(s.length * 2);
  const v = view(out);
  for (let i = 0; i < s.length; i++) v.setUint16(i * 2, s.charCodeAt(i), littleEndian);
  return out;
}

/** UTF-16, by its byte order mark when it has one, otherwise by `littleEndian`. */
export function fromUtf16(b: Uint8Array, littleEndian: boolean): string {
  let le = littleEndian;
  let at = 0;
  if (b.length >= 2) {
    if (b[0] === 0xff && b[1] === 0xfe) [le, at] = [true, 2];
    else if (b[0] === 0xfe && b[1] === 0xff) [le, at] = [false, 2];
  }
  const v = view(b);
  const units: number[] = [];
  for (let i = at; i + 1 < b.length; i += 2) units.push(v.getUint16(i, le));
  let s = '';
  for (let i = 0; i < units.length; i += 8192) s += String.fromCharCode(...units.slice(i, i + 8192));
  return s;
}

export function ascii(b: Uint8Array, start: number, length: number): string {
  return fromLatin1(b.subarray(start, start + length));
}

export function startsWith(b: Uint8Array, prefix: string | readonly number[], at = 0): boolean {
  const want = typeof prefix === 'string' ? latin1(prefix) : prefix;
  if (b.length < at + want.length) return false;
  for (let i = 0; i < want.length; i++) if (b[at + i] !== want[i]) return false;
  return true;
}

/** The index of `needle` in `b` from `from`, or -1. */
export function indexOf(b: Uint8Array, needle: string, from = 0): number {
  const n = latin1(needle);
  const first = n[0] ?? 0;
  for (let i = b.indexOf(first, from); i !== -1; i = b.indexOf(first, i + 1)) if (startsWith(b, n as unknown as number[], i)) return i;
  return -1;
}

/** The last index of `needle` in `b`, or -1. */
export function lastIndexOf(b: Uint8Array, needle: string): number {
  const n = latin1(needle);
  const first = n[0] ?? 0;
  for (let i = b.lastIndexOf(first); i > -1; i = i === 0 ? -1 : b.lastIndexOf(first, i - 1)) if (startsWith(b, n as unknown as number[], i)) return i;
  return -1;
}

/** Exactly the bytes from `start` to `end`, or a `damaged` error when the file is shorter. */
export async function readExact(src: Source, start: number, end: number): Promise<Uint8Array> {
  if (start < 0 || end < start || end > src.size) throw new MetadataError('damaged', `range ${start}-${end} of ${src.size}`);
  const b = await src.read(start, end);
  if (b.length !== end - start) throw new MetadataError('damaged', 'short read');
  return b;
}

/** A blob (a `File`) as a source. */
export function blobSource(blob: Blob): Source {
  return { size: blob.size, read: async (start, end) => new Uint8Array(await blob.slice(start, Math.min(end, blob.size)).arrayBuffer()) };
}

/** Bytes in memory as a source. */
export function bytesSource(b: Uint8Array): Source {
  return { size: b.length, read: async (start, end) => b.slice(start, Math.min(end, b.length)) };
}

/** The output as a blob. Ranges are slices of the original, so nothing large is copied through memory. */
export function partsToBlob(source: Blob, parts: readonly Part[], type: string): Blob {
  return new Blob(parts.map((p) => (p instanceof Uint8Array ? (p as BlobPart) : source.slice(p.start, p.end))), { type });
}

export async function partsToBytes(src: Source, parts: readonly Part[]): Promise<Uint8Array> {
  return concat(await Promise.all(parts.map((p) => (p instanceof Uint8Array ? p : src.read(p.start, p.end)))));
}

function crcTable(poly: number, reflected: boolean): Uint32Array {
  const table = new Uint32Array(256);
  for (let n = 0; n < 256; n++) {
    let c = reflected ? n : n << 24;
    for (let k = 0; k < 8; k++) c = reflected ? (c & 1 ? (c >>> 1) ^ poly : c >>> 1) : c & 0x80000000 ? (c << 1) ^ poly : c << 1;
    table[n] = c >>> 0;
  }
  return table;
}

let zipCrc: Uint32Array | undefined;
let oggCrc: Uint32Array | undefined;

/** CRC-32 as ZIP and PNG use it. Pass the last result as `seed` to go on from it. */
export function crc32(b: Uint8Array, seed = 0): number {
  const table = (zipCrc ??= crcTable(0xedb88320, true));
  let c = ~seed;
  for (let i = 0; i < b.length; i++) c = (table[(c ^ b[i]!) & 255]! ^ (c >>> 8)) >>> 0;
  return ~c >>> 0;
}

/** The unreflected CRC-32 of an Ogg page. */
export function crcOgg(b: Uint8Array): number {
  const table = (oggCrc ??= crcTable(0x04c11db7, false));
  let c = 0;
  for (let i = 0; i < b.length; i++) c = ((c << 8) ^ table[((c >>> 24) ^ b[i]!) & 255]!) >>> 0;
  return c;
}

/** The picture type a file's first bytes say it is, which is trusted over a tag's own claim. */
export function sniffImage(b: Uint8Array): string | null {
  if (startsWith(b, [0xff, 0xd8, 0xff])) return 'image/jpeg';
  if (startsWith(b, [0x89, 0x50, 0x4e, 0x47])) return 'image/png';
  if (startsWith(b, 'GIF8')) return 'image/gif';
  if (startsWith(b, 'RIFF') && startsWith(b, 'WEBP', 8)) return 'image/webp';
  if (startsWith(b, 'BM')) return 'image/bmp';
  return null;
}

/** The width and height in a JPEG, PNG, GIF or WebP header, or null. */
export function imageSize(b: Uint8Array): { width: number; height: number } | null {
  const v = view(b);
  switch (sniffImage(b)) {
    case 'image/png':
      return b.length >= 24 ? { width: v.getUint32(16), height: v.getUint32(20) } : null;
    case 'image/gif':
      return b.length >= 10 ? { width: v.getUint16(6, true), height: v.getUint16(8, true) } : null;
    case 'image/webp':
      return webpSize(b);
    case 'image/jpeg': {
      let at = 2;
      while (at + 9 < b.length) {
        if (b[at] !== 0xff) return null;
        const marker = b[at + 1]!;
        if (marker === 0xff) {
          at++;
          continue;
        }
        if (marker >= 0xc0 && marker <= 0xcf && marker !== 0xc4 && marker !== 0xc8 && marker !== 0xcc)
          return { width: v.getUint16(at + 7), height: v.getUint16(at + 5) };
        at += 2 + v.getUint16(at + 2);
      }
      return null;
    }
    default:
      return null;
  }
}

/** The canvas size of a WebP file, from its first chunk. */
export function webpSize(b: Uint8Array): { width: number; height: number } | null {
  if (b.length < 30) return null;
  const v = view(b);
  const kind = ascii(b, 12, 4);
  if (kind === 'VP8X') return { width: 1 + (v.getUint32(24, true) & 0xffffff), height: 1 + (v.getUint32(26, true) >>> 8) };
  if (kind === 'VP8L') {
    const bits = v.getUint32(21, true);
    return { width: 1 + (bits & 0x3fff), height: 1 + ((bits >>> 14) & 0x3fff) };
  }
  if (kind === 'VP8 ') return { width: v.getUint16(26, true) & 0x3fff, height: v.getUint16(28, true) & 0x3fff };
  return null;
}

/** Several values in one field, as the editor shows them. */
export const joinValues = (values: readonly string[]): string => [...new Set(values.map((v) => v.trim()).filter(Boolean))].join('; ');
export const splitValues = (value: string): string[] =>
  value
    .split(';')
    .map((v) => v.trim())
    .filter(Boolean);

/** "3/12" as its two halves; either may be empty. */
export function splitPair(value: string): [string, string] {
  const [a = '', b = ''] = value.split('/');
  return [a.trim(), b.trim()];
}

/** The number at the start of `s`, or null. */
export function toInt(s: string | undefined): number | null {
  const m = /^\s*(\d{1,9})/.exec(s ?? '');
  return m ? Number(m[1]) : null;
}

/** An edit's fields that carry a value, with `undefined` read as "not changed". */
export function has<K extends string>(edit: Partial<Record<K, string>>, ...keys: readonly K[]): boolean {
  return keys.some((k) => edit[k] !== undefined);
}
