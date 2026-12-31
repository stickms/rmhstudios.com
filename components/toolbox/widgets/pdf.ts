/**
 * The PDF engine for the editor Rust draws (web-rs/crates/ui/src/browser/toolbox/pdf.rs): pdf.js reads and draws, pdf-lib
 * changes and saves, as in React's tool (components/toolbox/pdf). The document's state, the page's controls and every
 * word are Rust; this opens files, draws a page into an element it is handed, sets and measures text, and writes the file.
 * Data crosses as JSON.
 */
import pinyon from '@/app/fonts/vendor/@fontsource/pinyon-script/files/pinyon-script-latin-400-normal.woff2?url';
import { decodePicture } from '@/components/toolbox/convert/canvas-engine';
import { closeReader, OcrError, readPage } from '@/components/toolbox/ocr/read-picture';
import { OpenError, readKey } from '@/components/toolbox/pdf/facts';
import { cssFamily, faceNow, loadFace, metricsOf } from '@/components/toolbox/pdf/fonts';
import { blankPage, pictureFile, picturePage } from '@/components/toolbox/pdf/new-pages';
import { itemOf, wordsOf, type ReadBox } from '@/components/toolbox/pdf/scan';
import { Session } from '@/components/toolbox/pdf/session';
import { reportClientError } from '@/lib/client-errors';
import { isPdf, type OcrModel } from '@/lib/toolbox/ocr';
import type { EditedPage, Edits, Item, TextItem } from '@/lib/toolbox/pdf/edits';
import type { Point } from '@/lib/toolbox/pdf/geometry';
import { layLine } from '@/lib/toolbox/pdf/layout';
import { findInk, paperColor } from '@/lib/toolbox/pdf/paper';
import { strokePath } from '@/lib/toolbox/pdf/stroke';
import { register } from './register';

let session: Session | null = null;
let reading: AbortController | null = null;
/** What is drawing into each element, so that a newer drawing stops it. */
const drawing = new WeakMap<HTMLElement, AbortController>();

async function started(): Promise<Session> {
  return (session ??= await Session.start());
}

async function added(own: Session, bytes: Uint8Array, password?: string) {
  const id = crypto.randomUUID();
  const { count, signed } = await own.add(id, bytes, password);
  const sizes = Array.from({ length: count }, (_, index) => own.sizeOf({ source: id, index }));
  return JSON.stringify({ id, signed, sizes });
}

async function kept(source: CanvasImageSource & { close?: () => void }, size: { width: number; height: number }) {
  const picture = await pictureFile({ source, size });
  const id = crypto.randomUUID();
  await (await started()).addPicture(id, picture);
  return JSON.stringify({ source: id, width: picture.width, height: picture.height });
}

/** `canvas` with everything outside its ink cut away. */
function trimmed(canvas: HTMLCanvasElement): HTMLCanvasElement | null {
  const { width, height } = canvas;
  const { data } = canvas.getContext('2d')!.getImageData(0, 0, width, height);
  let [l, t, r, b] = [width, height, -1, -1];
  for (let y = 0; y < height; y++)
    for (let x = 0; x < width; x++)
      if (data[(y * width + x) * 4 + 3]! > 100)
        [l, t, r, b] = [Math.min(l, x), Math.min(t, y), Math.max(r, x), Math.max(b, y)];
  if (r < 0) return null;
  const out = document.createElement('canvas');
  out.width = r - l + 5;
  out.height = b - t + 5;
  out.getContext('2d')!.drawImage(canvas, 2 - l, 2 - t);
  return out;
}

const SIGNATURE = 'RMH PDF Signature';
function signatureFont(): void {
  if (![...document.fonts].some((f) => f.family.replaceAll('"', '') === SIGNATURE))
    document.fonts.add(new FontFace(SIGNATURE, `url(${pinyon})`));
}

function widthOf(item: TextItem, source: string): number {
  const face = faceNow(item);
  const own = item.own !== null ? (session?.faces(source).get(item.own) ?? null) : null;
  const measure = (text: string) => metricsOf(text, item).width;
  const width = (line: string) => (face ? layLine(line, { font: face, own, measure }, item).width : measure(line));
  return Math.max(0, ...item.text.split('\n').map(width)) * item.size * item.stretch;
}

register('pdf', {
  async open(file: File, password?: string) {
    try {
      const own = await started();
      const bytes = isPdf(file)
        ? new Uint8Array(await file.arrayBuffer())
        : await picturePage(await pictureFile(await decodePicture(file)));
      return await added(own, bytes, password);
    } catch (e) {
      return JSON.stringify({ failed: e instanceof OpenError ? e.reason : 'unreadable' });
    }
  },
  async blank(width: number, height: number) {
    return added(await started(), await blankPage({ width, height }));
  },
  close() {
    reading?.abort();
    session?.close();
    session = null;
    closeReader();
  },

  async facts(source: string, index: number) {
    try {
      const facts = await session!.facts(source, index);
      return JSON.stringify(facts);
    } catch (e) {
      reportClientError(e, { source: 'pdf-editor' });
      return null;
    }
  },
  /** Draws the page, less what `taking` takes off it, into `host`. False when a newer drawing took its place. */
  async draw(host: HTMLElement, page: string, taking: string, key: string, scale: number) {
    drawing.get(host)?.abort();
    const abort = new AbortController();
    drawing.set(host, abort);
    try {
      const canvas = await session!.background(
        JSON.parse(page) as EditedPage,
        JSON.parse(taking) as Item[],
        key,
        scale,
        abort.signal,
      );
      if (abort.signal.aborted) return false;
      canvas.className = 'pf-canvas';
      host.replaceChildren(canvas);
      return true;
    } catch (e) {
      if (abort.signal.aborted) return false;
      throw e;
    }
  },
  /** Lets go of what is drawn in `host`. */
  clear(host: HTMLElement) {
    drawing.get(host)?.abort();
    host.replaceChildren();
  },
  /** The colour of the page's paper around a shape, from what is drawn in `host`. */
  paper(host: HTMLElement, corners: string, frameWidth: number) {
    const canvas = host.querySelector('canvas');
    const ctx = canvas?.getContext('2d', { willReadFrequently: true });
    if (!canvas || !ctx) return '#ffffff';
    const k = canvas.width / frameWidth;
    const at = (JSON.parse(corners) as Point[]).map((p) => ({ x: p.x * k, y: p.y * k }));
    const [xs, ys] = [at.map((p) => p.x), at.map((p) => p.y)];
    const left = Math.max(0, Math.floor(Math.min(...xs)) - 8);
    const top = Math.max(0, Math.floor(Math.min(...ys)) - 8);
    const width = Math.min(canvas.width - left, Math.ceil(Math.max(...xs)) + 8 - left);
    const height = Math.min(canvas.height - top, Math.ceil(Math.max(...ys)) + 8 - top);
    if (width < 1 || height < 1) return '#ffffff';
    const { data } = ctx.getImageData(left, top, width, height);
    return paperColor(
      { width, height, data },
      at.map((p) => ({ x: p.x - left, y: p.y - top })),
    );
  },

  async face(family: TextItem['family'], bold: boolean, italic: boolean) {
    try {
      await loadFace({ family, bold, italic });
      return true;
    } catch {
      return false;
    }
  },
  /** How a text item is set: each line's pieces and width, in ems. Empty lines until its font is here. */
  lay(json: string, source: string) {
    const item = JSON.parse(json) as TextItem;
    const face = faceNow(item);
    const own = item.own !== null ? (session?.faces(source).get(item.own) ?? null) : null;
    const rows = face
      ? item.text.split('\n').map((line) => {
          const { pieces, width } = layLine(line, { font: face, own, measure: (t) => metricsOf(t, item).width }, item);
          return {
            width,
            pieces: pieces.map((p) => ({
              by:
                p.by === 'own' && !p.letters.every((l) => session?.canDraw(source, l.font) && l.drawnBy)
                  ? 'font'
                  : p.by,
              text: p.text,
              x: p.x,
              width: p.width,
              letters: p.letters.map((l) => ({ font: l.font, drawnBy: l.drawnBy, advance: l.advance })),
            })),
          };
        })
      : [];
    return JSON.stringify({ family: cssFamily(item.family), rows });
  },
  /** How wide the item's longest line is, in points. */
  width: (json: string, source: string) => widthOf(JSON.parse(json) as TextItem, source),
  hasFace: (source: string, name: string) => session?.faces(source).has(name) ?? false,
  /** The text item that stands in for a line read from the page's picture, or null where there is no ink. */
  async found(source: string, index: number, box: string) {
    const line = JSON.parse(box) as ReadBox;
    const { raster, scale } = await session!.crop(source, index, line);
    const item = await itemOf(line, raster, scale);
    return item && JSON.stringify(item);
  },
  path: (strokes: string, square: boolean) =>
    (JSON.parse(strokes) as Point[][])
      .map((s) => {
        const [a, b] = s;
        return square && a && b ? `M${a.x} ${a.y}H${b.x}V${b.y}H${a.x}Z` : strokePath(s, true);
      })
      .join(''),
  pictureUrl: (source: string) => session?.pictures.get(source)?.url ?? '',

  async picture(file: File) {
    try {
      const { source, size } = await decodePicture(file);
      return await kept(source, size);
    } catch {
      return null;
    }
  },
  signatureFont,
  /** A typed name as a picture of it in a hand. */
  async typed(text: string, color: string) {
    signatureFont();
    await document.fonts.load(`200px "${SIGNATURE}"`, text);
    const canvas = document.createElement('canvas');
    const ctx = canvas.getContext('2d')!;
    const font = `200px "${SIGNATURE}", cursive`;
    ctx.font = font;
    canvas.width = Math.min(8000, Math.ceil(ctx.measureText(text).width) + 300);
    canvas.height = 500;
    ctx.font = font;
    ctx.fillStyle = color;
    ctx.fillText(text, 150, 300);
    const cut = trimmed(canvas);
    return cut && kept(cut, cut);
  },
  /** The ink of a photo of a signature, without its paper. */
  async photo(file: File) {
    try {
      const { source, size } = await decodePicture(file);
      const k = Math.min(1, 1600 / Math.max(size.width, size.height));
      const canvas = document.createElement('canvas');
      canvas.width = Math.max(1, Math.round(size.width * k));
      canvas.height = Math.max(1, Math.round(size.height * k));
      const ctx = canvas.getContext('2d', { willReadFrequently: true })!;
      ctx.fillStyle = '#fff';
      ctx.fillRect(0, 0, canvas.width, canvas.height);
      ctx.drawImage(source, 0, 0, canvas.width, canvas.height);
      if ('close' in source) source.close();
      const image = ctx.getImageData(0, 0, canvas.width, canvas.height);
      const ink = findInk({ width: canvas.width, height: canvas.height, data: image.data });
      if (!ink) return null;
      // Faint marks are the paper's own.
      ink.cover.forEach((c, i) => (image.data[i * 4 + 3] = c < 0.25 ? 0 : c * 255));
      ctx.putImageData(image, 0, 0);
      const cut = trimmed(canvas);
      return cut && (await kept(cut, cut));
    } catch {
      return null;
    }
  },

  /** Reads the words of a page that is a picture. `onStage(downloaded, progress)`: the one not known is -1. */
  async read(json: string, model: OcrModel, onStage: (downloaded: number, progress: number) => void) {
    const page = JSON.parse(json) as EditedPage;
    const abort = new AbortController();
    reading = abort;
    try {
      const own = session!;
      await own.readWords(
        page,
        (pixels) =>
          readPage(
            pixels,
            model,
            (s) => ('downloaded' in s ? onStage(s.downloaded, -1) : onStage(-1, s.progress)),
            abort.signal,
          ),
        abort.signal,
      );
      return JSON.stringify({ boxes: own.read.get(readKey(page)) ?? [] });
    } catch (e) {
      const reason = abort.signal.aborted ? 'cancelled' : e instanceof OcrError ? e.reason : 'start';
      return JSON.stringify({ failed: reason });
    }
  },
  stop: () => reading?.abort(),

  /** The changed file. `words`: by page, the read lines to be searched. `covered`: pages where a line is only covered. */
  async save(edits: string, first: string, visible: string, words: string, onPage: (done: number) => void) {
    try {
      const items = JSON.parse(visible) as Record<string, Item[]>;
      const boxes = JSON.parse(words) as Record<string, ReadBox[]>;
      const covered: number[] = [];
      const bytes = await session!.save(
        JSON.parse(edits) as Edits,
        first,
        (p) => items[p.id] ?? [],
        (p) => (boxes[p.id] ?? []).map(wordsOf),
        onPage,
        (page) => covered.push(page),
      );
      return { bytes, covered: JSON.stringify(covered) };
    } catch (e) {
      reportClientError(e, { source: 'pdf-editor' });
      return null;
    }
  },
});
