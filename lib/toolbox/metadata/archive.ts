/**
 * Archives opened as folders: what is in one, and the same archive again as a ZIP with some of its files replaced.
 * A ZIP is read here, piece by piece. The other kinds are unpacked by libarchive in a worker (`unpack.ts`).
 */
import { blobSource, fromUtf8, startsWith } from './bytes';
import { MetadataError, type Source } from './types';
import { entryRange, isZip, readZip, type ZipEntry } from './zip';

export type ArchiveKind = 'zip' | 'other';

export interface ArchiveFile {
  /** Its place in the archive, with `/` between folders. */
  path: string;
  data: Blob;
  modified: number;
  /** Whether it was kept compressed and is worth compressing again. */
  packs: boolean;
}

/** An unpacked archive holds at most this much, so a small file made to unpack without end is refused. */
export const MOST_UNPACKED = 0xffffffff;
export const MOST_FILES = 20_000;

const NAMES = /\.(zip|7z|rar|tar|tgz|tbz2?|txz|gz|bz2|xz)$/i;

/** Which files are opened as folders. The name decides with the content: an EPUB is a ZIP and is not one of these. */
export async function archiveKind(src: Source, name: string): Promise<ArchiveKind | null> {
  if (!NAMES.test(name)) return null;
  // One part of a RAR that was split up holds only some of its files.
  if (/\.part\d+\.rar$/i.test(name)) throw new MetadataError('layout', 'one part of a RAR');
  const head = await src.read(0, 512);
  if (isZip(head) || startsWith(head, [0x50, 0x4b, 5, 6])) return 'zip';
  const known = startsWith(head, [0x37, 0x7a, 0xbc, 0xaf]) || startsWith(head, 'Rar!') || startsWith(head, [0x1f, 0x8b]) || startsWith(head, 'BZh') || startsWith(head, [0xfd, 0x37, 0x7a, 0x58]) || startsWith(head, 'ustar', 257);
  return known ? 'other' : null;
}

/** The archive's name with no extension, `.tar.gz` counting as one. */
export const archiveStem = (name: string): string => name.replace(NAMES, '').replace(/\.tar$/i, '') || name;

/** A path that stays inside the folder it is unpacked to. */
export function safePath(path: string): string {
  return path
    .replace(/\\/g, '/')
    .split('/')
    .filter((part) => part && part !== '.' && part !== '..')
    .join('/');
}

const CP437 =
  'ÇüéâäàåçêëèïîìÄÅÉæÆôöòûùÿÖÜ¢£¥₧ƒáíóúñÑªº¿⌐¬½¼¡«»░▒▓│┤╡╢╖╕╣║╗╝╜╛┐└┴┬├─┼╞╟╚╔╩╦╠═╬╧╨╤╥╙╘╒╓╫╪┘┌█▄▌▐▀αßΓπΣσµτΦΘΩδ∞φε∩≡±≥≤⌠⌡÷≈°∙·√ⁿ²■\u00a0';

/** An entry's name. Many programs write UTF-8 without saying so, so that is tried before the old PC characters. */
function entryName(e: ZipEntry): string {
  try {
    return new TextDecoder('utf-8', { fatal: true }).decode(e.rawName);
  } catch {
    return e.flags & 0x800 ? fromUtf8(e.rawName) : Array.from(e.rawName, (b) => (b < 0x80 ? String.fromCharCode(b) : CP437[b - 0x80])).join('');
  }
}

const fromDos = (time: number): number =>
  new Date(1980 + (time >>> 25), ((time >>> 21) & 15) - 1, (time >>> 16) & 31, (time >>> 11) & 31, (time >>> 5) & 63, (time & 31) * 2).getTime();

/** Unpack one entry as a stream, stopping as soon as it gives more than it said it holds. */
async function inflate(packed: Blob, size: number, name: string): Promise<Blob> {
  let got = 0;
  const count = new TransformStream<Uint8Array<ArrayBuffer>, Uint8Array<ArrayBuffer>>({
    transform(chunk, control) {
      got += chunk.length;
      if (got > size) control.error(new MetadataError('damaged', name));
      else control.enqueue(chunk);
    },
  });
  try {
    const out = await new Response(packed.stream().pipeThrough(new DecompressionStream('deflate-raw')).pipeThrough(count)).blob();
    if (out.size === size) return out;
  } catch {
    // Reported below, as every broken entry is.
  }
  throw new MetadataError('damaged', name);
}

/** Every file in a ZIP. What is stored in it as it is, as music usually is, is not copied or held in memory. */
export async function openZip(zip: Blob): Promise<ArchiveFile[]> {
  const src = blobSource(zip);
  const entries = (await readZip(src)).filter((e) => !/[\\/]$/.test(entryName(e)));
  if (entries.length > MOST_FILES || entries.reduce((sum, e) => sum + e.size, 0) > MOST_UNPACKED) throw new MetadataError('too-large', 'archive');
  const out: ArchiveFile[] = [];
  for (const e of entries) {
    const path = safePath(entryName(e));
    if (!path) continue;
    if (e.method !== 0 && e.method !== 8) throw new MetadataError('layout', `ZIP method ${e.method}`);
    const { start, end } = await entryRange(src, e);
    if (end > zip.size) throw new MetadataError('damaged', path);
    const raw = zip.slice(start, end);
    out.push({ path, data: e.method === 0 ? raw : await inflate(raw, e.size, path), modified: fromDos(e.time), packs: e.method === 8 && e.packed < e.size * 0.9 });
  }
  return out;
}

/** Where a file goes when it is saved: a new name with no folder in it stays in the folder the file was in. */
export function targetPath(folder: string, name: string, renamed: string | null): string {
  if (renamed?.includes('/')) return renamed;
  return [folder, renamed ?? name].filter(Boolean).join('/');
}
