/**
 * Pictures: JPEG, PNG, WebP, HEIC and AVIF. The tags sit beside the compressed picture in every one, so an edit never
 * decodes it and costs no quality.
 */
import { ascii, concat, crc32, fromLatin1, fromUtf8, imageSize, isLatin1, latin1, readExact, startsWith, u16be, u32be, u32le, utf8, view, webpSize } from './bytes';
import { unzlibSync } from 'fflate';
import { exifSize } from './exif';
import { dropIptc, editPhoto, readIptc, readPhoto, type PhotoBlocks } from './photo-tags';
import { MetadataError, type CustomTag, type Engine, type FieldId, type Fields, type Part, type Source } from './types';

const tagsOf = (fields: Fields, custom: CustomTag[] = []) => ({ fields, custom, pictures: [] });

/* JPEG. */

interface Segment {
  marker: number;
  data: Uint8Array;
}

const EXIF_HEAD = 'Exif\0\0';
const XMP_HEAD = 'http://ns.adobe.com/xap/1.0/\0';
const XMP_MORE = 'http://ns.adobe.com/xmp/extension/\0';
const [APP0, APP1, APP2, APP13, APP14, COMMENT, SCAN] = [0xe0, 0xe1, 0xe2, 0xed, 0xee, 0xfe, 0xda] as const;

async function jpegSegments(src: Source): Promise<{ segments: Segment[]; scan: number }> {
  if (!startsWith(await src.read(0, 2), [0xff, 0xd8])) throw new MetadataError('damaged', 'no JPEG start');
  const segments: Segment[] = [];
  let at = 2;
  for (;;) {
    const head = await readExact(src, at, at + 4);
    if (head[0] !== 0xff) throw new MetadataError('damaged', `marker at ${at}`);
    if (head[1] === 0xff) {
      at++;
      continue;
    }
    if (head[1] === SCAN || head[1] === 0xd9) return { segments, scan: at };
    const size = view(head).getUint16(2);
    segments.push({ marker: head[1]!, data: await readExact(src, at + 4, at + 2 + size) });
    at += 2 + size;
  }
}

function jpegBlocks(segments: readonly Segment[]): PhotoBlocks & { iptc: Uint8Array | null; comment: string } {
  const app1 = (head: string) => segments.find((s) => s.marker === APP1 && startsWith(s.data, head))?.data.slice(head.length) ?? null;
  const xmp = app1(XMP_HEAD);
  const comment = segments.find((s) => s.marker === COMMENT);
  return {
    exif: app1(EXIF_HEAD),
    xmp: xmp && fromUtf8(xmp),
    iptc: segments.find((s) => s.marker === APP13)?.data ?? null,
    comment: comment ? fromUtf8(comment.data).replace(/\0+$/, '') : '',
  };
}

function segment(marker: number, head: string, data: Uint8Array): Uint8Array {
  const body = concat([latin1(head), data]);
  if (body.length > 65533) throw new MetadataError('too-large', 'a JPEG segment holds 64 KB');
  return concat([Uint8Array.of(0xff, marker), u16be(body.length + 2), body]);
}

/** Where the picture's data ends: some phones add a video, or a second picture with its own tags, after it. */
function jpegEnd(b: Uint8Array, scan: number): number {
  let at = scan;
  while (at + 1 < b.length) {
    if (b[at] !== 0xff) {
      at = b.indexOf(0xff, at);
      if (at === -1) return b.length;
      continue;
    }
    const m = b[at + 1]!;
    if (m === 0xd9) return at + 2;
    if (m === 0xff) at++;
    else if (m === 0 || (m >= 0xd0 && m <= 0xd7)) at += 2;
    else at += 2 + ((b[at + 2]! << 8) | b[at + 3]!);
  }
  return b.length;
}

export const jpegEngine: Engine = {
  async read(src) {
    const { segments } = await jpegSegments(src);
    const blocks = jpegBlocks(segments);
    const { fields, info } = readPhoto(blocks, { ...(blocks.iptc ? readIptc(blocks.iptc) : {}), ...(blocks.comment ? { comment: blocks.comment } : {}) });
    const frame = segments.find((s) => s.marker >= 0xc0 && s.marker <= 0xcf && ![0xc4, 0xc8, 0xcc].includes(s.marker));
    const size = frame ? { width: view(frame.data).getUint16(3), height: view(frame.data).getUint16(1) } : {};
    return { tags: tagsOf(fields), info: { ...size, ...info, format: ['JPEG', blocks.exif && 'EXIF', blocks.xmp && 'XMP', blocks.iptc && 'IPTC'].filter(Boolean).join(', ') } };
  },
  async write(src, edit) {
    const { segments, scan } = await jpegSegments(src);
    const strip = Boolean(edit.strip);
    const next = editPhoto(jpegBlocks(segments), edit.fields, strip);
    const out: Part[] = [Uint8Array.of(0xff, 0xd8)];
    const rest: Part[] = [];
    for (const s of segments) {
      const raw = concat([Uint8Array.of(0xff, s.marker), u16be(s.data.length + 2), s.data]);
      if (s.marker === APP0 && !rest.length && startsWith(s.data, 'JFIF')) out.push(raw);
      else if (s.marker === APP1 && (startsWith(s.data, EXIF_HEAD) || startsWith(s.data, XMP_HEAD))) continue;
      else if (strip) {
        // Colour is part of the picture; every other application segment and comment is about it.
        const colour = (s.marker === APP2 && startsWith(s.data, 'ICC_PROFILE')) || s.marker === APP14;
        if ((s.marker >= APP0 && s.marker <= 0xef && !colour) || s.marker === COMMENT) continue;
        rest.push(raw);
      } else if (s.marker === APP13) {
        const data = dropIptc(s.data, edit.fields);
        rest.push(concat([Uint8Array.of(0xff, APP13), u16be(data.length + 2), data]));
      } else if (s.marker === COMMENT && edit.fields.comment !== undefined) continue;
      else if (s.marker === APP1 && startsWith(s.data, XMP_MORE) && !next.xmp) continue;
      else rest.push(raw);
    }
    if (next.exif) out.push(segment(APP1, EXIF_HEAD, next.exif));
    if (next.xmp) out.push(segment(APP1, XMP_HEAD, utf8(next.xmp)));
    const end = strip ? scan + jpegEnd(await src.read(scan, src.size), 0) : src.size;
    return [...out, ...rest, { start: scan, end }];
  },
};

/* PNG. */

interface PngChunk {
  type: string;
  start: number;
  size: number;
}

async function pngChunks(src: Source): Promise<PngChunk[]> {
  if (!startsWith(await src.read(0, 4), [0x89, 0x50, 0x4e, 0x47])) throw new MetadataError('damaged', 'no PNG start');
  const out: PngChunk[] = [];
  let at = 8;
  while (at + 12 <= src.size) {
    const head = await src.read(at, at + 8);
    const chunk = { type: ascii(head, 4, 4), start: at, size: view(head).getUint32(0) };
    if (at + 12 + chunk.size > src.size) throw new MetadataError('damaged', chunk.type);
    out.push(chunk);
    at += 12 + chunk.size;
    if (chunk.type === 'IEND') break;
  }
  return out;
}

const PNG_TEXT: Partial<Record<FieldId, string>> = { title: 'Title', artist: 'Author', description: 'Description', copyright: 'Copyright', software: 'Software', comment: 'Comment' };
const PNG_XMP = 'XML:com.adobe.xmp';
const pngField = (key: string): FieldId | null => (Object.entries(PNG_TEXT) as [FieldId, string][]).find(([, k]) => k.toLowerCase() === key.toLowerCase())?.[0] ?? null;

function readPngText(type: string, b: Uint8Array): CustomTag | null {
  const stop = b.indexOf(0);
  if (stop < 1) return null;
  const key = fromLatin1(b.subarray(0, stop));
  try {
    if (type === 'tEXt') return { key, value: fromLatin1(b.subarray(stop + 1)) };
    if (type === 'zTXt') return { key, value: fromLatin1(unzlibSync(b.subarray(stop + 2))) };
    const packed = b[stop + 1] === 1;
    const lang = b.indexOf(0, stop + 3);
    const translated = b.indexOf(0, lang + 1);
    const data = b.subarray(translated + 1);
    return { key, value: fromUtf8(packed ? unzlibSync(data) : data) };
  } catch {
    return null;
  }
}

function pngChunk(type: string, data: Uint8Array): Uint8Array {
  const body = concat([latin1(type), data]);
  return concat([u32be(data.length), body, u32be(crc32(body))]);
}

function pngText(key: string, value: string): Uint8Array {
  // A keyword is 1 to 79 characters of Latin-1.
  const name = concat([latin1(key.trim()).subarray(0, 79), Uint8Array.of(0)]);
  if (isLatin1(value) && key !== PNG_XMP) return pngChunk('tEXt', concat([name, latin1(value)]));
  return pngChunk('iTXt', concat([name, new Uint8Array(4), utf8(value)]));
}

const isPngText = (c: PngChunk): boolean => c.type === 'tEXt' || c.type === 'zTXt' || c.type === 'iTXt';
/** Image tools keep a copy of other tags under these names. It is neither shown nor carried into an edit. */
const isProfile = (key: string): boolean => /^Raw profile type /i.test(key);

async function pngTags(src: Source, chunks: readonly PngChunk[]) {
  const data = (c: PngChunk) => readExact(src, c.start + 8, c.start + 8 + c.size);
  const texts = new Map<PngChunk, CustomTag>();
  for (const c of chunks.filter(isPngText)) {
    const t = readPngText(c.type, await data(c));
    if (t) texts.set(c, t);
  }
  const exif = chunks.find((c) => c.type === 'eXIf');
  const xmp = [...texts.values()].find((t) => t.key === PNG_XMP);
  return { texts, blocks: { exif: exif ? await data(exif) : null, xmp: xmp?.value ?? null } satisfies PhotoBlocks };
}

export const pngEngine: Engine = {
  async read(src) {
    const chunks = await pngChunks(src);
    const { texts, blocks } = await pngTags(src, chunks);
    const own: Fields = {};
    const custom: CustomTag[] = [];
    for (const t of texts.values()) {
      const field = pngField(t.key);
      if (field) own[field] = t.value;
      else if (t.key !== PNG_XMP && !isProfile(t.key)) custom.push(t);
    }
    const { fields, info } = readPhoto(blocks, own);
    const size = imageSize(await src.read(0, 32)) ?? {};
    return { tags: tagsOf(fields, custom), info: { ...size, ...info, format: ['PNG', blocks.exif && 'EXIF', blocks.xmp && 'XMP'].filter(Boolean).join(', ') } };
  },
  async write(src, edit) {
    const chunks = await pngChunks(src);
    const { texts, blocks } = await pngTags(src, chunks);
    const strip = Boolean(edit.strip);
    // Words have a place of their own in a PNG. EXIF and XMP get them only when the file has either already.
    const words = Object.keys(PNG_TEXT);
    const both = !strip && Boolean(blocks.exif || blocks.xmp);
    const next = editPhoto(blocks, Object.fromEntries(Object.entries(edit.fields).filter(([f]) => both || !words.includes(f))), strip);
    const added: Uint8Array[] = [];
    for (const [field, key] of Object.entries(PNG_TEXT) as [FieldId, string][]) if (edit.fields[field]) added.push(pngText(key, edit.fields[field]!));
    for (const t of edit.custom ?? []) if (t.key.trim() && t.value) added.push(pngText(t.key, t.value));
    if (next.xmp) added.push(pngText(PNG_XMP, next.xmp));
    if (next.exif) added.push(pngChunk('eXIf', next.exif));
    const out: Part[] = [{ start: 0, end: 8 }];
    for (const c of chunks) {
      const t = texts.get(c);
      const field = t && pngField(t.key);
      const gone =
        c.type === 'eXIf' ||
        (isPngText(c) && (strip || !t || t.key === PNG_XMP || isProfile(t.key) || (field ? edit.fields[field] !== undefined : Boolean(edit.custom)))) ||
        (strip && c.type === 'tIME');
      if (!gone) out.push({ start: c.start, end: c.start + 12 + c.size });
      if (c.type === 'IHDR') out.push(...added);
    }
    return out;
  },
};

/* WebP. */

interface RiffChunk {
  id: string;
  start: number;
  size: number;
}

const [WEBP_XMP, WEBP_EXIF, WEBP_ALPHA] = [0x04, 0x08, 0x10] as const;

async function webpChunks(src: Source): Promise<RiffChunk[]> {
  const head = await src.read(0, 12);
  if (!startsWith(head, 'RIFF') || !startsWith(head, 'WEBP', 8)) throw new MetadataError('damaged', 'no WebP start');
  const out: RiffChunk[] = [];
  let at = 12;
  while (at + 8 <= src.size) {
    const h = await src.read(at, at + 8);
    const size = Math.min(view(h).getUint32(4, true), src.size - at - 8);
    out.push({ id: ascii(h, 0, 4), start: at, size });
    at += 8 + size + (size & 1);
  }
  return out;
}

async function webpBlocks(src: Source, chunks: readonly RiffChunk[]): Promise<PhotoBlocks> {
  const data = async (id: string) => {
    const c = chunks.find((x) => x.id === id);
    return c ? readExact(src, c.start + 8, c.start + 8 + c.size) : null;
  };
  const exif = await data('EXIF');
  const xmp = await data('XMP ');
  return { exif: exif && (startsWith(exif, EXIF_HEAD) ? exif.slice(6) : exif), xmp: xmp && fromUtf8(xmp) };
}

export const webpEngine: Engine = {
  async read(src) {
    const blocks = await webpBlocks(src, await webpChunks(src));
    const { fields, info } = readPhoto(blocks);
    return { tags: tagsOf(fields), info: { ...(webpSize(await src.read(0, 32)) ?? {}), ...info, format: ['WebP', blocks.exif && 'EXIF', blocks.xmp && 'XMP'].filter(Boolean).join(', ') } };
  },
  async write(src, edit) {
    const chunks = await webpChunks(src);
    const next = editPhoto(await webpBlocks(src, chunks), edit.fields, Boolean(edit.strip));
    const start = await src.read(0, 32);
    const size = webpSize(start);
    if (!size) throw new MetadataError('damaged', 'no picture size');
    const old = chunks.find((c) => c.id === 'VP8X');
    // A plain file has no header to say that tags follow, so it gets the extended one.
    const lossless = chunks[0]?.id === 'VP8L' && (view(start).getUint32(21, true) >>> 28) & 1;
    let flags = old ? (await readExact(src, old.start + 8, old.start + 9))[0]! : lossless ? WEBP_ALPHA : 0;
    flags = (flags & ~(WEBP_XMP | WEBP_EXIF)) | (next.exif ? WEBP_EXIF : 0) | (next.xmp ? WEBP_XMP : 0);
    const chunk = (id: string, data: Uint8Array) => concat([latin1(id), u32le(data.length), data, new Uint8Array(data.length & 1)]);
    const out: Part[] = [];
    if (old || flags) {
      const [w, h] = [size.width - 1, size.height - 1];
      out.push(chunk('VP8X', Uint8Array.of(flags, 0, 0, 0, w & 255, (w >> 8) & 255, w >> 16, h & 255, (h >> 8) & 255, h >> 16)));
    }
    for (const c of chunks) {
      if (['VP8X', 'EXIF', 'XMP '].includes(c.id)) continue;
      out.push({ start: c.start, end: c.start + 8 + c.size }, new Uint8Array(c.size & 1));
    }
    if (next.exif) out.push(chunk('EXIF', next.exif));
    if (next.xmp) out.push(chunk('XMP ', utf8(next.xmp)));
    const total = out.reduce((n, p) => n + (p instanceof Uint8Array ? p.length : p.end - p.start), 4);
    return [concat([latin1('RIFF'), u32le(total), latin1('WEBP')]), ...out];
  },
};

/* HEIC and AVIF: a table of items, some of which are tags. New tags take the old ones' place, or go at the end. */

interface Extent {
  offset: number;
  length: number;
  /** Where the table keeps these numbers, to write new ones over them. */
  baseAt: number;
  offsetAt: number;
  lengthAt: number;
}

interface HeifMap {
  exif: Extent | null;
  xmp: Extent | null;
  sizes: { offset: number; length: number; base: number };
  width: number;
  height: number;
  avif: boolean;
}

async function heifMap(src: Source): Promise<HeifMap> {
  let at = 0;
  let meta: { start: number; b: Uint8Array } | null = null;
  let avif = false;
  while (at + 8 <= src.size && !meta) {
    const head = await src.read(at, at + 16);
    const type = ascii(head, 4, 4);
    let size = view(head).getUint32(0);
    if (size === 1) size = view(head).getUint32(8) * 2 ** 32 + view(head).getUint32(12);
    if (size === 0) size = src.size - at;
    if (size < 8) break;
    if (type === 'ftyp') avif = ascii(head, 8, 4).startsWith('avi');
    if (type === 'meta') meta = { start: at, b: await readExact(src, at, at + size) };
    at += size;
  }
  if (!meta) throw new MetadataError('damaged', 'no item table');
  const { b, start } = meta;
  const v = view(b);
  const boxes = (from: number, to: number) => {
    const list: { type: string; body: number; end: number }[] = [];
    for (let p = from; p + 8 <= to; ) {
      const size = v.getUint32(p) || to - p;
      if (size < 8) break;
      list.push({ type: ascii(b, p + 4, 4), body: p + 8, end: Math.min(to, p + size) });
      p += size;
    }
    return list;
  };
  const top = boxes(12, b.length);
  let exifId = -1;
  let xmpId = -1;
  const iinf = top.find((x) => x.type === 'iinf');
  if (iinf) {
    for (const e of boxes(iinf.body + (b[iinf.body] === 0 ? 6 : 8), iinf.end)) {
      const version = b[e.body]!;
      if (e.type !== 'infe' || version < 2) continue;
      const wide = version === 3;
      const id = wide ? v.getUint32(e.body + 4) : v.getUint16(e.body + 4);
      const p = e.body + (wide ? 10 : 8);
      const kind = ascii(b, p, 4);
      if (kind === 'Exif') exifId = id;
      else if (kind === 'mime' && fromLatin1(b.subarray(p + 4, e.end)).includes('rdf+xml')) xmpId = id;
    }
  }
  const map: HeifMap = { exif: null, xmp: null, sizes: { offset: 0, length: 0, base: 0 }, width: 0, height: 0, avif };
  const iloc = top.find((x) => x.type === 'iloc');
  if (iloc) {
    const version = b[iloc.body]!;
    const sizes = { offset: b[iloc.body + 4]! >> 4, length: b[iloc.body + 4]! & 15, base: b[iloc.body + 5]! >> 4 };
    const index = version ? b[iloc.body + 5]! & 15 : 0;
    map.sizes = sizes;
    const num = (p: number, size: number) => (size === 8 ? v.getUint32(p) * 2 ** 32 + v.getUint32(p + 4) : size === 4 ? v.getUint32(p) : 0);
    let p = iloc.body + 6;
    const count = version < 2 ? v.getUint16(p) : v.getUint32(p);
    p += version < 2 ? 2 : 4;
    for (let i = 0; i < count && p < iloc.end; i++) {
      const id = version < 2 ? v.getUint16(p) : v.getUint32(p);
      p += version < 2 ? 2 : 4;
      const method = version ? v.getUint16(p) & 15 : 0;
      p += version ? 2 : 0;
      p += 2;
      const baseAt = p;
      const base = num(p, sizes.base);
      p += sizes.base;
      const extents = v.getUint16(p);
      p += 2;
      const offsetAt = p + index;
      if ((id === exifId || id === xmpId) && extents === 1 && method === 0) {
        const extent = { offset: base + num(offsetAt, sizes.offset), length: num(offsetAt + sizes.offset, sizes.length), baseAt: start + baseAt, offsetAt: start + offsetAt, lengthAt: start + offsetAt + sizes.offset };
        if (id === exifId) map.exif = extent;
        else map.xmp = extent;
      }
      p += extents * (index + sizes.offset + sizes.length);
    }
  }
  const iprp = top.find((x) => x.type === 'iprp');
  const ipco = iprp && boxes(iprp.body, iprp.end).find((x) => x.type === 'ipco');
  // The picture itself is the largest size listed: a phone also lists its tiles and its thumbnail.
  for (const x of ipco ? boxes(ipco.body, ipco.end) : []) {
    if (x.type !== 'ispe') continue;
    const [w, h] = [v.getUint32(x.body + 4), v.getUint32(x.body + 8)];
    if (w * h > map.width * map.height) [map.width, map.height] = [w, h];
  }
  return map;
}

/** An EXIF item: how far the TIFF data is from its own fourth byte, then usually "Exif" and two zeros. */
async function heifBlocks(src: Source, map: HeifMap): Promise<PhotoBlocks & { lead: Uint8Array }> {
  const item = map.exif && (await readExact(src, map.exif.offset, map.exif.offset + map.exif.length));
  const skip = item && item.length > 8 ? 4 + view(item).getUint32(0) : 0;
  const xmp = map.xmp && (await readExact(src, map.xmp.offset, map.xmp.offset + map.xmp.length));
  return { exif: item && skip ? item.slice(skip) : null, lead: item && skip ? item.slice(0, skip) : new Uint8Array(4), xmp: xmp && fromUtf8(xmp).replace(/\0+$/, '') };
}

const EMPTY_TIFF = Uint8Array.of(0x49, 0x49, 42, 0, 8, 0, 0, 0, 0, 0, 0, 0, 0, 0);
const EMPTY_XMP = '<x:xmpmeta xmlns:x="adobe:ns:meta/"><rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"/></x:xmpmeta>';

export const heifEngine: Engine = {
  async read(src) {
    const map = await heifMap(src);
    const blocks = await heifBlocks(src, map);
    const { fields, info, exif } = readPhoto(blocks);
    const size = map.width ? { width: map.width, height: map.height } : ((exif && exifSize(exif)) ?? {});
    return { tags: tagsOf(fields), info: { ...size, ...info, format: [map.avif ? 'AVIF' : 'HEIC', blocks.exif && 'EXIF', blocks.xmp && 'XMP'].filter(Boolean).join(', ') } };
  },
  async write(src, edit) {
    const map = await heifMap(src);
    const blocks = await heifBlocks(src, map);
    const next = editPhoto({ exif: blocks.exif, xmp: map.xmp ? blocks.xmp : null }, edit.fields, Boolean(edit.strip));
    if (!map.exif && Object.values(edit.fields).some(Boolean)) throw new MetadataError('no-room', 'no EXIF item');
    const jobs: [Extent, Uint8Array][] = [];
    if (map.exif) jobs.push([map.exif, concat([blocks.lead, next.exif ?? EMPTY_TIFF])]);
    if (map.xmp) jobs.push([map.xmp, utf8(next.xmp ?? EMPTY_XMP)]);

    const patches: { at: number; data: Uint8Array }[] = [];
    const tail: Uint8Array[] = [];
    let end = src.size;
    const put = (at: number, size: number, n: number) => {
      if (size === 4 && n > 0xffffffff) throw new MetadataError('layout', 'offset past 4 GB');
      if (size) patches.push({ at, data: size === 8 ? concat([u32be(Math.floor(n / 2 ** 32)), u32be(n >>> 0)]) : u32be(n) });
    };
    for (const [extent, data] of jobs) {
      const padded = new Uint8Array(extent.length);
      if (data.length <= extent.length) {
        padded.set(data);
        patches.push({ at: extent.offset, data: padded });
      } else {
        // The old copy is blanked, so a place taken out of a photo is not still in the file.
        patches.push({ at: extent.offset, data: padded });
        const { offset, base } = map.sizes;
        if (!offset && !base) throw new MetadataError('layout', 'no offsets');
        put(extent.baseAt, base, offset ? 0 : end + 8);
        put(extent.offsetAt, offset, end + 8);
        tail.push(concat([u32be(data.length + 8), latin1('mdat'), data]));
        end += data.length + 8;
      }
      put(extent.lengthAt, map.sizes.length, data.length);
    }
    const out: Part[] = [];
    let at = 0;
    for (const p of patches.sort((a, b) => a.at - b.at)) {
      out.push({ start: at, end: p.at }, p.data);
      at = p.at + p.data.length;
    }
    return [...out, { start: at, end: src.size }, ...tail];
  },
};

