/** 7z, RAR and TAR archives (compressed or not), unpacked by libarchive. Runs in a worker: it does not pause to let go. */
import { MOST_FILES, MOST_UNPACKED, safePath } from './archive';
import { MetadataError } from './types';

/** The compiled library: its memory, and its C functions by name. */
export interface Libarchive {
  HEAPU8: Uint8Array;
  cwrap: <T extends (...args: never[]) => unknown>(name: string, returns: 'number' | 'string' | null, takes: readonly string[]) => T;
}

type OfPointer<T = number> = (pointer: number) => T;
/** A regular file, or one whose archive does not say what it is. */
const FILES: ReadonlySet<number> = new Set([0o100000, 0]);

function failure(message: string): MetadataError {
  if (/encrypt|passphrase/i.test(message)) return new MetadataError('encrypted');
  // A RAR that needs what libarchive leaves out, or the other parts it was split into.
  if (/support|volume/i.test(message)) return new MetadataError('layout', message);
  return new MetadataError('damaged', message);
}

/** Give each file in the archive to `onFile`. An archive that breaks part of the way through is refused as a whole. */
export function unpack(lib: Libarchive, bytes: Uint8Array, onFile: (path: string, data: Uint8Array<ArrayBuffer>) => void): void {
  const malloc = lib.cwrap<OfPointer>('malloc', 'number', ['number']);
  const free = lib.cwrap<OfPointer<void>>('free', null, ['number']);
  const open = lib.cwrap<(at: number, size: number, password: string | null, locale: string) => number>('archive_open', 'number', ['number', 'number', 'string', 'string']);
  const close = lib.cwrap<OfPointer<void>>('archive_close', null, ['number']);
  const next = lib.cwrap<OfPointer>('get_next_entry', 'number', ['number']);
  const read = lib.cwrap<(archive: number, size: number) => number>('get_filedata', 'number', ['number', 'number']);
  const skip = lib.cwrap<OfPointer>('archive_read_data_skip', 'number', ['number']);
  const errorIn = lib.cwrap<OfPointer<string>>('archive_error_string', 'string', ['number']);
  const encrypted = lib.cwrap<OfPointer>('archive_entry_is_encrypted', 'number', ['number']);
  const typeOf = lib.cwrap<OfPointer>('archive_entry_filetype', 'number', ['number']);
  const nameOf = lib.cwrap<OfPointer<string>>('archive_entry_pathname', 'string', ['number']);
  const sizeOf = lib.cwrap<OfPointer>('archive_entry_size', 'number', ['number']);

  const at = malloc(bytes.length);
  if (!at) throw new MetadataError('too-large', 'archive');
  lib.HEAPU8.set(bytes, at);
  const archive = open(at, bytes.length, null, 'en_US.UTF-8');
  try {
    if (!archive) throw new MetadataError('damaged', 'archive');
    let total = 0;
    let count = 0;
    for (let entry = next(archive); entry; entry = next(archive)) {
      count++;
      if (encrypted(entry)) throw new MetadataError('encrypted');
      const path = FILES.has(typeOf(entry)) ? safePath(nameOf(entry) || '') : '';
      if (!path) {
        skip(archive);
        continue;
      }
      const size = sizeOf(entry);
      total += size;
      if (count > MOST_FILES || total > MOST_UNPACKED) throw new MetadataError('too-large', 'archive');
      if (!size) {
        onFile(path, new Uint8Array());
        continue;
      }
      const data = read(archive, size);
      if (data <= 0) throw failure(errorIn(archive));
      onFile(path, new Uint8Array(lib.HEAPU8.slice(data, data + size)));
      free(data);
    }
    const message = errorIn(archive);
    if (message) throw failure(message);
    // A 7z that was cut short has no list of files left, and reads as an empty one.
    if (!count) throw new MetadataError('damaged', 'nothing in it');
  } finally {
    if (archive) close(archive);
    free(at);
  }
}
