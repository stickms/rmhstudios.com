/**
 * How the media downloader saves one item of a post: as it is, or changed on this device. Pure and client-safe, so the
 * toolbox suite tests what counts as a change.
 */
import { isFullCrop, type Crop } from '../convert/crop';
import { TARGETS, type TargetId } from '../convert/formats';
import type { ConvertSettings } from '../convert/settings';
import { compressTarget, sameFormatTarget } from '../convert/size-target';
import type { MediaItem } from './post';

/** Pictures, moving pictures and sound take different formats, so a post that mixes them has options for each. */
export type ItemGroup = 'image' | 'video' | 'audio';

export const groupOf = (item: MediaItem): ItemGroup => (item.kind === 'photo' ? 'image' : item.kind === 'audio' ? 'audio' : 'video');

export interface ItemOptions {
  /** The format to save in; null keeps the file's own. */
  target: TargetId | null;
  /** The size field as typed, in MB. Empty, or not a size, sets no limit. */
  maxMb: string;
  trim: { start: number | null; end: number | null };
  fastCut: boolean;
  crop: Crop | null;
  /** The item's own quality settings; null uses the ones kept on this device. */
  settings: ConvertSettings | null;
}

export const NEW_OPTIONS: ItemOptions = {
  target: null,
  maxMb: '',
  trim: { start: null, end: null },
  fastCut: false,
  crop: null,
  settings: null,
};

export function maxBytesOf(maxMb: string): number | null {
  const mb = Number(maxMb);
  return maxMb.trim() !== '' && mb > 0 && Number.isFinite(mb) ? Math.round(mb * 1e6) : null;
}

/** Whether a size can be asked for: not of a set of frames, one frame or an icon. */
export function takesSize(target: TargetId | null): boolean {
  return target === null || (TARGETS[target].output !== 'frames' && target !== 'frame' && target !== 'ico');
}

export interface ItemJob {
  target: TargetId;
  trim: { start: number | null; end: number | null };
  fastCut: boolean;
  crop: Crop | null;
  maxBytes: number | null;
  neverLarger: boolean;
}

/** What has to be done to `file` to save it as asked, or null when it is saved as it came. */
export function jobFor(group: ItemGroup, file: { name: string; size: number }, options: ItemOptions): ItemJob | null {
  const same = sameFormatTarget(group, file.name);
  const { trim, crop } = options;
  const converted = options.target !== null && options.target !== same;
  // A fast cut copies the file's own streams, so it has no size to choose.
  const maxBytes = takesSize(options.target) && !options.fastCut ? maxBytesOf(options.maxMb) : null;
  const cut = trim.start !== null || trim.end !== null;
  const fits = maxBytes === null || file.size <= maxBytes;
  if (!converted && !cut && isFullCrop(crop) && !options.settings && fits) return null;
  const target = converted ? options.target! : compressTarget(group, file.name);
  return { target, trim, fastCut: options.fastCut && target === same, crop, maxBytes, neverLarger: !converted };
}
