/**
 * Pictures through the browser's own decoders and canvas: no download, and the browser's encoders are fast. A picture
 * the browser cannot open (TIFF outside Safari, say) is decoded by ffmpeg to PNG first. Writing a picture through the
 * canvas drops its metadata (camera, place), which the tool says.
 */
import { encodeBmp, encodeIco, hexToRgb, targetSize, type Size } from '@/lib/toolbox/convert/image-encode';
import { cropPixels, isFullCrop, type Crop } from '@/lib/toolbox/convert/crop';
import { buildDecodePlan } from '@/lib/toolbox/convert/ffmpeg-args';
import { TARGETS, extensionOf, type TargetId } from '@/lib/toolbox/convert/formats';
import type { ImageSettings } from '@/lib/toolbox/convert/settings';
import { FfmpegError, runPlan, type LoadProgress } from './ffmpeg-engine';

export class CanvasError extends Error {
  constructor(readonly reason: 'unreadable' | 'encode-unsupported' | 'too-small' | 'too-large') {
    super(reason);
  }
}

/** Decode with the browser, through an <img> for SVG (createImageBitmap does not take SVG everywhere). */
async function browserDecode(file: Blob, isSvg: boolean): Promise<ImageBitmap | HTMLImageElement> {
  if (!isSvg) return createImageBitmap(file, { imageOrientation: 'from-image' });
  const url = URL.createObjectURL(file);
  try {
    const img = new Image();
    img.src = url;
    await img.decode();
    // An SVG without a size draws at 300 × 150; give it a usable one.
    if (!img.naturalWidth) {
      img.width = 1024;
      img.height = 1024;
    }
    return img;
  } finally {
    URL.revokeObjectURL(url);
  }
}

export interface Picture {
  source: ImageBitmap | HTMLImageElement;
  size: Size;
}

const NOT_THE_FILE: ReadonlySet<FfmpegError['reason']> = new Set(['load-failed', 'outdated', 'start-failed', 'cancelled']);

/** The picture in `file`, decoded by the browser or, failing that, by ffmpeg. */
export async function decodePicture(file: File, onLoadProgress?: (p: LoadProgress) => void): Promise<Picture> {
  const ext = extensionOf(file.name);
  let picture: Picture;
  try {
    picture = await decodeAny(file, ext, onLoadProgress);
  } catch (err) {
    // A converter that could not download or start, or a cancel, is not a damaged file.
    if (err instanceof FfmpegError && NOT_THE_FILE.has(err.reason)) throw err;
    throw new CanvasError('unreadable');
  }
  // A picture past the largest canvas any browser paints (a crafted 100,000 × 100,000 PNG, say) is refused before it
  // is drawn, rather than left to exhaust the tab's memory.
  if (picture.size.width * picture.size.height > MAX_PIXELS) {
    if ('close' in picture.source) picture.source.close();
    throw new CanvasError('too-large');
  }
  return picture;
}

/** The most pixels a picture may have: Chromium's and Firefox's largest canvas. */
const MAX_PIXELS = 268_435_456;

async function decodeAny(file: File, ext: string, onLoadProgress?: (p: LoadProgress) => void): Promise<Picture> {
  try {
    const source = await browserDecode(file, ext === 'svg' || file.type === 'image/svg+xml');
    const size = 'naturalWidth' in source ? { width: source.naturalWidth || source.width, height: source.naturalHeight || source.height } : { width: source.width, height: source.height };
    if (size.width > 0 && size.height > 0) return { source, size };
  } catch {
    /* fall through to ffmpeg */
  }
  const { files } = await runPlan(buildDecodePlan(ext), [file], { onLoadProgress });
  const png = new Blob([files[0]!.data as BlobPart], { type: 'image/png' });
  const source = await createImageBitmap(png);
  return { source, size: { width: source.width, height: source.height } };
}

/**
 * The part of `picture` inside `crop`, as a picture of its own. The whole picture is drawn first at the size the canvas
 * allows (an SVG draws at its given size that way, and a picture past Safari's canvas is scaled to fit), then cut.
 */
export async function cropPicture(picture: Picture, crop: Crop | null | undefined): Promise<Picture> {
  if (isFullCrop(crop)) return picture;
  const full = draw(picture, picture.size, null);
  const r = cropPixels(crop!, full.width, full.height);
  const source = await createImageBitmap(full, r.x, r.y, r.width, r.height);
  if ('close' in picture.source) picture.source.close();
  return { source, size: { width: r.width, height: r.height } };
}

/**
 * The largest canvas, in pixels, the browser will paint. Safari stops at 16,777,216 (4096 × 4096) and then hands back
 * no file at all, which would read as "cannot write this format"; Chromium and Firefox go to 268,435,456. A 48 MP
 * phone photo is over Safari's limit, so the picture is scaled down to fit rather than failing.
 */
function canvasLimit(): number {
  const ua = typeof navigator === 'undefined' ? '' : navigator.userAgent;
  const safari = /AppleWebKit/.test(ua) && !/Chrome|Chromium|CriOS|Android|Edg/.test(ua);
  return safari || /iPhone|iPad|iPod/.test(ua) ? 16_777_216 : MAX_PIXELS;
}

/** `size`, scaled down in proportion so its area fits the browser's canvas (see {@link canvasLimit}). */
export function fitCanvas(size: Size, limit = canvasLimit()): Size {
  const area = size.width * size.height;
  if (area <= limit) return size;
  const k = Math.sqrt(limit / area);
  return { width: Math.max(1, Math.floor(size.width * k)), height: Math.max(1, Math.floor(size.height * k)) };
}

function draw(picture: Picture, wanted: Size, background: string | null): HTMLCanvasElement {
  const size = fitCanvas(wanted);
  const canvas = document.createElement('canvas');
  canvas.width = size.width;
  canvas.height = size.height;
  const ctx = canvas.getContext('2d');
  if (!ctx) throw new CanvasError('encode-unsupported');
  if (background) {
    ctx.fillStyle = background;
    ctx.fillRect(0, 0, size.width, size.height);
  }
  ctx.imageSmoothingQuality = 'high';
  ctx.drawImage(picture.source, 0, 0, size.width, size.height);
  return canvas;
}

function toBlob(canvas: HTMLCanvasElement, mime: string, quality?: number): Promise<Blob> {
  return new Promise((resolve, reject) => {
    canvas.toBlob(
      (blob) => {
        // No file at all means the canvas was too big for the browser's memory. A browser that cannot write a format
        // hands back a PNG instead; say so rather than mislabel the file.
        if (!blob) reject(new CanvasError('too-large'));
        else if (blob.type !== mime) reject(new CanvasError('encode-unsupported'));
        else resolve(blob);
      },
      mime,
      quality,
    );
  });
}

const encodeCache = new Map<string, Promise<boolean>>();

/** Whether this browser's canvas can write `mime` (AVIF and WebP are not everywhere). */
export function canEncode(mime: string): Promise<boolean> {
  let known = encodeCache.get(mime);
  if (!known) {
    const canvas = document.createElement('canvas');
    canvas.width = canvas.height = 2;
    known = toBlob(canvas, mime).then(
      () => true,
      () => false,
    );
    encodeCache.set(mime, known);
  }
  return known;
}

/** `picture` written as `target` at `size`. */
export async function encodePicture(picture: Picture, target: TargetId, settings: ImageSettings, size: Size, quality = settings.quality): Promise<Blob> {
  const opaque = target === 'jpg' || target === 'bmp';
  switch (target) {
    case 'bmp': {
      const canvas = draw(picture, size, null);
      const data = canvas.getContext('2d')!.getImageData(0, 0, canvas.width, canvas.height).data;
      return new Blob([encodeBmp(data, canvas.width, canvas.height, hexToRgb(settings.background)) as BlobPart], { type: 'image/bmp' });
    }
    case 'ico': {
      const images = [];
      for (const side of settings.icoSizes) {
        // Square: the picture fitted inside, centred, on transparency.
        const canvas = document.createElement('canvas');
        canvas.width = canvas.height = side;
        const ctx = canvas.getContext('2d')!;
        const k = Math.min(side / picture.size.width, side / picture.size.height);
        const w = Math.max(1, Math.round(picture.size.width * k));
        const h = Math.max(1, Math.round(picture.size.height * k));
        ctx.imageSmoothingQuality = 'high';
        ctx.drawImage(picture.source, Math.floor((side - w) / 2), Math.floor((side - h) / 2), w, h);
        const png = await toBlob(canvas, 'image/png');
        images.push({ size: side, png: new Uint8Array(await png.arrayBuffer()) });
      }
      return new Blob([encodeIco(images) as BlobPart], { type: 'image/x-icon' });
    }
    default: {
      const mime = target === 'gif-still' ? 'image/png' : TARGETS[target].mime;
      const canvas = draw(picture, size, opaque ? settings.background : null);
      return toBlob(canvas, mime, mime === 'image/png' ? undefined : quality / 100);
    }
  }
}

/** The size a picture is written at under the settings. */
export function pictureSize(picture: Picture, settings: ImageSettings): Size {
  return targetSize(picture.size, settings);
}

/**
 * `picture` as `target`, as close under `maxBytes` as the format allows: the quality is searched first (JPEG, WebP,
 * AVIF), then the picture is made smaller a step at a time. PNG and BMP only get smaller.
 */
export async function fitPicture(picture: Picture, target: TargetId, settings: ImageSettings, maxBytes: number): Promise<Blob> {
  const lossy = target === 'jpg' || target === 'webp' || target === 'avif';
  let size = pictureSize(picture, settings);
  for (let step = 0; step < 12; step++) {
    if (lossy) {
      let lo = 20;
      let hi = Math.min(95, settings.quality);
      let best: Blob | null = null;
      const top = await encodePicture(picture, target, settings, size, hi);
      if (top.size <= maxBytes) return top;
      for (let i = 0; i < 6 && lo <= hi; i++) {
        const mid = Math.round((lo + hi) / 2);
        const blob = await encodePicture(picture, target, settings, size, mid);
        if (blob.size <= maxBytes) {
          best = blob;
          lo = mid + 1;
        } else hi = mid - 1;
      }
      if (best) return best;
    } else {
      const blob = await encodePicture(picture, target, settings, size);
      if (blob.size <= maxBytes) return blob;
    }
    if (size.width <= 16 || size.height <= 16) break;
    size = { width: Math.max(1, Math.round(size.width * 0.8)), height: Math.max(1, Math.round(size.height * 0.8)) };
  }
  throw new CanvasError('too-small');
}

/**
 * Pictures drawn as PNG frames of one size, for combining into an animation: the first picture's size, held to
 * `maxWidth` (0 for none) and to even numbers for video; each picture fitted inside, centred, on transparency (a video
 * shows it black).
 */
export async function framesFromPictures(files: readonly File[], maxWidth: number): Promise<Blob[]> {
  const first = await decodePicture(files[0]!);
  let { width, height } = first.size;
  if (maxWidth > 0 && width > maxWidth) {
    height = Math.round((height * maxWidth) / width);
    width = maxWidth;
  }
  width -= width % 2;
  height -= height % 2;
  const frames: Blob[] = [];
  for (const file of files) {
    const picture = file === files[0] ? first : await decodePicture(file);
    const canvas = document.createElement('canvas');
    canvas.width = width;
    canvas.height = height;
    const ctx = canvas.getContext('2d')!;
    const k = Math.min(width / picture.size.width, height / picture.size.height);
    const w = Math.round(picture.size.width * k);
    const h = Math.round(picture.size.height * k);
    ctx.imageSmoothingQuality = 'high';
    ctx.drawImage(picture.source, Math.round((width - w) / 2), Math.round((height - h) / 2), w, h);
    frames.push(await toBlob(canvas, 'image/png'));
  }
  return frames;
}
