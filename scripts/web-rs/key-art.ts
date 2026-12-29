/**
 * A title's key art as the games page's stage asks for it: the common stem of its variants, their widths, and the hue
 * the stage is lit in, read from the picture itself.
 */
import { join } from 'node:path';
import sharp from 'sharp';
import { IMAGE_VARIANTS, variantUrl } from '@/lib/images/variants.gen';

/** The hue (OKLCH degrees) of the picture's colour, each pixel counting as much as it is coloured. */
async function hueOf(file: string): Promise<number> {
  const pixels = await sharp(file).resize(48, 48).removeAlpha().toColourspace('srgb').raw().toBuffer();
  const linear = (v: number) => (v / 255 <= 0.04045 ? v / 255 / 12.92 : ((v / 255 + 0.055) / 1.055) ** 2.4);
  let a = 0;
  let b = 0;
  for (let i = 0; i < pixels.length; i += 3) {
    const [r, g, bl] = [linear(pixels[i]), linear(pixels[i + 1]), linear(pixels[i + 2])];
    const l = Math.cbrt(0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * bl);
    const m = Math.cbrt(0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * bl);
    const s = Math.cbrt(0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * bl);
    const x = 1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s;
    const y = 0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s;
    const chroma = Math.hypot(x, y);
    a += x * chroma;
    b += y * chroma;
  }
  return (Math.round((Math.atan2(b, a) * 180) / Math.PI) + 360) % 360;
}

export async function keyArt(src: string | null, otherwise: number) {
  const entry = src ? IMAGE_VARIANTS[src] : undefined;
  if (!src || !entry) return { art: '', widths: '', hue: otherwise };
  const first = entry.widths[0];
  return {
    art: variantUrl(src, first)!.replace(`-${first}.webp`, ''),
    widths: entry.widths.join(),
    hue: await hueOf(join('public', src)),
  };
}
