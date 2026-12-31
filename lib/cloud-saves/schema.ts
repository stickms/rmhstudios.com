/** What the cloud-save endpoints take in (docs/cloud-saves.md). */
import { z } from 'zod';
import { oneLine, worldGame } from '@/lib/worlds/schema';

/** Nobody who plays gets near these (a late world is about 20 KB). They keep one account from filling the storage. */
export const MAX_CLOUD_SAVES = 1000;
export const MAX_CLOUD_BYTES = 1024 ** 3;

export const cloudSavesQuery = z.object({ game: worldGame });
/** Made by the game: 128 random bits or more, so that nobody can take the id of somebody else's save before them. */
export const cloudSaveId = z.string().regex(/^[0-9a-f]{32}$/);
export const readCloudSaveQuery = z.object({ rev: z.coerce.number().int().min(1).optional() });
export const writeCloudSaveQuery = z.object({
  game: worldGame,
  name: oneLine(60),
  /** The version this one was made from. 0: there is none on the account yet. */
  base: z.coerce.number().int().min(0).max(2_000_000_000),
  sha256: z.string().regex(/^[0-9a-f]{64}$/),
  version: z.string().min(1).max(32),
  format: z.coerce.number().int().min(0).max(1_000_000),
  seconds: z.coerce.number().min(0).max(2_000_000_000),
  device: oneLine(40).optional(),
});
