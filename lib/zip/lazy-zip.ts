/**
 * A small zip reader over `fflate` that inflates one entry at a time.
 *
 * The central directory is read once to list the entries; `read` then inflates only the
 * entry asked for, so opening a large archive (an EPUB) costs no more than its directory.
 * `fflate` allocates the output buffer from the size the entry DECLARES and never grows it,
 * so an entry that inflates past its declared size fails instead of expanding; `read` also
 * refuses a declared size over the caller's limit before inflating anything.
 * Isomorphic (browser and Node): `fflate` has no Node-only imports.
 */
import { strFromU8, unzipSync } from 'fflate';

export class ZipEntryTooLargeError extends Error {
  constructor(public readonly entry: string) {
    super(`Zip entry "${entry}" exceeds the allowed size`);
    this.name = 'ZipEntryTooLargeError';
  }
}

export interface LazyZip {
  /** File entries (directories are left out), in archive order. */
  readonly names: readonly string[];
  has(name: string): boolean;
  /** The entry's bytes, or null when absent. Throws `ZipEntryTooLargeError` past `maxBytes`. */
  read(name: string, maxBytes?: number): Uint8Array | null;
  /** The entry decoded as UTF-8, or null when absent. */
  readText(name: string, maxBytes?: number): string | null;
}

/** Throws when `data` is not a readable zip archive. */
export function openLazyZip(data: ArrayBuffer | Uint8Array): LazyZip {
  const bytes = data instanceof Uint8Array ? data : new Uint8Array(data);
  const sizes = new Map<string, number>();
  unzipSync(bytes, {
    filter: (f) => {
      if (!f.name.endsWith('/')) sizes.set(f.name, f.originalSize);
      return false;
    },
  });
  const names = [...sizes.keys()];

  const read = (name: string, maxBytes = Infinity): Uint8Array | null => {
    const declared = sizes.get(name);
    if (declared === undefined) return null;
    if (declared > maxBytes) throw new ZipEntryTooLargeError(name);
    const out = unzipSync(bytes, { filter: (f) => f.name === name })[name];
    return out ?? null;
  };

  return {
    names,
    has: (name) => sizes.has(name),
    read,
    readText: (name, maxBytes) => {
      const b = read(name, maxBytes);
      return b ? strFromU8(b) : null;
    },
  };
}
