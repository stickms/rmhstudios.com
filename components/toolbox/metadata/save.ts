import { readJson, writeJson } from '@/lib/core/persist';
import { blobSource, partsToBlob } from '@/lib/toolbox/metadata/bytes';
import { editOf, type Draft, type Loaded } from '@/lib/toolbox/metadata/session';
import type { Format } from '@/lib/toolbox/metadata/formats';
import { DEFAULT_WRITE_OPTIONS, MetadataError, type Family, type MetadataFailure, type WriteOptions } from '@/lib/toolbox/metadata/types';
import type { Picked } from './intake';

/** A file in the editor: what was read from it, and where it came from. */
export interface OpenFile extends Loaded, Omit<Picked, 'file' | 'folder'> {
  blob: File;
  format: Format;
}

export type SaveAs = 'zip' | 'separate' | 'original';
export const COVER_LIMITS = [0, 3000, 1400, 1000, 600] as const;

export interface EditorSettings extends WriteOptions {
  saveAs: SaveAs;
  coverLimit: number;
  /** The last pattern file names were made with, for each kind of file. */
  names: Partial<Record<Family, string>>;
}

const KEY = 'rmh-filetools-metadata';
const DEFAULTS: EditorSettings = { ...DEFAULT_WRITE_OPTIONS, saveAs: 'zip', coverLimit: 0, names: {} };
const oneOf = <T,>(value: unknown, allowed: readonly T[], fallback: T): T => (allowed.includes(value as T) ? (value as T) : fallback);

export function loadSettings(): EditorSettings {
  return readJson<EditorSettings>(KEY, DEFAULTS, {
    validate: (raw) => {
      if (!raw || typeof raw !== 'object') return undefined;
      const r = raw as Record<string, unknown>;
      const names = r.names && typeof r.names === 'object' ? Object.fromEntries(Object.entries(r.names).filter(([, v]) => typeof v === 'string')) : {};
      return {
        id3: oneOf(r.id3, ['keep', '2.3', '2.4'] as const, DEFAULTS.id3),
        id3v1: oneOf(r.id3v1, ['keep', 'always', 'never'] as const, DEFAULTS.id3v1),
        saveAs: oneOf(r.saveAs, ['zip', 'separate', 'original'] as const, DEFAULTS.saveAs),
        coverLimit: oneOf(r.coverLimit, COVER_LIMITS as readonly number[], DEFAULTS.coverLimit),
        names,
      };
    },
  });
}
export const storeSettings = (s: EditorSettings): void => void writeJson(KEY, s);

/** The file with its draft written into it. It is read back once, so a result that does not open is never handed over. */
export async function buildFile(file: OpenFile, draft: Draft, options: WriteOptions): Promise<Blob> {
  const edit = editOf(file, draft);
  if (!edit) return file.blob;
  const source = blobSource(file.blob);
  const type = file.blob.type || file.format.mime;
  const blob = partsToBlob(file.blob, await file.format.engine.write(source, edit, options), type);
  await file.format.engine.read(blobSource(blob));
  return blob;
}

export type Failure = MetadataFailure | 'unknown' | 'denied' | 'nothing';
export const failureOf = (e: unknown): Failure => (e instanceof MetadataError ? e.reason : 'unknown');
