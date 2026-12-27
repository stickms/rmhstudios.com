/**
 * Many finished files in one ZIP. They are stored and not compressed unless asked (music, video and pictures already
 * are), so the ZIP is made of the files themselves with a header before each, and an album of a gigabyte is never held in memory.
 */
import { concat, crc32, u16le, u32le, utf8 } from './bytes';
import { MetadataError } from './types';

export interface BundleFile {
  /** With `/` between folders. */
  name: string;
  data: Blob;
  modified: number;
  /** Compress it. Left out for what is compressed already. */
  pack?: boolean;
}

const CHUNK = 4 * 1024 * 1024;
const LIMIT = 0xffffffff;

async function checksum(blob: Blob): Promise<number> {
  let crc = 0;
  for (let at = 0; at < blob.size; at += CHUNK) crc = crc32(new Uint8Array(await blob.slice(at, at + CHUNK).arrayBuffer()), crc);
  return crc;
}

/** The time as a ZIP holds it: local, in steps of two seconds, and no earlier than 1980. */
function dosTime(ms: number): number {
  const d = new Date(ms);
  if (d.getFullYear() < 1980) return 0x00210000;
  return (((d.getFullYear() - 1980) << 25) | ((d.getMonth() + 1) << 21) | (d.getDate() << 16) | (d.getHours() << 11) | (d.getMinutes() << 5) | (d.getSeconds() >> 1)) >>> 0;
}

export async function bundle(files: readonly BundleFile[], onFile?: (done: number) => void): Promise<Blob> {
  const parts: BlobPart[] = [];
  const directory: Uint8Array[] = [];
  let at = 0;
  for (const [i, f] of files.entries()) {
    const name = utf8(f.name);
    // Bit 11 says the name is UTF-8.
    const packed = f.pack ? await new Response(f.data.stream().pipeThrough(new CompressionStream('deflate-raw'))).blob() : f.data;
    const smaller = packed.size < f.data.size;
    const data = smaller ? packed : f.data;
    const shared = concat([u16le(0x0800), u16le(smaller ? 8 : 0), u32le(dosTime(f.modified)), u32le(await checksum(f.data)), u32le(data.size), u32le(f.data.size), u16le(name.length), u16le(0)]);
    const head = concat([u32le(0x04034b50), u16le(20), shared, name]);
    directory.push(concat([u32le(0x02014b50), u16le(20), u16le(20), shared, u16le(0), u16le(0), u16le(0), u32le(0), u32le(at), name]));
    parts.push(head as BlobPart, data);
    at += head.length + data.size;
    if (at > LIMIT) throw new MetadataError('too-large', 'over 4 GB');
    onFile?.(i + 1);
  }
  const listing = concat(directory);
  const end = concat([u32le(0x06054b50), u16le(0), u16le(0), u16le(files.length), u16le(files.length), u32le(listing.length), u32le(at), u16le(0)]);
  return new Blob([...parts, listing as BlobPart, end as BlobPart], { type: 'application/zip' });
}
