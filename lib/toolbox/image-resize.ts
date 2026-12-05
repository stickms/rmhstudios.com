/** Sizes for the image tool: fit within a box, keep the shape, and read byte counts. */

export interface Size {
  width: number;
  height: number;
}

/** Scale `from` down to fit `maxWidth` x `maxHeight` (0 for no limit), keeping its shape. Never scales up. */
export function fitWithin(from: Size, maxWidth: number, maxHeight: number): Size {
  const limitW = maxWidth > 0 ? maxWidth : Number.POSITIVE_INFINITY;
  const limitH = maxHeight > 0 ? maxHeight : Number.POSITIVE_INFINITY;
  const scale = Math.min(1, limitW / from.width, limitH / from.height);
  return { width: Math.max(1, Math.round(from.width * scale)), height: Math.max(1, Math.round(from.height * scale)) };
}

export type ImageFormat = 'image/jpeg' | 'image/webp' | 'image/png';

export const FORMAT_EXTENSION: Record<ImageFormat, string> = { 'image/jpeg': 'jpg', 'image/webp': 'webp', 'image/png': 'png' };

/** `1.4 MB`, `812 KB`, `96 B`. */
export function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${Math.round(bytes / 1024)} KB`;
  return `${(bytes / 1024 / 1024).toFixed(1)} MB`;
}

/** The new file name: the old stem, the size when it changed, and the new extension. */
export function outputName(original: string, size: Size, format: ImageFormat): string {
  const stem = original.replace(/\.[^./\\]+$/, '') || 'image';
  return `${stem}-${size.width}x${size.height}.${FORMAT_EXTENSION[format]}`;
}
