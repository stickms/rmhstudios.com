/**
 * Share links for a set of bingo cards. The whole setup, word list included, is deflated into the part of the address
 * after `#`, which a browser never sends to a server: a link works for anyone and nothing is stored.
 */

import { deflateSync, inflateSync, strFromU8, strToU8 } from 'fflate';
import { parseSetup, type BingoSetup } from '@/lib/toolbox/bingo';

/** Longer than any list the tool accepts packs to; anything longer did not come from here. */
const MAX_PACKED = 60_000;
/** A real setup is at most about 40,000 characters. The buffer stops a hostile link from inflating without end. */
const MAX_UNPACKED = 256 * 1024;

export function packSetup(setup: BingoSetup): string {
  let binary = '';
  for (const byte of deflateSync(strToU8(JSON.stringify(setup)), { level: 9 })) binary += String.fromCharCode(byte);
  return btoa(binary).replaceAll('+', '-').replaceAll('/', '_').replace(/=+$/, '');
}

/** The setup in a packed string, or null when it is not one. */
export function unpackSetup(packed: string): BingoSetup | null {
  if (!packed || packed.length > MAX_PACKED || !/^[A-Za-z0-9_-]+$/.test(packed)) return null;
  try {
    const bytes = Uint8Array.from(atob(packed.replaceAll('-', '+').replaceAll('_', '/')), (c) => c.charCodeAt(0));
    const json: unknown = JSON.parse(strFromU8(inflateSync(bytes, { out: new Uint8Array(MAX_UNPACKED) })));
    return typeof json === 'object' && json !== null && !Array.isArray(json) ? parseSetup(json) : null;
  } catch {
    return null;
  }
}
