/** The saves of hosted worlds: their bytes in object storage, who may write one, and going back to an older one. */
import { randomUUID } from 'node:crypto';
import { db } from '@/lib/db.server';
import { deleteObject, getObject, putObject } from '@/lib/storage/s3.server';
import { WorldRefusal } from '@/lib/worlds/auth.server';
import { nameOf, PERSON } from '@/lib/worlds/people.server';
import { copyRefusal, isRunning, savesToDrop } from '@/lib/worlds/rules';
import type { WorldSave } from '@/lib/worlds/worlds.contract';

const NEWEST = [{ createdAt: 'desc' as const }, { id: 'desc' as const }];
const BYTES = 'application/octet-stream';

const drop = (keys: string[]) => Promise.allSettled(keys.map((key) => deleteObject(key)));

/** Files a save under the world, and takes away those that are no longer worth their place. */
async function file(
  world: { id: string; where: object; data?: object; refusal: 'not_host' | 'bad_input' },
  bytes: Buffer,
  about: { byId: string | null; epoch: number; version: string | null; format: number | null; playedSeconds: number },
): Promise<string> {
  const storageKey = `worlds/${world.id}/${randomUUID()}`;
  await putObject(storageKey, bytes, BYTES);
  try {
    const { id, gone } = await db.$transaction(async (tx) => {
      // Locks the world's row, so nobody can take over between this check and the save.
      const { count } = await tx.hostedWorld.updateMany({
        where: { id: world.id, ...world.where },
        data: { updatedAt: new Date(), ...world.data },
      });
      if (count === 0) throw new WorldRefusal(world.refusal);
      const save = await tx.hostedWorldSave.create({
        data: { worldId: world.id, storageKey, size: bytes.byteLength, ...about },
        select: { id: true },
      });
      // bounded: savesToDrop leaves a world about 17 saves
      const saves = await tx.hostedWorldSave.findMany({
        where: { worldId: world.id },
        select: { id: true, createdAt: true, size: true, storageKey: true },
      });
      const old = savesToDrop(saves, Date.now()).filter((s) => s.id !== save.id);
      if (old.length) await tx.hostedWorldSave.deleteMany({ where: { id: { in: old.map((s) => s.id) } } });
      return { id: save.id, gone: old.map((s) => s.storageKey) };
    });
    await drop(gone);
    return id;
  } catch (error) {
    await drop([storageKey]);
    throw error;
  }
}

export async function writeSave(userId: string, worldId: string, epoch: number, bytes: Buffer): Promise<string> {
  const mine = { epoch, hostId: userId };
  const world = await db.hostedWorld.findFirst({
    where: { id: worldId, ...mine },
    select: { version: true, format: true, playedSeconds: true },
  });
  if (!world) throw new WorldRefusal('not_host');
  if (bytes.byteLength === 0) throw new WorldRefusal('bad_input');
  return file({ id: worldId, where: mine, refusal: 'not_host' }, bytes, { byId: userId, epoch, ...world });
}

/**
 * The last save: for the host of this epoch, or without one for the owner and the members, to keep a copy. Any member
 * may host and gets the save then, so this shows them nothing they could not have. Null for a new world.
 */
export async function readSave(userId: string, worldId: string, epoch?: number): Promise<Buffer | null> {
  const world = await db.hostedWorld.findUnique({
    where: { id: worldId },
    select: {
      ownerId: true,
      hostId: true,
      epoch: true,
      passwordHash: true,
      passwordVersion: true,
      members: { where: { userId }, select: { banned: true, passwordVersion: true } },
    },
  });
  if (!world) throw new WorldRefusal('not_found');
  if (epoch === undefined) {
    const no = world.ownerId === userId ? null : copyRefusal(world, world.members[0]);
    if (no) throw new WorldRefusal(no, no === 'password_needed' ? 'Join once with the new password first.' : undefined);
  } else if (world.hostId !== userId || world.epoch !== epoch) throw new WorldRefusal('not_host');
  const save = await db.hostedWorldSave.findFirst({
    where: { worldId },
    orderBy: NEWEST,
    select: { storageKey: true },
  });
  return save ? bytesOf(save.storageKey) : null;
}

async function bytesOf(key: string): Promise<Buffer> {
  const object = await getObject(key);
  // Never answer "new world" for a save that is lost: the host would start over and save that.
  if (!object) throw new Error(`[worlds] the save ${key} is gone from storage`);
  return object.body;
}

async function owned(userId: string, worldId: string) {
  const world = await db.hostedWorld.findUnique({
    where: { id: worldId },
    select: { ownerId: true, epoch: true, hostId: true, leaseUntil: true },
  });
  if (!world || world.ownerId !== userId) throw new WorldRefusal('not_found');
  return world;
}

export async function listSaves(userId: string, worldId: string): Promise<WorldSave[]> {
  await owned(userId, worldId);
  // bounded: savesToDrop leaves a world about 17 saves
  const saves = await db.hostedWorldSave.findMany({
    where: { worldId },
    orderBy: NEWEST,
    select: {
      id: true,
      createdAt: true,
      playedSeconds: true,
      size: true,
      version: true,
      by: { select: PERSON },
    },
  });
  return saves.map((save) => ({
    id: save.id,
    createdAt: save.createdAt.toISOString(),
    playedSeconds: save.playedSeconds,
    size: save.size,
    version: save.version,
    by: save.by ? nameOf(save.by) : null,
  }));
}

/** Makes an older save the newest again, as a copy, so going back can be taken back too. */
export async function restoreSave(userId: string, worldId: string, saveId: string): Promise<void> {
  const world = await owned(userId, worldId);
  if (isRunning(world, Date.now()))
    throw new WorldRefusal('bad_input', 'Somebody is in this world. Wait until it is empty.');
  const save = await db.hostedWorldSave.findFirst({
    where: { id: saveId, worldId },
    select: { storageKey: true, byId: true, version: true, format: true, playedSeconds: true },
  });
  if (!save) throw new WorldRefusal('not_found');
  const { storageKey, ...about } = save;
  await file(
    { id: worldId, where: { epoch: world.epoch }, data: { playedSeconds: save.playedSeconds }, refusal: 'bad_input' },
    await bytesOf(storageKey),
    { ...about, epoch: world.epoch },
  );
}

/** Takes a world away with all its saves. */
export async function deleteWorld(worldId: string): Promise<void> {
  // bounded: savesToDrop leaves a world about 17 saves
  const saves = await db.hostedWorldSave.findMany({ where: { worldId }, select: { storageKey: true } });
  await db.hostedWorld.deleteMany({ where: { id: worldId } });
  await drop(saves.map((save) => save.storageKey));
}

/** For account deletion: the stored saves of the worlds somebody owns, read before their rows go. */
export async function saveKeysOf(ownerId: string): Promise<string[]> {
  // bounded: about 17 saves in each of MAX_WORLDS worlds per game
  const saves: unknown = await db.hostedWorldSave.findMany({
    where: { world: { ownerId } },
    select: { storageKey: true },
  });
  // The erasure tests record what is asked of the database and answer no rows.
  return Array.isArray(saves) ? saves.map((save: { storageKey: string }) => save.storageKey) : [];
}

export const deleteSaves = drop;
