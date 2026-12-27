import { imageSize, sniffImage } from '@/lib/toolbox/metadata/bytes';
import { FRONT_COVER, type Picture } from '@/lib/toolbox/metadata/types';

/**
 * A chosen picture made ready to be a cover. A JPEG or PNG within the limit goes in byte for byte; anything else is
 * redrawn as a JPEG, because players and readers know those two and few others.
 */

export interface CoverOptions {
  /** The longest side in pixels, or 0 for no limit. */
  limit: number;
  square?: boolean;
}

const QUALITY = 0.92;

export async function coverFrom(file: Blob, { limit, square = false }: CoverOptions): Promise<Picture> {
  const data = new Uint8Array(await file.arrayBuffer());
  const mime = sniffImage(data);
  const size = imageSize(data);
  const fits = size && (!limit || Math.max(size.width, size.height) <= limit) && (!square || size.width === size.height);
  if ((mime === 'image/jpeg' || mime === 'image/png') && fits) return { type: FRONT_COVER, mime, data, description: '' };

  const bitmap = await createImageBitmap(file);
  try {
    const side = Math.min(bitmap.width, bitmap.height);
    const [w, h] = square ? [side, side] : [bitmap.width, bitmap.height];
    const scale = limit ? Math.min(1, limit / Math.max(w, h)) : 1;
    const canvas = document.createElement('canvas');
    canvas.width = Math.max(1, Math.round(w * scale));
    canvas.height = Math.max(1, Math.round(h * scale));
    const ctx = canvas.getContext('2d')!;
    // A JPEG has no transparency, and what was clear would otherwise be black.
    ctx.fillStyle = 'white';
    ctx.fillRect(0, 0, canvas.width, canvas.height);
    ctx.imageSmoothingQuality = 'high';
    ctx.drawImage(bitmap, (bitmap.width - w) / 2, (bitmap.height - h) / 2, w, h, 0, 0, canvas.width, canvas.height);
    const blob = await new Promise<Blob>((resolve, reject) => canvas.toBlob((b) => (b ? resolve(b) : reject(new Error('jpeg'))), 'image/jpeg', QUALITY));
    return { type: FRONT_COVER, mime: 'image/jpeg', data: new Uint8Array(await blob.arrayBuffer()), description: '' };
  } finally {
    bitmap.close();
  }
}

/** The name music folders use for their cover. */
export const isCoverName = (name: string): boolean => /^(cover|folder|front|album ?art(work)?(small)?|artwork)\.(jpe?g|png|webp)$/i.test(name);

export const pictureBlob = (p: Pick<Picture, 'data' | 'mime'>): Blob => new Blob([p.data as BlobPart], { type: p.mime });
export const pictureName = (p: Pick<Picture, 'mime'>, stem = 'cover'): string => `${stem}.${p.mime === 'image/png' ? 'png' : p.mime === 'image/webp' ? 'webp' : p.mime === 'image/gif' ? 'gif' : 'jpg'}`;
