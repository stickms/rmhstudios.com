/**
 * The worlds a player keeps on their account (docs/cloud-saves.md). Every version names the one it was made from, so two
 * computers can never write over each other, and nothing is taken away before what replaces it is stored.
 */
import { createHash, randomUUID } from 'node:crypto';
import type { z } from 'zod';
import { CloudSaveRefusal } from '@/lib/cloud-saves/caller.server';
import type { CloudSave, CloudSaveVersion } from '@/lib/cloud-saves/cloud-saves.contract';
import { versionsToDrop } from '@/lib/cloud-saves/rules';
import { MAX_CLOUD_BYTES, MAX_CLOUD_SAVES, type writeCloudSaveQuery } from '@/lib/cloud-saves/schema';
import { db } from '@/lib/db.server';
import { getObject, putObject } from '@/lib/storage/s3.server';
import type { WorldGame } from '@/lib/worlds/games';
import { deleteSaves } from '@/lib/worlds/saves.server';

const VERSION = {
  rev: true,
  sha256: true,
  size: true,
  version: true,
  format: true,
  playedSeconds: true,
  device: true,
  createdAt: true,
} as const;
/** With its newest version. Versions only ever get higher numbers, so that is the one with the highest. */
const SAVE = {
  id: true,
  name: true,
  createdAt: true,
  versions: { orderBy: { rev: 'desc' }, take: 1, select: VERSION },
} as const;

type Row = Omit<CloudSaveVersion, 'savedAt'> & { createdAt: Date };

const showVersion = ({ createdAt, ...row }: Row): CloudSaveVersion => ({ ...row, savedAt: createdAt.toISOString() });

/** Null for one without a version, which no write leaves behind. */
function show(row: { id: string; name: string; createdAt: Date; versions: Row[] } | null): CloudSave | null {
  const head = row?.versions[0];
  return row && head
    ? { id: row.id, name: row.name, createdAt: row.createdAt.toISOString(), ...showVersion(head) }
    : null;
}

async function find(userId: string, id: string): Promise<CloudSave> {
  const save = show(await db.cloudSave.findFirst({ where: { id, userId }, select: SAVE }));
  if (!save) throw new CloudSaveRefusal('not_found');
  return save;
}

/** The last played first. */
export async function listCloudSaves(userId: string, game: WorldGame): Promise<CloudSave[]> {
  // bounded: MAX_CLOUD_SAVES per person and game
  const rows = await db.cloudSave.findMany({ where: { userId, game }, select: SAVE });
  return rows.flatMap((row) => show(row) ?? []).sort((a, b) => b.savedAt.localeCompare(a.savedAt));
}

export async function listVersions(userId: string, id: string): Promise<CloudSaveVersion[]> {
  await find(userId, id);
  // bounded: versionsToDrop leaves a save about 20 versions
  const rows = await db.cloudSaveVersion.findMany({ where: { saveId: id }, orderBy: { rev: 'desc' }, select: VERSION });
  return rows.map(showVersion);
}

/** The bytes of one version, of the newest without `rev`. */
export async function readCloudSave(userId: string, id: string, rev?: number) {
  const file = await db.cloudSaveVersion.findFirst({
    where: { saveId: id, save: { userId }, ...(rev === undefined ? {} : { rev }) },
    orderBy: { rev: 'desc' },
    select: { rev: true, sha256: true, storageKey: true },
  });
  if (!file) throw new CloudSaveRefusal('not_found');
  const object = await getObject(file.storageKey);
  if (!object) throw new Error(`[cloud-saves] the save ${file.storageKey} is gone from storage`);
  if (hash(object.body) !== file.sha256)
    throw new Error(`[cloud-saves] the save ${file.storageKey} is damaged in storage`);
  return { rev: file.rev, sha256: file.sha256, bytes: object.body };
}

const hash = (bytes: Buffer) => createHash('sha256').update(bytes).digest('hex');

/**
 * Stores a version made from version `base` and makes it the newest. Refused with what is there instead when that has
 * moved on. Sent twice because the answer was lost, it is stored once.
 */
export async function writeCloudSave(
  userId: string,
  id: string,
  input: z.infer<typeof writeCloudSaveQuery>,
  bytes: Buffer,
): Promise<CloudSave> {
  if (bytes.byteLength === 0 || hash(bytes) !== input.sha256) throw new CloudSaveRefusal('damaged');
  const row = await db.cloudSave.findUnique({ where: { id }, select: { ...SAVE, userId: true, game: true } });
  if (row && (row.userId !== userId || row.game !== input.game)) throw new CloudSaveRefusal('not_found');
  const now = show(row);
  if (now && now.sha256 === input.sha256) return now;
  // It was deleted on another computer. That one must not bring it back without its player knowing.
  if (!now && input.base > 0) throw new CloudSaveRefusal('not_found');
  if (now && input.format < now.format) throw new CloudSaveRefusal('newer_save', now);
  if (now && input.base !== now.rev) throw new CloudSaveRefusal('conflict', now);

  const { _sum } = await db.cloudSaveVersion.aggregate({ where: { save: { userId } }, _sum: { size: true } });
  if ((_sum.size ?? 0) + bytes.byteLength > MAX_CLOUD_BYTES) throw new CloudSaveRefusal('full');

  const storageKey = `cloud-saves/${userId}/${id}/${randomUUID()}`;
  await putObject(storageKey, bytes, 'application/octet-stream');
  try {
    const gone = await db.$transaction(async (tx) => {
      if (now) {
        // Locks the row and looks once more, so of two that write at the same time one is refused.
        const { count } = await tx.cloudSave.updateMany({
          where: { id, userId, rev: input.base },
          data: { rev: input.base + 1, name: input.name },
        });
        if (count === 0) throw new CloudSaveRefusal('conflict');
      } else {
        await tx.$executeRaw`SELECT pg_advisory_xact_lock(hashtextextended(${`cloud-saves:${userId}:${input.game}`}, 0))`;
        if ((await tx.cloudSave.count({ where: { userId, game: input.game } })) >= MAX_CLOUD_SAVES)
          throw new CloudSaveRefusal('full');
        const { count } = await tx.cloudSave.createMany({
          data: [{ id, userId, game: input.game, name: input.name, rev: 1 }],
          skipDuplicates: true,
        });
        if (count === 0) throw new CloudSaveRefusal('conflict');
      }
      await tx.cloudSaveVersion.create({
        data: {
          saveId: id,
          rev: input.base + 1,
          storageKey,
          sha256: input.sha256,
          size: bytes.byteLength,
          version: input.version,
          format: input.format,
          playedSeconds: Math.round(input.seconds),
          device: input.device ?? null,
        },
      });
      // bounded: versionsToDrop leaves a save about 20 versions
      const versions = await tx.cloudSaveVersion.findMany({
        where: { saveId: id },
        select: { id: true, createdAt: true, size: true, version: true, storageKey: true },
      });
      const old = versionsToDrop(versions, Date.now()).filter((version) => version.storageKey !== storageKey);
      if (old.length) await tx.cloudSaveVersion.deleteMany({ where: { id: { in: old.map((version) => version.id) } } });
      return old.map((version) => version.storageKey);
    });
    await deleteSaves(gone);
  } catch (error) {
    await deleteSaves([storageKey]);
    // What the other one wrote is there by now.
    if (error instanceof CloudSaveRefusal && error.code === 'conflict')
      throw new CloudSaveRefusal('conflict', await find(userId, id));
    throw error;
  }
  return find(userId, id);
}

export async function deleteCloudSave(userId: string, id: string): Promise<void> {
  const keys = await keysOf({ saveId: id, save: { userId } });
  const { count } = await db.cloudSave.deleteMany({ where: { id, userId } });
  if (count === 0) throw new CloudSaveRefusal('not_found');
  await deleteSaves(keys);
}

async function keysOf(where: object): Promise<string[]> {
  // bounded: about 20 versions in each of MAX_CLOUD_SAVES saves per game
  const rows: unknown = await db.cloudSaveVersion.findMany({ where, select: { storageKey: true } });
  // The erasure tests record what is asked of the database and answer no rows.
  return Array.isArray(rows) ? rows.map((row: { storageKey: string }) => row.storageKey) : [];
}

/** For account deletion: the stored files, read before their rows go. */
export const cloudSaveKeysOf = (userId: string) => keysOf({ save: { userId } });
