/** Opens PDFs to be changed, and writes the changed one. */
import { PDFArray, PDFDict, PDFDocument, PDFName, PDFNumber, PDFRef, PDFSignature, type PDFPage, type PDFPageLeaf } from '@cantoo/pdf-lib';
import { lookup, readContent, resolve, type Content } from './content';
import type { EditedPage, Edits, Item } from './edits';
import { fillFields } from './fields';
import { cornersOf, inside, type Point } from './geometry';
import { fromFrame, readLines, type Frame, type OwnFaces } from './lines';
import type { PageMarks } from './marks';
import { forgetReadings, removeFrom, type Area, type CleanPicture } from './remove';
import { dropUnused, fillRect, PageWriter, type ReadWords, type Tools } from './write';

export interface SourceFile {
  bytes: Uint8Array;
  password?: string | undefined;
  /** What its lock allows, by the bits of the format, or null for everything. */
  allowed?: ReadonlySet<number> | null;
  /** It opens without its password, which only guards what may be done with it. */
  opensFreely?: boolean;
}

export const openDocument = ({ bytes, password }: SourceFile): Promise<PDFDocument> =>
  // An empty password opens a file that only limits what may be done with it, and is nothing to one without a lock.
  PDFDocument.load(bytes, { password: password ?? '', updateMetadata: false });

/** Whether someone has signed the file with a certificate, which any change to it breaks. */
export function isSigned(doc: PDFDocument): boolean {
  if (!lookup(doc.catalog, 'AcroForm', PDFDict)) return false;
  return doc.getForm().getFields().some((f) => f instanceof PDFSignature && f.acroField.dict.has(PDFName.of('V')));
}

const PAPER = [0, 0, 612, 792];

/** The part of a page that is shown. */
export function frameOf(page: PDFPageLeaf): Frame {
  const read = (box: PDFArray | undefined) => (box && box.size() >= 4 ? box.asArray().slice(0, 4).map((v) => { const n = resolve(page.context, v); return n instanceof PDFNumber ? n.asNumber() : 0; }) : null);
  const media = read(lookup(page, 'MediaBox', PDFArray) ?? inherited(page, 'MediaBox')) ?? PAPER;
  const crop = read(inherited(page, 'CropBox')) ?? media;
  const edges = (b: number[]) => [Math.min(b[0]!, b[2]!), Math.min(b[1]!, b[3]!), Math.max(b[0]!, b[2]!), Math.max(b[1]!, b[3]!)] as const;
  const [m, c] = [edges(media), edges(crop)];
  const [left, bottom, right, top] = [Math.max(m[0], c[0]), Math.max(m[1], c[1]), Math.min(m[2], c[2]), Math.min(m[3], c[3])];
  if (right <= left || top <= bottom) return { left: m[0], top: m[3], width: m[2] - m[0], height: m[3] - m[1] };
  return { left, top, width: right - left, height: top - bottom };
}

function inherited(page: PDFPageLeaf, key: string): PDFArray | undefined {
  const value = page.getInheritableAttribute(PDFName.of(key));
  const array = value && resolve(page.context, value);
  return array instanceof PDFArray ? array : undefined;
}

/** What `items` take off the page. The first areas are those of the erased parts, in order. */
function removalOf(content: Content, items: readonly Item[], frame: Frame): { glyphs: Set<number>; areas: Area[] } {
  const glyphs = new Set<number>();
  const areas: Area[] = [];
  const place = (corners: readonly Point[]) => areas.push({ corners: corners.map((p) => fromFrame(frame, p)) });
  for (const item of items) if (item.kind === 'erase') place(cornersOf(item, item.angle));
  for (const item of items) {
    if (item.kind !== 'text' || !item.replaces) continue;
    for (const g of item.replaces.glyphs) if (g < content.glyphs.length) glyphs.add(g);
    item.replaces.areas.forEach(place);
  }
  return { glyphs, areas };
}

/** Notes, stamps and form fields under an erased part go with it. Their words are not on the page itself. */
function removeNotes(page: PDFPageLeaf, areas: readonly Area[]): void {
  const notes = page.Annots();
  if (!notes || !areas.length) return;
  for (let i = notes.size() - 1; i >= 0; i--) {
    const note = notes.lookup(i);
    const rect = note instanceof PDFDict ? lookup(note, 'Rect', PDFArray)?.asArray().map((n) => (n instanceof PDFNumber ? n.asNumber() : 0)) : undefined;
    if (!rect || rect.length < 4) continue;
    const middle = { x: (rect[0]! + rect[2]!) / 2, y: (rect[1]! + rect[3]!) / 2 };
    if (!areas.some((a) => inside(middle, a.corners))) continue;
    const ref = notes.get(i);
    if (ref instanceof PDFRef) page.context.delete(ref);
    notes.remove(i);
  }
}

export interface PageJob {
  marks: PageMarks;
  items: readonly Item[];
  clean: CleanPicture;
  /** Words read from this page's picture. */
  words: readonly ReadWords[];
}

/** Whether a page needs its content written again. */
const isChanged = (job: Pick<PageJob, 'items' | 'words'>) => job.items.length > 0 || job.words.length > 0;

/** `cut`: whether anything was taken off. `left`: what is still in the file under a cover. */
async function writePage(doc: PDFDocument, page: PDFPageLeaf, job: PageJob, writer: PageWriter, faces: OwnFaces, from: PDFDocument): Promise<{ cut: boolean; left: ReadonlySet<'line' | 'picture'> }> {
  const { context } = doc;
  const frame = frameOf(page);
  const content = readContent(page, context, job.marks);
  const { glyphs, areas } = removalOf(content, job.items, frame);
  const { left, resources, bytes } = await removeFrom(context, page, content, { glyphs, areas }, job.clean);
  const erased = job.items.filter((i) => i.kind === 'erase');
  removeNotes(page, areas.slice(0, erased.length));

  const covers = erased.flatMap((item, i) => (item.black ? fillRect(frame, item, item.angle, '#000000') : left.has(i) ? fillRect(frame, item, item.angle, item.paper) : []));
  // A scanned line whose picture could not be changed is covered, or two would show.
  let area = erased.length;
  const kept = new Set(erased.flatMap((_, i) => left.get(i) ?? []));
  for (const item of job.items) {
    if (item.kind !== 'text') continue;
    for (const corners of item.replaces?.areas ?? []) {
      if (left.get(area++) !== 'picture') continue;
      covers.push(coverOf(frame, corners));
      kept.add('picture');
    }
  }
  const added = [covers.join('\n'), job.words.map((w) => writer.words(w, frame, resources)).join('\n'), await writer.items(job.items, frame, resources, faces, from.context)].filter(Boolean).join('\n');

  // The page as it was, inside one saved state, so nothing it left set reaches what is added.
  const { unclosed, unopened } = content.page;
  const encoder = new TextEncoder();
  const [open, close] = [encoder.encode('q\n'.repeat(1 + unopened)), encoder.encode(`\n${'Q\n'.repeat(1 + unclosed)}${added}\n`)];
  const all = new Uint8Array(open.length + bytes.length + close.length);
  all.set(open);
  all.set(bytes, open.length);
  all.set(close, open.length + bytes.length);
  page.set(PDFName.of('Contents'), context.register(context.flateStream(all)));
  page.set(PDFName.of('Resources'), resources.dict);
  return { cut: glyphs.size > 0 || areas.length > 0, left: kept };
}

const coverOf = (frame: Frame, corners: readonly Point[]): string => {
  const at = corners.map((p) => fromFrame(frame, p)).map((p) => `${p.x.toFixed(2)} ${p.y.toFixed(2)}`);
  return `q 1 g ${at[0]} m ${at.slice(1).map((p) => `${p} l`).join(' ')} h f Q`;
};

const pictureEmbedder = (doc: PDFDocument) => async ({ type, bytes }: { type: 'jpeg' | 'png'; bytes: Uint8Array }) => {
  const image = type === 'jpeg' ? await doc.embedJpg(bytes) : await doc.embedPng(bytes);
  await image.embed();
  return image.ref;
};

/** One page of a file by itself, without what `items` take off it: what the editor draws under them. */
export async function pageWithout(from: PDFDocument, index: number, job: PageJob, tools: Tools): Promise<Uint8Array> {
  const doc = await PDFDocument.create({ updateMetadata: false });
  const [page] = await doc.copyPages(from, [index]);
  doc.addPage(page);
  const bare = job.items.flatMap((i): Item[] => (i.kind === 'erase' ? [i] : i.kind === 'text' && i.replaces ? [{ ...i, text: '' }] : []));
  await writePage(doc, page!.node, { ...job, items: bare, words: [] }, new PageWriter(doc.context, tools, pictureEmbedder(doc)), new Map(), from);
  return doc.save({ updateFieldAppearances: false, useObjectStreams: false });
}

export interface SaveJob {
  edits: Edits;
  files: ReadonlyMap<string, SourceFile>;
  /** The file opened first: the others' pages are put into it, and it keeps its outline, form and details. */
  first: string;
  /** What to do to a page, asked for when its turn comes. */
  page: (page: EditedPage) => Promise<PageJob>;
  /** Letters each file's fonts have. */
  faces: ReadonlyMap<string, OwnFaces>;
  tools: Tools;
  onPage?: (done: number) => void;
  /** A page, counted from 1, where a line or a drawing runs through an erased area: it is covered there, not cut. */
  onCovered?: (page: number) => void;
}

export async function saveDocument({ edits, files, first, page: jobOf, faces, tools, onPage, onCovered }: SaveJob): Promise<Uint8Array> {
  const doc = await openDocument(files.get(first)!);
  const { context } = doc;
  const own = doc.getPages();
  await fillFields(doc, edits.fields);

  const others = new Map<string, PDFDocument>();
  for (const { source } of edits.pages) if (source !== first && !others.has(source)) others.set(source, await openDocument(files.get(source)!));
  const brought = new Map<string, PDFPage>();
  for (const [source, other] of others) {
    const wanted = edits.pages.filter((p) => p.source === source);
    const copies = await doc.copyPages(other, wanted.map((p) => p.index));
    wanted.forEach((p, i) => brought.set(p.id, copies[i]!));
  }

  const writer = new PageWriter(context, tools, pictureEmbedder(doc));
  const pages: PDFPage[] = [];
  const cut = new Set<PDFRef>();
  for (const [i, edited] of edits.pages.entries()) {
    const page = brought.get(edited.id) ?? own[edited.index]!;
    pages.push(page);
    if (edited.turn) page.node.set(PDFName.of('Rotate'), PDFNumber.of(((((page.node.Rotate()?.asNumber() ?? 0) + edited.turn) % 360) + 360) % 360));
    const job = await jobOf(edited);
    if (isChanged(job)) {
      const done = await writePage(doc, page.node, job, writer, faces.get(edited.source) ?? new Map(), others.get(edited.source) ?? doc);
      if (done.cut) cut.add(page.ref);
      // Covered and still there, for whoever opens the file to get back. The page is drawn so on the screen, never saved.
      if (done.left.has('picture')) throw new Error(`page ${i + 1}: a picture could not be rewritten`);
      if (done.left.has('line')) onCovered?.(i + 1);
    }
    onPage?.(i + 1);
  }
  await writer.finish();
  await doc.flush();
  forgetReadings(context, doc.catalog, cut);

  if (pages.length !== own.length || pages.some((p, i) => p !== own[i])) orderPages(doc, own, pages);
  dropUnused(context);
  const { password, allowed, opensFreely } = files.get(first)!;
  if (password) {
    const may = (bit: number) => !allowed || allowed.has(bit);
    doc.encrypt({
      userPassword: opensFreely ? '' : password,
      ownerPassword: password,
      permissions: {
        printing: may(0x800) ? 'highResolution' : may(0x04) && 'lowResolution', modifying: may(0x08), copying: may(0x10), annotating: may(0x20),
        fillingForms: may(0x100), contentAccessibility: may(0x200), documentAssembly: may(0x400),
      },
    });
  }
  return doc.save({ updateFieldAppearances: false, addDefaultPage: false });
}

/** Gives the document these pages in this order, as one plain list. */
function orderPages(doc: PDFDocument, before: readonly PDFPage[], pages: readonly PDFPage[]): void {
  const { context, catalog } = doc;
  const list = context.nextRef();
  for (const { node } of pages) {
    // A page may take these from the group it was in, which goes.
    for (const key of ['Resources', 'MediaBox', 'CropBox', 'Rotate']) {
      const value = node.getInheritableAttribute(PDFName.of(key));
      if (value) node.set(PDFName.of(key), value);
    }
  }
  for (const { node } of pages) node.set(PDFName.Parent, list);
  context.assign(list, context.obj({ Type: 'Pages', Kids: pages.map((p) => p.ref), Count: pages.length }));
  catalog.set(PDFName.of('Pages'), list);
  // The numbers printed on the pages were given out in the old order.
  catalog.delete(PDFName.of('PageLabels'));
  // Links and the outline may still lead to a page that was taken out, which would keep it in the file.
  const kept = new Set(pages);
  for (const page of before) {
    if (kept.has(page)) continue;
    const notes = page.node.Annots();
    for (const note of notes?.asArray() ?? []) if (note instanceof PDFRef) context.delete(note);
    context.delete(page.ref);
  }
  const form = lookup(catalog, 'AcroForm', PDFDict);
  if (form) dropGone(form, 'Fields');
}

/** Takes references to nothing out of a form's list of fields, and out of theirs. */
function dropGone(owner: PDFDict, key: 'Fields' | 'Kids', depth = 0): void {
  const list = lookup(owner, key, PDFArray);
  if (!list || depth > 32) return;
  for (let i = list.size() - 1; i >= 0; i--) {
    const child = list.lookup(i);
    if (!child) {
      list.remove(i);
      continue;
    }
    if (!(child instanceof PDFDict) || !child.has(PDFName.of('Kids'))) continue;
    dropGone(child, 'Kids', depth + 1);
    if (lookup(child, 'Kids', PDFArray)?.size() === 0) list.remove(i);
  }
}

/** The lines a person can change on one page. */
export function linesOf(doc: PDFDocument, index: number, marks: PageMarks) {
  const { node } = doc.getPage(index);
  const frame = frameOf(node);
  const content = readContent(node, doc.context, marks);
  return { content, frame, ...(content.matched ? readLines(content, doc.context, frame) : { lines: [], faces: new Map() as OwnFaces }) };
}
