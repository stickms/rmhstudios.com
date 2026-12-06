import { FallbackError } from './mount';

/**
 * Loads and decodes a picture for a texture or for sampling. Same-origin (or CORS-enabled) URLs only: a tainted
 * picture cannot be uploaded to WebGL. A failure is a quiet fallback, not a crash.
 */
export async function loadImage(src: string): Promise<HTMLImageElement> {
  const img = new Image();
  img.decoding = 'async';
  img.crossOrigin = 'anonymous';
  img.src = src;
  try {
    await img.decode();
  } catch {
    throw new FallbackError(`Picture failed to load: ${src}`);
  }
  if (!img.naturalWidth || !img.naturalHeight) throw new FallbackError(`Picture has no size: ${src}`);
  return img;
}
