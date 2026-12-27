/**
 * Archives for the compressor's "Archive" mode, written with fflate (already the site's zip library). ZIP bundles every
 * file into one; GZIP, zlib and raw Deflate compress each file on its own. Level 0 stores without compressing. Pure.
 */
import { deflateSync, gzipSync, zipSync, zlibSync, type Zippable } from 'fflate';

export type ArchiveFormat = 'zip' | 'gzip' | 'zlib' | 'deflate';
export const ARCHIVE_FORMATS: readonly ArchiveFormat[] = ['zip', 'gzip', 'zlib', 'deflate'];
export type ArchiveLevel = 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9;

export interface ArchiveInput {
  name: string;
  data: Uint8Array;
  /** Last-modified time, milliseconds since the epoch. */
  mtime?: number;
}

export interface ArchiveOutput {
  name: string;
  data: Uint8Array;
}

const EXT: Record<Exclude<ArchiveFormat, 'zip'>, string> = { gzip: 'gz', zlib: 'zz', deflate: 'deflate' };

/**
 * `name` made safe to unpack anywhere: no folder separators (so no entry can climb out of the folder it is unpacked
 * into), no control characters, none of the characters Windows refuses, no name that is only dots, and at most 200
 * characters with its extension kept.
 */
export function safeEntryName(name: string): string {
  // eslint-disable-next-line no-control-regex -- control characters are what is being removed
  let safe = name.replace(/[\u0000-\u001f\u007f]/g, '').replace(/[\\/:*?"<>|]/g, '_').trim();
  if (/^\.*$/.test(safe)) safe = 'file';
  if (safe.length > 200) {
    const dot = safe.lastIndexOf('.');
    const ext = dot > 0 && safe.length - dot <= 16 ? safe.slice(dot) : '';
    safe = safe.slice(0, 200 - ext.length) + ext;
  }
  return safe;
}

/** `name`, made distinct from every name in `taken` by a counter before the extension (`a.txt`, `a (2).txt`). */
export function uniqueName(name: string, taken: Set<string>): string {
  let candidate = name;
  const dot = name.lastIndexOf('.');
  const stem = dot > 0 ? name.slice(0, dot) : name;
  const ext = dot > 0 ? name.slice(dot) : '';
  for (let i = 2; taken.has(candidate.toLowerCase()); i++) candidate = `${stem} (${i})${ext}`;
  taken.add(candidate.toLowerCase());
  return candidate;
}

/** The archive(s) for `files`. A ZIP is one file named `zipName`; the others are one file per input. */
export function buildArchive(
  files: readonly ArchiveInput[],
  format: ArchiveFormat,
  level: ArchiveLevel,
  zipName = 'archive.zip',
): ArchiveOutput[] {
  if (format === 'zip') {
    const taken = new Set<string>();
    const entries: Zippable = {};
    for (const file of files) {
      const name = uniqueName(safeEntryName(file.name), taken);
      entries[name] = [file.data, { level, mtime: file.mtime ? new Date(file.mtime) : undefined }];
    }
    return [{ name: zipName, data: zipSync(entries) }];
  }
  return files.map((file) => {
    const inner = safeEntryName(file.name);
    const name = `${inner}.${EXT[format]}`;
    switch (format) {
      case 'gzip':
        return { name, data: gzipSync(file.data, { level, filename: inner, ...(file.mtime === undefined ? {} : { mtime: file.mtime }) }) };
      case 'zlib':
        return { name, data: zlibSync(file.data, { level }) };
      case 'deflate':
        return { name, data: deflateSync(file.data, { level }) };
    }
  });
}
