/**
 * Games that are downloaded and not played in the browser (`downloads` in the catalog): what their buttons say and lead
 * to. The address answers with the newest file itself (`downloads.server.ts`), so a press starts the download and the
 * reader stays where they are.
 */
import type { System } from '@/lib/catalog/types';

export { SYSTEMS, type System } from '@/lib/catalog/types';

/** As their makers write them. */
export const SYSTEM_NAMES: Record<System, string> = { windows: 'Windows', mac: 'macOS', linux: 'Linux' };

/** Without a system it is the one the browser says it runs on. */
export function downloadPath(id: string, system?: System): string {
  return `/api/games/${id}/download${system ? `?system=${system}` : ''}`;
}

/** The system a browser says it runs on, or null for one no game of ours is made for: a phone, a tablet, a robot. */
export function systemOf(userAgent: string): System | null {
  if (/android|iphone|ipad|ipod|mobile|CrOS/i.test(userAgent)) return null;
  if (/windows nt/i.test(userAgent)) return 'windows';
  if (/macintosh|mac os x/i.test(userAgent)) return 'mac';
  return /linux/i.test(userAgent) ? 'linux' : null;
}

/**
 * The file a person wants among those of a release: what they open, before the archives a game updates itself from.
 * `Game-1.2.3.dmg` is that, and `Game-v1.2.3-macos.zip` is what older releases had.
 */
const WANTED: Record<System, readonly RegExp[]> = {
  windows: [/-\d[\d.]*\.exe$/, /windows\.exe$/, /windows\.zip$/],
  mac: [/\.dmg$/, /macos\.zip$/],
  linux: [/-\d[\d.]*\.tar\.gz$/, /linux\.tar\.gz$/],
};

export function pickFile<F extends { name: string }>(files: readonly F[], system: System): F | null {
  for (const wanted of WANTED[system]) {
    const file = files.find((f) => wanted.test(f.name));
    if (file) return file;
  }
  return null;
}
