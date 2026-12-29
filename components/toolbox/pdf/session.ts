/** The files open in the PDF editor: read and drawn by pdf.js, changed and saved by pdf-lib. */
import type { PDFDocument } from '@cantoo/pdf-lib';
import { orFallback } from '@/lib/errors/settle';
import { loadPdfjs, openPdf, type Pdfjs, type PdfDocument, type PdfPage } from '@/lib/library/pdfjs';
import { PDF_SCALE, readingSize } from '@/lib/toolbox/ocr';
import type { OcrResult, Pixels } from '@/lib/toolbox/ocr-engine';
import { isSigned, linesOf, openDocument, pageWithout, saveDocument, type PageJob } from '@/lib/toolbox/pdf/document';
import type { EditedPage, Edits, Item } from '@/lib/toolbox/pdf/edits';
import { inside } from '@/lib/toolbox/pdf/geometry';
import type { Frame, OwnFaces } from '@/lib/toolbox/pdf/lines';
import { readMarks, type LoadedFont, type PageMarks } from '@/lib/toolbox/pdf/marks';
import type { Raster } from '@/lib/toolbox/pdf/paper';
import { fromShown, levelOn, type Turn } from '@/lib/toolbox/pdf/place';
import type { CleanPicture } from '@/lib/toolbox/pdf/remove';
import type { PictureFile, ReadWords, Tools } from '@/lib/toolbox/pdf/write';
import { pictureCleaner } from './clean-picture';
import { cornersOfLine, OpenError, readKey, type FormField, type PageFacts, type PageSize } from './facts';
import { drawText, loadFace, metricsOf } from './fonts';
import type { ReadBox } from './scan';

interface Source {
  bytes: Uint8Array;
  password: string | undefined;
  allowed: ReadonlySet<number> | null;
  opensFreely: boolean;
  pdf: PdfDocument;
  sizes: readonly PageSize[];
  doc: Promise<PDFDocument>;
  faces: OwnFaces;
  /** Fonts of the file the browser can draw with, by pdf.js's names. */
  drawable: Set<string>;
  pages: Map<number, Promise<{ facts: PageFacts; marks: PageMarks; clean: CleanPicture }>>;
}

export interface Picture extends PictureFile {
  url: string;
  width: number;
  height: number;
}

const MODIFY = 0x08;
/** The most pixels a page is drawn in: what an iPhone gives one canvas. */
const MOST_PIXELS = 16_000_000;
const NO_MARKS: PageMarks = { texts: [], pictures: [], fonts: {} };
const KEEP = async () => null;

interface Widget {
  id: string;
  subtype: string;
  fieldType?: string;
  fieldName?: string;
  fieldValue?: string | string[] | null;
  readOnly?: boolean;
  hidden?: boolean;
  rect: number[];
  multiLine?: boolean;
  checkBox?: boolean;
  radioButton?: boolean;
  buttonValue?: string;
  exportValue?: string;
  maxLen?: number;
  options?: { exportValue: string; displayValue: string }[];
}

function fieldOf(w: Widget, frame: Frame): FormField | null {
  if (w.subtype !== 'Widget' || !w.fieldName || w.readOnly || w.hidden) return null;
  const value = w.fieldValue ?? '';
  const kind = w.fieldType === 'Tx' ? (w.multiLine ? 'area' : 'text') : w.fieldType === 'Ch' ? 'choice' : w.checkBox ? 'check' : w.radioButton ? 'radio' : null;
  if (!kind) return null;
  const [left, bottom, right, top] = w.rect as [number, number, number, number];
  return {
    id: w.id, name: w.fieldName, kind, rect: { x: left - frame.left, y: frame.top - top, width: right - left, height: top - bottom },
    value: kind === 'check' ? value === w.exportValue : Array.isArray(value) ? (value[0] ?? '') : value,
    option: w.buttonValue ?? '',
    options: (w.options ?? []).map((o) => ({ value: o.exportValue, label: o.displayValue || o.exportValue })),
    maxLength: w.maxLen || undefined,
  };
}

const turnOf = (page: PdfPage) => (((page.rotate % 360) + 360) % 360) as Turn;
function sizeOf(page: PdfPage): PageSize {
  const { width, height } = page.getViewport({ scale: 1 / (page.userUnit || 1), rotation: 0 });
  return { width, height, turn: turnOf(page) };
}

export class Session {
  private readonly sources = new Map<string, Source>();
  readonly pictures = new Map<string, Picture>();
  /** Pages without what was taken off them, by page. */
  private readonly bare = new Map<string, { key: string; pdf: Promise<PdfDocument> }>();
  /** Lines read from pages that are pictures, by file and index. */
  readonly read = new Map<string, readonly ReadBox[]>();
  private readonly tools: Tools = {
    font: (family, bold, italic) => loadFace({ family, bold, italic }),
    measure: (text, item) => metricsOf(text, item).width,
    draw: drawText,
    picture: (source) => this.pictures.get(source)!,
  };

  private constructor(private readonly pdfjs: Pdfjs) {}

  static async start(): Promise<Session> {
    try {
      return new Session(await loadPdfjs());
    } catch {
      throw new OpenError('connection');
    }
  }

  private async openPdf(bytes: Uint8Array, password?: string): Promise<{ pdf: PdfDocument; opensFreely: boolean }> {
    // pdf.js takes the bytes it is given for its worker.
    const task = openPdf(this.pdfjs, { kind: 'file', data: bytes.slice() });
    // What is thrown in its worker comes back as another error, so the reason is kept here.
    let refused: OpenError | null = null;
    let opensFreely = true;
    task.onPassword = (answer: (password: string | Error) => void, reason: number) => {
      opensFreely = false;
      if (password !== undefined && reason === 1) return answer(password);
      answer((refused = new OpenError(password === undefined ? 'password' : 'wrong')));
    };
    try {
      return { pdf: await task.promise, opensFreely };
    } catch {
      void task.destroy();
      throw refused ?? new OpenError('unreadable');
    }
  }

  /** Opens a file and gives its pages. */
  async add(id: string, bytes: Uint8Array, password?: string): Promise<{ count: number; signed: boolean }> {
    const { pdf, opensFreely } = await this.openPdf(bytes, password);
    const flags = await pdf.getPermissions();
    const allowed = flags && new Set<number>(flags);
    // A password was typed for a file that opens without one only after this, so it is the owner's, and pdf-lib tests it.
    // One that opens the file is taken as it is: neither library says whether it is the owner's.
    if (allowed && !allowed.has(MODIFY) && password === undefined) {
      void pdf.loadingTask.destroy();
      throw new OpenError('owner');
    }
    const doc = openDocument({ bytes, password });
    let signed: boolean;
    try {
      signed = isSigned(await doc);
    } catch {
      void pdf.loadingTask.destroy();
      throw new OpenError(password === undefined ? 'unreadable' : 'wrong');
    }
    const sizes = await Promise.all(Array.from({ length: pdf.numPages }, (_, i) => pdf.getPage(i + 1).then(sizeOf, () => ({ width: 612, height: 792, turn: 0 as const }))));
    this.sources.set(id, { bytes, password, allowed, opensFreely, pdf, doc, sizes, faces: new Map(), drawable: new Set(), pages: new Map() });
    return { count: pdf.numPages, signed };
  }

  private page(source: string, index: number): Promise<PdfPage> {
    return this.sources.get(source)!.pdf.getPage(index + 1);
  }

  private readPage(source: string, index: number) {
    const from = this.sources.get(source)!;
    let task = from.pages.get(index);
    if (!task) {
      task = (async () => {
        const page = await this.page(source, index);
        const list = await page.getOperatorList({ annotationMode: this.pdfjs.AnnotationMode.DISABLE });
        const marks = readMarks(list, this.pdfjs.OPS, (name) => (page.commonObjs.has(name) ? (page.commonObjs.get(name) as LoadedFont) : null));
        const { lines, faces, content, frame } = linesOf(await from.doc, index, marks);
        for (const [name, letters] of faces) from.faces.set(name, new Map([...letters, ...(from.faces.get(name) ?? [])]));
        for (const [name, font] of Object.entries(marks.fonts)) if (font.drawable) from.drawable.add(name);
        const covered = content.pictures.reduce((sum, { matrix: m }) => sum + Math.abs(m[0] * m[3] - m[1] * m[2]), 0);
        const widgets = (await page.getAnnotations()) as Widget[];
        const facts: PageFacts = {
          frame, lines,
          scan: covered > 0.5 * frame.width * frame.height && lines.every((l) => l.hidden),
          pictures: covered > 0.1 * frame.width * frame.height,
          fields: widgets.flatMap((w) => fieldOf(w, frame) ?? []),
        };
        return { facts, marks, clean: pictureCleaner(page, marks) };
      })();
      from.pages.set(index, task);
    }
    return task;
  }

  facts = async (source: string, index: number): Promise<PageFacts> => (await this.readPage(source, index)).facts;
  faces = (source: string): OwnFaces => this.sources.get(source)?.faces ?? new Map();

  canDraw = (source: string, font: string): boolean => this.sources.get(source)?.drawable.has(font) ?? false;

  sizeOf = (page: Pick<EditedPage, 'source' | 'index'>): PageSize => this.sources.get(page.source)!.sizes[page.index]!;

  /** Draws a page level with its file's own points, so whatever shows it turns it. `scale` is pixels for each point. */
  private async draw(page: PdfPage, scale: number, signal: AbortSignal, forms: boolean, rotation = 0): Promise<HTMLCanvasElement> {
    const unit = page.userUnit || 1;
    const own = page.getViewport({ scale: 1 / unit, rotation });
    const viewport = page.getViewport({ scale: Math.min(scale, Math.sqrt(MOST_PIXELS / (own.width * own.height))) / unit, rotation });
    const canvas = document.createElement('canvas');
    canvas.width = Math.max(1, Math.floor(viewport.width));
    canvas.height = Math.max(1, Math.floor(viewport.height));
    const { ENABLE, ENABLE_FORMS } = this.pdfjs.AnnotationMode;
    const task = page.render({ canvas, viewport, background: '#fff', annotationMode: forms ? ENABLE_FORMS : ENABLE });
    const cancel = () => task.cancel();
    signal.addEventListener('abort', cancel);
    try {
      signal.throwIfAborted();
      await task.promise;
      return canvas;
    } catch (e) {
      canvas.width = 0;
      throw e;
    } finally {
      signal.removeEventListener('abort', cancel);
    }
  }

  /** The page as it is with `items` taken off it, before anything is put on. `key` says when they have changed. */
  async background(page: EditedPage, items: readonly Item[], key: string, scale: number, signal: AbortSignal): Promise<HTMLCanvasElement> {
    const from = this.sources.get(page.source)!;
    if (!key) {
      this.dropBare(page.id);
      return this.draw(await this.page(page.source, page.index), scale, signal, true);
    }
    let bare = this.bare.get(page.id);
    if (bare?.key !== key) {
      const pdf = (async () => {
        const { marks, clean } = await this.readPage(page.source, page.index);
        return (await this.openPdf(await pageWithout(await from.doc, page.index, { marks, clean, items, words: [] }, this.tools))).pdf;
      })();
      this.dropBare(page.id);
      this.bare.set(page.id, (bare = { key, pdf }));
    }
    return this.draw(await (await bare.pdf).getPage(1), scale, signal, true);
  }

  private dropBare(id: string): void {
    const bare = this.bare.get(id);
    if (bare) void orFallback(bare.pdf, null, { source: 'pdf-editor' }).then((pdf) => pdf?.loadingTask.destroy());
    this.bare.delete(id);
  }

  /** The part of a page under a box, turned level, and its pixels for each point. */
  async crop(source: string, index: number, box: Omit<ReadBox, 'text'>): Promise<{ raster: Raster; scale: number }> {
    const page = await this.page(source, index);
    const scale = Math.min(8, Math.max(2, 72 / box.height), 3000 / box.width);
    const canvas = document.createElement('canvas');
    canvas.width = Math.max(1, Math.round(box.width * scale));
    canvas.height = Math.max(1, Math.round(box.height * scale));
    const [cos, sin] = [Math.cos(box.angle), Math.sin(box.angle)];
    const [x, y] = [box.x * scale, box.y * scale];
    const transform = [cos, -sin, sin, cos, canvas.width / 2 - x * cos - y * sin, canvas.height / 2 + x * sin - y * cos];
    const viewport = page.getViewport({ scale: scale / (page.userUnit || 1), rotation: 0 });
    await page.render({ canvas, viewport, transform, background: '#fff', annotationMode: this.pdfjs.AnnotationMode.DISABLE }).promise;
    const { data } = canvas.getContext('2d', { willReadFrequently: true })!.getImageData(0, 0, canvas.width, canvas.height);
    const raster = { width: canvas.width, height: canvas.height, data };
    canvas.width = 0;
    return { raster, scale };
  }

  /** Reads the words of a page that is a picture, as it is shown. */
  async readWords(page: EditedPage, reader: (pixels: Pixels) => Promise<OcrResult>, signal: AbortSignal): Promise<void> {
    const { facts } = await this.readPage(page.source, page.index);
    const { frame } = facts;
    const turn = ((this.sizeOf(page).turn + page.turn) % 360) as Turn;
    const at = readingSize({ width: frame.width * PDF_SCALE, height: frame.height * PDF_SCALE });
    const canvas = await this.draw(await this.page(page.source, page.index), at.width / frame.width, signal, false, turn);
    const { width, height } = canvas;
    const { data } = canvas.getContext('2d', { willReadFrequently: true })!.getImageData(0, 0, width, height);
    canvas.width = 0;
    const scale = width / (turn % 180 ? frame.height : frame.width);
    const { lines } = await reader({ width, height, data });
    const seen = facts.lines.filter((l) => !l.hidden).map(cornersOfLine);
    const boxes = lines
      .map(({ box, text }): ReadBox => ({ text, ...fromShown({ x: box.x / scale, y: box.y / scale }, turn, frame), width: box.width / scale, height: box.height / scale, angle: box.angle + levelOn(turn) }))
      // Text the page already has as text is changed as that.
      .filter((box) => !seen.some((corners) => inside(box, corners)));
    this.read.set(readKey(page), boxes);
  }

  async addPicture(id: string, picture: Omit<Picture, 'url'>): Promise<void> {
    const url = URL.createObjectURL(new Blob([picture.bytes as BlobPart], { type: `image/${picture.type}` }));
    this.pictures.set(id, { ...picture, url });
  }

  async save(edits: Edits, first: string, visible: (page: EditedPage) => readonly Item[], wordsFor: (page: EditedPage) => readonly ReadWords[], onPage: (done: number) => void, onCovered: (page: number) => void): Promise<Uint8Array> {
    const job = async (page: EditedPage): Promise<PageJob> => {
      const [items, words] = [visible(page), wordsFor(page)];
      if (!items.length && !words.length) return { items, words, marks: NO_MARKS, clean: KEEP };
      const { marks, clean } = await this.readPage(page.source, page.index);
      return { items, words, marks, clean };
    };
    return saveDocument({
      edits, first, page: job, onPage, onCovered, tools: this.tools,
      files: this.sources,
      faces: new Map([...this.sources].map(([id, s]) => [id, s.faces])),
    });
  }

  close(): void {
    for (const id of this.bare.keys()) this.dropBare(id);
    for (const { pdf } of this.sources.values()) void pdf.loadingTask.destroy();
    for (const { url } of this.pictures.values()) URL.revokeObjectURL(url);
    this.sources.clear();
    this.pictures.clear();
    this.read.clear();
  }
}
