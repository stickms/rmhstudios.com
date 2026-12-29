/** Takes parts out of the pictures on a PDF's page, from what pdf.js decoded of them. */
import { PDFDict, PDFName, type PDFContext, type PDFRef } from '@cantoo/pdf-lib';
import { orFallback } from '@/lib/errors/settle';
import type { PdfPage } from '@/lib/library/pdfjs';
import type { PageMarks, PictureMark } from '@/lib/toolbox/pdf/marks';
import { bitsOf, clear, fillWithPaper, isTwoTone, type Raster } from '@/lib/toolbox/pdf/paper';
import type { CleanPicture, PictureTask } from '@/lib/toolbox/pdf/remove';

interface Decoded {
  width: number;
  height: number;
  bitmap?: ImageBitmap | null;
  data?: Uint8Array | Uint8ClampedArray | string | null;
  kind?: number;
}

/** pdf.js's names for how pixels are packed. */
const ONE_BIT = 1;
const RGB = 2;

function objectOf(page: PdfPage, id: string): Promise<Decoded | null> {
  const objects = id.startsWith('g_') ? page.commonObjs : page.objs;
  return new Promise((resolve) => objects.get(id, (value: unknown) => resolve(value as Decoded | null)));
}

async function rasterOf(page: PdfPage, { source, stencil }: PictureMark): Promise<Raster | null> {
  let image = typeof source === 'string' ? await objectOf(page, source) : (source as Decoded | null);
  if (image && typeof image.data === 'string') image = await objectOf(page, image.data);
  if (!image?.width || !image.height) return null;
  const { width, height } = image;
  if (image.bitmap) {
    const canvas = document.createElement('canvas');
    canvas.width = width;
    canvas.height = height;
    const ctx = canvas.getContext('2d', { willReadFrequently: true });
    if (!ctx) return null;
    ctx.drawImage(image.bitmap, 0, 0);
    const { data } = ctx.getImageData(0, 0, width, height);
    canvas.width = 0;
    return { width, height, data };
  }
  if (!image.data || typeof image.data === 'string') return null;
  const from = image.data;
  const data = new Uint8ClampedArray(width * height * 4);
  if (stencil || image.kind === ONE_BIT) {
    const row = (width + 7) >> 3;
    for (let y = 0; y < height; y++) {
      for (let x = 0; x < width; x++) {
        const one = (from[y * row + (x >> 3)]! >> (7 - (x & 7))) & 1;
        const p = (y * width + x) * 4;
        // A stencil paints where its bits are 0.
        if (stencil) data[p + 3] = one ? 0 : 255;
        else data.set([one * 255, one * 255, one * 255, 255], p);
      }
    }
  } else if (image.kind === RGB) for (let p = 0, q = 0; p < data.length; p += 4, q += 3) data.set([from[q]!, from[q + 1]!, from[q + 2]!, 255], p);
  else data.set(from.subarray(0, data.length));
  return { width, height, data };
}

async function jpegOf({ width, height, data }: Raster): Promise<Uint8Array<ArrayBuffer> | null> {
  const canvas = document.createElement('canvas');
  canvas.width = width;
  canvas.height = height;
  canvas.getContext('2d')?.putImageData(new ImageData(data as Uint8ClampedArray<ArrayBuffer>, width, height), 0, 0);
  const blob = await new Promise<Blob | null>((resolve) => canvas.toBlob(resolve, 'image/jpeg', 0.92));
  canvas.width = 0;
  return blob?.type === 'image/jpeg' ? new Uint8Array(await blob.arrayBuffer()) : null;
}

type Write = (context: PDFContext) => PDFRef;

async function cleaned(page: PdfPage, mark: PictureMark, { use, areas }: PictureTask): Promise<Write | null> {
  const raster = await rasterOf(page, mark);
  if (!raster) return null;
  const { width, height } = raster;
  const size = { Type: 'XObject', Subtype: 'Image', Width: width, Height: height };
  const corners = areas.map((a) => a.corners.map((p) => ({ x: p.x * width, y: p.y * height })));
  if (mark.stencil) {
    for (const c of corners) clear(raster, c);
    const bits = bitsOf(raster, (p, data) => data[p + 3]! < 128);
    return (context) => context.register(context.flateStream(bits, { ...size, ImageMask: true, BitsPerComponent: 1 }));
  }
  const twoTone = isTwoTone(raster);
  // A picture that is clear in places is made clear there, and what is under it shows.
  const seeThrough = ['SMask', 'Mask'].some((key) => use.dict?.has(PDFName.of(key)));
  for (const c of corners) (seeThrough ? clear : fillWithPaper)(raster, c);
  let colors: Write;
  if (twoTone) {
    const bits = bitsOf(raster, (p, data) => data[p]! >= 128);
    colors = (context) => context.register(context.flateStream(bits, { ...size, ColorSpace: 'DeviceGray', BitsPerComponent: 1 }));
  } else {
    const opaque = seeThrough ? { ...raster, data: raster.data.map((v, i) => (i % 4 === 3 ? 255 : v)) } : raster;
    const jpeg = await jpegOf(opaque);
    if (!jpeg) return null;
    colors = (context) => context.register(context.stream(jpeg, { ...size, ColorSpace: 'DeviceRGB', BitsPerComponent: 8, Filter: 'DCTDecode' }));
  }
  if (!seeThrough) return colors;
  const alpha = Uint8Array.from({ length: width * height }, (_, i) => raster.data[i * 4 + 3]!);
  return (context) => {
    const ref = colors(context);
    const mask = context.register(context.flateStream(alpha, { ...size, ColorSpace: 'DeviceGray', BitsPerComponent: 8 }));
    const image = context.lookup(ref) as unknown as { dict: PDFDict };
    image.dict.set(PDFName.of('SMask'), mask);
    return ref;
  };
}

/** The pictures of a page kept without what was taken out of them, since the page is drawn again with every change. */
const KEPT = 4;

export function pictureCleaner(page: PdfPage, marks: PageMarks): CleanPicture {
  const done = new Map<string, Write | null>();
  return async (task) => {
    const context = (task.use.dict ?? task.use.scope.resources)?.context;
    const mark = marks.pictures[task.use.mark ?? -1];
    if (!context || !mark) return null;
    const key = JSON.stringify([task.use.mark, task.areas.map((a) => a.corners)]);
    let write = done.get(key);
    if (write === undefined) {
      write = await orFallback(cleaned(page, mark, task), null, { source: 'pdf-editor' });
      done.set(key, write);
      if (done.size > KEPT) done.delete(done.keys().next().value!);
    }
    return write && write(context);
  };
}
