/** The formats the editor takes: how a file is recognised, what its tags can hold, and the engine that edits it. */
import { APE_FIELDS, apeEngine } from './ape';
import { ascii, startsWith } from './bytes';
import { comicEngine } from './comic';
import { epubEngine } from './epub';
import { flacEngine } from './flac';
import { heifEngine, jpegEngine, pngEngine, webpEngine } from './images';
import { LAYOUTS } from './fields';
import { matroskaEngine, MKV_FIELDS } from './matroska';
import { MOV_FIELDS, mp4Engine } from './mp4';
import { mp3Engine } from './mp3';
import { odfEngine, officeEngine } from './office';
import { oggEngine } from './ogg';
import { pdfEngine } from './pdf';
import { aiffEngine, wavEngine } from './riff';
import type { Engine, Family, FieldId, Source } from './types';
import { VORBIS_FIELDS } from './vorbis';
import { isZip } from './zip';

export type FormatId =
  | 'mp3' | 'aac' | 'flac' | 'ogg' | 'm4a' | 'wav' | 'aiff' | 'ape' | 'mp4' | 'mov' | 'mkv' | 'webm' | 'jpeg' | 'png' | 'webp' | 'heic' | 'epub' | 'cbz' | 'pdf' | 'office' | 'odf';

export interface Format {
  id: FormatId;
  family: Family;
  engine: Engine;
  fields: ReadonlySet<FieldId>;
  /** How covers are kept: `types` for front, back and the rest, `one` for a cover alone, or none at all. */
  pictures: 'types' | 'one' | 'none';
  /** Whether it holds tags by any name. */
  custom: boolean;
  /** Whether every tag can be removed at once. A book is not a valid book without some of them. */
  strip: boolean;
  /** Fields the format cannot be without. Emptying one leaves it as it was. */
  required: ReadonlySet<FieldId>;
  /** The MIME type a saved file gets when the original did not say. */
  mime: string;
}

const all = (family: Family, ...without: FieldId[]): FieldId[] => {
  const l = LAYOUTS[family];
  const order = [l.order, l.total, l.part, l.partTotal].filter((f): f is FieldId => Boolean(f));
  return [...l.shared, ...order, ...l.row, ...l.main, ...l.more].filter((f) => !without.includes(f));
};

const NO_ID3: FieldId[] = ['description', 'longDescription'];
const MP4_VIDEO = all('video', 'publisher', 'make', 'model', 'software');

const format = (id: FormatId, family: Family, engine: Engine, fields: readonly FieldId[], mime: string, rest: Partial<Pick<Format, 'pictures' | 'custom' | 'strip' | 'required'>> = {}): Format => ({
  id, family, engine, mime, fields: new Set(fields), pictures: 'none', custom: false, strip: true, required: new Set(), ...rest,
});

const TAGGED = { pictures: 'types', custom: true } as const;

export const FORMATS: Record<FormatId, Format> = {
  mp3: format('mp3', 'audio', mp3Engine, all('audio', ...NO_ID3), 'audio/mpeg', TAGGED),
  aac: format('aac', 'audio', mp3Engine, all('audio', ...NO_ID3), 'audio/aac', TAGGED),
  wav: format('wav', 'audio', wavEngine, all('audio', ...NO_ID3), 'audio/wav', TAGGED),
  aiff: format('aiff', 'audio', aiffEngine, all('audio', ...NO_ID3), 'audio/aiff', TAGGED),
  flac: format('flac', 'audio', flacEngine, VORBIS_FIELDS, 'audio/flac', TAGGED),
  ogg: format('ogg', 'audio', oggEngine, VORBIS_FIELDS, 'audio/ogg', TAGGED),
  ape: format('ape', 'audio', apeEngine, APE_FIELDS, 'application/octet-stream', { pictures: 'one', custom: true }),
  m4a: format('m4a', 'audio', mp4Engine, all('audio', 'rating'), 'audio/mp4', { pictures: 'one', custom: true }),
  mp4: format('mp4', 'video', mp4Engine, MP4_VIDEO, 'video/mp4', { pictures: 'one', custom: true }),
  mov: format('mov', 'video', mp4Engine, MOV_FIELDS, 'video/quicktime', { pictures: 'one', custom: true }),
  mkv: format('mkv', 'video', matroskaEngine, MKV_FIELDS, 'video/x-matroska', { pictures: 'one', custom: true }),
  webm: format('webm', 'video', matroskaEngine, MKV_FIELDS, 'video/webm', { custom: true }),
  jpeg: format('jpeg', 'image', jpegEngine, all('image'), 'image/jpeg'),
  png: format('png', 'image', pngEngine, all('image'), 'image/png', { custom: true }),
  webp: format('webp', 'image', webpEngine, all('image'), 'image/webp'),
  heic: format('heic', 'image', heifEngine, all('image'), 'image/heic'),
  epub: format('epub', 'book', epubEngine, all('book'), 'application/epub+zip', { pictures: 'one', strip: false, required: new Set(['title', 'language']) }),
  cbz: format('cbz', 'comic', comicEngine, all('comic'), 'application/vnd.comicbook+zip'),
  pdf: format('pdf', 'document', pdfEngine, ['title', 'artist', 'subject', 'keywords', 'date', 'modified', 'software', 'producer', 'copyright'], 'application/pdf', { custom: true }),
  office: format('office', 'document', officeEngine, all('document', 'software', 'producer', 'copyright'), 'application/octet-stream'),
  odf: format('odf', 'document', odfEngine, all('document', 'software', 'producer', 'copyright', 'company', 'manager', 'category'), 'application/octet-stream'),
};

const extensionOf = (name: string): string => /\.([a-z0-9]+)$/i.exec(name)?.[1]?.toLowerCase() ?? '';

const OFFICE = new Set(['docx', 'docm', 'dotx', 'dotm', 'xlsx', 'xlsm', 'xltx', 'pptx', 'pptm', 'potx', 'ppsx']);
const ODF = new Set(['odt', 'ods', 'odp', 'odg', 'ott', 'ots', 'otp']);

/** What a file is, from its first bytes, with its name to tell apart the formats that begin the same. Null when it is not taken. */
export async function detectFormat(src: Source, name: string): Promise<Format | null> {
  const head = await src.read(0, 64);
  const ext = extensionOf(name);
  if (startsWith(head, 'fLaC')) return FORMATS.flac;
  if (startsWith(head, 'OggS')) return FORMATS.ogg;
  if (startsWith(head, 'RIFF') && startsWith(head, 'WAVE', 8)) return FORMATS.wav;
  if (startsWith(head, 'RF64')) return FORMATS.wav;
  if (startsWith(head, 'RIFF') && startsWith(head, 'WEBP', 8)) return FORMATS.webp;
  if (startsWith(head, 'FORM') && (startsWith(head, 'AIFF', 8) || startsWith(head, 'AIFC', 8))) return FORMATS.aiff;
  if (startsWith(head, 'wvpk') || startsWith(head, 'MAC ') || startsWith(head, 'TTA1') || startsWith(head, 'MPCK') || startsWith(head, 'MP+')) return FORMATS.ape;
  if (startsWith(head, [0x1a, 0x45, 0xdf, 0xa3])) return new RegExp('webm').test(ascii(head, 0, 64)) ? FORMATS.webm : FORMATS.mkv;
  if (startsWith(head, [0xff, 0xd8, 0xff])) return FORMATS.jpeg;
  if (startsWith(head, [0x89, 0x50, 0x4e, 0x47])) return FORMATS.png;
  if (startsWith(head, 'ftyp', 4)) {
    const brands = ascii(head, 8, 24);
    if (/^(heic|heix|heim|heis|mif1|msf1|avif|avis)/.test(brands)) return FORMATS.heic;
    if (brands.startsWith('qt  ')) return FORMATS.mov;
    return /^M4[AB]/.test(brands) || ['m4a', 'm4b', 'm4r'].includes(ext) ? FORMATS.m4a : FORMATS.mp4;
  }
  if (['moov', 'mdat', 'wide', 'free', 'skip'].includes(ascii(head, 4, 4)) && ext === 'mov') return FORMATS.mov;
  if (isZip(head)) {
    if (ext === 'epub' || startsWith(head, 'mimetypeapplication/epub+zip', 30)) return FORMATS.epub;
    if (ext === 'cbz') return FORMATS.cbz;
    if (OFFICE.has(ext)) return FORMATS.office;
    if (ODF.has(ext) || startsWith(head, 'mimetypeapplication/vnd.oasis', 30)) return FORMATS.odf;
    return null;
  }
  if (startsWith(await src.read(0, 1024), '%PDF-') || ext === 'pdf') return FORMATS.pdf;
  if (startsWith(head, 'ID3')) return ext === 'flac' ? FORMATS.flac : ext === 'aac' ? FORMATS.aac : ['tta', 'ape', 'wv', 'mpc'].includes(ext) ? null : FORMATS.mp3;
  if (head[0] === 0xff && (head[1]! & 0xf6) === 0xf0) return FORMATS.aac;
  if (head[0] === 0xff && (head[1]! & 0xe0) === 0xe0) return FORMATS.mp3;
  // Some MP3s start with a stretch of nothing, so the name decides.
  return ext === 'mp3' ? FORMATS.mp3 : null;
}
