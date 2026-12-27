/**
 * ZIP files edited in place: books, comics and Office documents are ZIPs with their tags in one small entry. Entries
 * that did not change are copied still compressed, so a comic of a gigabyte is not unpacked to change its title.
 */
import { deflateSync, inflateSync } from 'fflate';
import { concat, crc32, fromLatin1, fromUtf8, isAscii, latin1, readExact, u16le, u32le, utf8, view } from './bytes';
import { MetadataError, type Part, type Source } from './types';

export interface ZipEntry {
  name: string;
  rawName: Uint8Array;
  flags: number;
  method: number;
  time: number;
  crc: number;
  packed: number;
  size: number;
  attributes: number;
  offset: number;
}

const CENTRAL = 0x02014b50;
const END = 0x06054b50;
const UTF8 = 0x800;

export async function readZip(src: Source): Promise<ZipEntry[]> {
  const from = Math.max(0, src.size - 65557);
  const tail = await src.read(from, src.size);
  const t = view(tail);
  let end = -1;
  for (let i = tail.length - 22; i >= 0 && end === -1; i--) if (t.getUint32(i, true) === END) end = i;
  if (end === -1) throw new MetadataError('damaged', 'no ZIP directory');
  const count = t.getUint16(end + 10, true);
  const size = t.getUint32(end + 12, true);
  const start = t.getUint32(end + 16, true);
  if (start === 0xffffffff || count === 0xffff) throw new MetadataError('layout', 'ZIP64');
  const b = await readExact(src, start, start + size);
  const v = view(b);
  const out: ZipEntry[] = [];
  for (let at = 0, i = 0; i < count && at + 46 <= b.length; i++) {
    if (v.getUint32(at, true) !== CENTRAL) throw new MetadataError('damaged', 'ZIP directory');
    const [name, extra, comment] = [v.getUint16(at + 28, true), v.getUint16(at + 30, true), v.getUint16(at + 32, true)];
    const rawName = b.slice(at + 46, at + 46 + name);
    const flags = v.getUint16(at + 8, true);
    if (flags & 1) throw new MetadataError('encrypted');
    const entry: ZipEntry = {
      name: flags & UTF8 ? fromUtf8(rawName) : fromLatin1(rawName),
      rawName,
      flags,
      method: v.getUint16(at + 10, true),
      time: v.getUint32(at + 12, true),
      crc: v.getUint32(at + 16, true),
      packed: v.getUint32(at + 20, true),
      size: v.getUint32(at + 24, true),
      attributes: v.getUint32(at + 38, true),
      offset: v.getUint32(at + 42, true),
    };
    if (entry.packed === 0xffffffff || entry.size === 0xffffffff || entry.offset === 0xffffffff) throw new MetadataError('layout', 'ZIP64');
    out.push(entry);
    at += 46 + name + extra + comment;
  }
  return out;
}

export async function entryRange(src: Source, e: ZipEntry): Promise<{ start: number; end: number }> {
  // The entry's own header may have other extra fields than the directory's copy, so its length is read there.
  const v = view(await readExact(src, e.offset, e.offset + 30));
  const start = e.offset + 30 + v.getUint16(26, true) + v.getUint16(28, true);
  return { start, end: start + e.packed };
}

/** The unpacked bytes of an entry. `limit` guards against one that unpacks to far more than tags ever are. */
export async function unzipEntry(src: Source, e: ZipEntry, limit = 64 * 1024 * 1024): Promise<Uint8Array> {
  if (e.size > limit) throw new MetadataError('too-large', e.name);
  const { start, end } = await entryRange(src, e);
  const raw = await readExact(src, start, end);
  if (e.method === 0) return raw;
  if (e.method !== 8) throw new MetadataError('layout', `ZIP method ${e.method}`);
  try {
    return inflateSync(raw, { out: new Uint8Array(e.size) });
  } catch {
    throw new MetadataError('damaged', e.name);
  }
}

/** An entry that is nice to have, such as a cover to show. Null when it is damaged or packed in a way not read here. */
export async function tryUnzipEntry(src: Source, e: ZipEntry): Promise<Uint8Array | null> {
  try {
    return await unzipEntry(src, e);
  } catch (error) {
    if (error instanceof MetadataError) return null;
    throw error;
  }
}

/** The archive with `changes` made: new bytes for a name, or null to leave it out. New names go last. */
export async function rewriteZip(src: Source, entries: readonly ZipEntry[], changes: ReadonlyMap<string, Uint8Array | null>): Promise<Part[]> {
  const out: Part[] = [];
  const directory: Uint8Array[] = [];
  let at = 0;
  let count = 0;
  const add = (e: Omit<ZipEntry, 'name' | 'offset'>, data: Part) => {
    // Sizes are known, so no entry needs the trailing record that bit 3 promises.
    const flags = e.flags & ~8;
    const shared = concat([u16le(flags), u16le(e.method), u32le(e.time), u32le(e.crc), u32le(e.packed), u32le(e.size), u16le(e.rawName.length), u16le(0)]);
    const local = concat([u32le(0x04034b50), u16le(20), shared, e.rawName]);
    directory.push(concat([u32le(CENTRAL), u16le(20), u16le(20), shared, u16le(0), u16le(0), u16le(0), u32le(e.attributes), u32le(at), e.rawName]));
    out.push(local, data);
    at += local.length + e.packed;
    count++;
    if (at > 0xffffffff) throw new MetadataError('too-large', 'ZIP is 32-bit');
  };
  const fresh = (data: Uint8Array, old: ZipEntry | undefined, name: string) => {
    const store = old?.method === 0;
    const packed = store ? data : deflateSync(data, { level: 6 });
    add(
      {
        rawName: old?.rawName ?? (isAscii(name) ? latin1(name) : utf8(name)),
        flags: old ? old.flags : isAscii(name) ? 0 : UTF8,
        method: store ? 0 : 8,
        time: old?.time ?? 0x5a21_0000,
        crc: crc32(data),
        packed: packed.length,
        size: data.length,
        attributes: old?.attributes ?? 0,
      },
      packed,
    );
  };
  const names = new Set(entries.map((e) => e.name));
  for (const e of entries) {
    const change = changes.get(e.name);
    if (change === null) continue;
    if (change) fresh(change, e, e.name);
    else add(e, await entryRange(src, e));
  }
  for (const [name, data] of changes) if (data && !names.has(name)) fresh(data, undefined, name);
  const body = concat(directory);
  return [...out, body, concat([u32le(END), u16le(0), u16le(0), u16le(count), u16le(count), u32le(body.length), u32le(at), u16le(0)])];
}

export const isZip = (head: Uint8Array): boolean => head[0] === 0x50 && head[1] === 0x4b && head[2] === 3 && head[3] === 4;
