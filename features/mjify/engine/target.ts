/** Marlon Jack and his weight map, and the target a solve actually uses. */
import marlonUrl from '../assets/marlonjack-128.png?url';
import weightsUrl from '../assets/weights-128.png?url';
import { applyCrop, loadImageUrl } from './image';
import type { GenerationSettings, ResolvedTarget, RgbImage } from './types';

let defaultTarget: Promise<{ image: RgbImage; weights: RgbImage }> | null = null;

/** Marlon Jack (128x128) and his weight map (the red channel is the weight). Cached; a failure is not. */
export function loadDefaultTarget(): Promise<{ image: RgbImage; weights: RgbImage }> {
  if (!defaultTarget) {
    const attempt = Promise.all([loadImageUrl(marlonUrl), loadImageUrl(weightsUrl)]).then(([image, weights]) => ({
      image,
      weights,
    }));
    defaultTarget = attempt;
    attempt.catch(() => {
      if (defaultTarget === attempt) defaultTarget = null;
    });
  }
  return defaultTarget;
}

/** Crop and resample the target (and, for Marlon Jack, his weights with the same crop); a custom target is uniform. */
export async function resolveTarget(
  settings: Pick<GenerationSettings, 'side' | 'targetCrop' | 'customTarget'>,
): Promise<ResolvedTarget> {
  const { side, targetCrop, customTarget } = settings;
  const cells = side * side;
  if (customTarget) {
    return { target: applyCrop(customTarget, targetCrop, side), weights: new Uint8Array(cells).fill(255) };
  }
  const { image, weights: weightImage } = await loadDefaultTarget();
  const target = applyCrop(image, targetCrop, side);
  const rgb = applyCrop(weightImage, targetCrop, side);
  const weights = new Uint8Array(cells);
  for (let i = 0; i < cells; i++) weights[i] = rgb[i * 3]!;
  return { target, weights };
}

/** The uncropped target the dialog shows. */
export async function targetPreviewImage(settings: Pick<GenerationSettings, 'customTarget'>): Promise<RgbImage> {
  return settings.customTarget ?? (await loadDefaultTarget()).image;
}
