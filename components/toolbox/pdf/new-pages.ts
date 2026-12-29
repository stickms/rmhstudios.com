/** Pages made here: an empty one, and one that is a picture. */
import { PDFDocument } from '@cantoo/pdf-lib';
import type { Picture } from './session';

export type PictureData = Omit<Picture, 'url'>;

/** The long side of an A4 page, and the most pixels kept along a picture's: about 400 to the inch there. */
const LONG_SIDE = 842;
const MOST_ALONG = 4600;

/** A picture as a PDF takes one: a PNG where it is clear in places, and a JPEG otherwise. Drawn again, so a photo's turn is in its pixels and where it was taken is not. */
export async function pictureFile({ source, size }: { source: CanvasImageSource & { close?: () => void }; size: { width: number; height: number } }): Promise<PictureData> {
  const k = Math.min(1, MOST_ALONG / Math.max(size.width, size.height));
  const canvas = document.createElement('canvas');
  canvas.width = Math.max(1, Math.round(size.width * k));
  canvas.height = Math.max(1, Math.round(size.height * k));
  const { width, height } = canvas;
  const ctx = canvas.getContext('2d', { willReadFrequently: true });
  if (!ctx) throw new Error('canvas');
  ctx.imageSmoothingQuality = 'high';
  ctx.drawImage(source, 0, 0, width, height);
  source.close?.();
  const { data } = ctx.getImageData(0, 0, width, height);
  let clear = false;
  for (let p = 3; p < data.length && !clear; p += 4) clear = data[p]! < 255;
  const type = clear ? 'png' : 'jpeg';
  const blob = await new Promise<Blob | null>((resolve) => canvas.toBlob(resolve, `image/${type}`, 0.92));
  canvas.width = 0;
  if (!blob) throw new Error('picture');
  return { type, bytes: new Uint8Array(await blob.arrayBuffer()), width, height };
}

export async function blankPage({ width, height }: { width: number; height: number }): Promise<Uint8Array> {
  const doc = await PDFDocument.create({ updateMetadata: false });
  doc.addPage([width, height]);
  return doc.save();
}

export async function picturePage(picture: PictureData): Promise<Uint8Array> {
  const doc = await PDFDocument.create({ updateMetadata: false });
  const image = picture.type === 'png' ? await doc.embedPng(picture.bytes) : await doc.embedJpg(picture.bytes);
  const k = LONG_SIDE / Math.max(picture.width, picture.height);
  const [width, height] = [picture.width * k, picture.height * k];
  doc.addPage([width, height]).drawImage(image, { x: 0, y: 0, width, height });
  return doc.save();
}
