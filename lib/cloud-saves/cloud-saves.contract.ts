/** The cloud-save API as a game on the player's own machine uses it. docs/cloud-saves.md says the same in words. */
import type { z } from 'zod';
import type { cloudSavesQuery } from '@/lib/cloud-saves/schema';
import { endpoint } from '@/lib/contract/endpoint';

/** One version of a save, without its bytes. */
export interface CloudSaveVersion {
  rev: number;
  sha256: string;
  size: number;
  /** Of the game that wrote it, and of its save format. */
  version: string;
  format: number;
  playedSeconds: number;
  /** The computer it was written on, as its player calls it. */
  device: string | null;
  savedAt: string;
}

/** A save with its newest version. */
export interface CloudSave extends CloudSaveVersion {
  id: string;
  name: string;
  /** When the account got it first. */
  createdAt: string;
}

export type CloudSaveErrorCode = 'sign_in' | 'not_found' | 'conflict' | 'newer_save' | 'full' | 'damaged' | 'bad_input';

export const cloudSavesApi = endpoint<{
  query: z.infer<typeof cloudSavesQuery>;
  res: { saves: CloudSave[] };
}>()({ method: 'GET', path: '/api/cloud-saves' });
export const deleteCloudSaveApi = endpoint<{ res: { ok: true } }>()({
  method: 'DELETE',
  path: '/api/cloud-saves/$id',
});
export const cloudSaveVersionsApi = endpoint<{ res: { versions: CloudSaveVersion[] } }>()({
  method: 'GET',
  path: '/api/cloud-saves/$id/versions',
});
