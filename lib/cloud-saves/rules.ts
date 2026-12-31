/** Which versions of a cloud save stay. */
import { savesToDrop } from '@/lib/worlds/rules';

/** The last save of so many versions of the game stays, however much is played after an update. */
const GAME_VERSIONS = 3;

/**
 * As for hosted worlds: the newest, and the older ones ever further apart. Besides, the last one that each of the latest
 * versions of the game wrote, so that a save an update has spoiled can be taken back.
 */
export function versionsToDrop<S extends { createdAt: Date; size: number; version: string }>(
  versions: readonly S[],
  now: number,
): S[] {
  const lastOf = new Map<string, S>();
  const newestFirst = [...versions].sort((a, b) => b.createdAt.getTime() - a.createdAt.getTime());
  for (const save of newestFirst) if (!lastOf.has(save.version)) lastOf.set(save.version, save);
  const pinned = new Set([...lastOf.values()].slice(0, GAME_VERSIONS));
  return savesToDrop(versions, now).filter((save) => !pinned.has(save));
}
