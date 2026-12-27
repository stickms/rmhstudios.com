/**
 * ID3v2, the tag MP3, WAV and AIFF files carry. Reads 2.2, 2.3 and 2.4; writes 2.3 or 2.4. Frames the editor has no
 * field for are carried over byte for byte, and re-encoded only when the tag changes version.
 */
import { unzlibSync } from 'fflate';
import { concat, fromLatin1, fromUtf16, fromUtf8, isLatin1, joinValues, latin1, sniffImage, splitPair, splitValues, startsWith, u32be, utf16, utf8 } from './bytes';
import { GENRES } from './genres';
import { MetadataError, type CustomTag, type FieldId, type Picture, type TagEdit, type Tags, type WriteOptions } from './types';

export type Id3Version = 2 | 3 | 4;

export interface Frame {
  id: string;
  data: Uint8Array;
  /** A frame that cannot be unpacked (encrypted). It is copied only into a tag of the same version. */
  opaque?: { flags: number; version: Id3Version };
}

export interface Id3Tag {
  version: Id3Version;
  frames: Frame[];
  /** The bytes the tag takes at the start of its data, header, padding and footer included. */
  size: number;
}

const FROM_22: Record<string, string> = {
  BUF: 'RBUF', CNT: 'PCNT', COM: 'COMM', CRA: 'AENC', ETC: 'ETCO', GEO: 'GEOB', IPL: 'IPLS', MCI: 'MCDI', MLL: 'MLLT', PIC: 'APIC',
  POP: 'POPM', REV: 'RVRB', SLT: 'SYLT', STC: 'SYTC', TAL: 'TALB', TBP: 'TBPM', TCM: 'TCOM', TCO: 'TCON', TCP: 'TCMP', TCR: 'TCOP',
  TDA: 'TDAT', TDY: 'TDLY', TEN: 'TENC', TFT: 'TFLT', TIM: 'TIME', TKE: 'TKEY', TLA: 'TLAN', TLE: 'TLEN', TMT: 'TMED', TOA: 'TOPE',
  TOF: 'TOFN', TOL: 'TOLY', TOR: 'TORY', TOT: 'TOAL', TP1: 'TPE1', TP2: 'TPE2', TP3: 'TPE3', TP4: 'TPE4', TPA: 'TPOS', TPB: 'TPUB',
  TRC: 'TSRC', TRD: 'TRDA', TRK: 'TRCK', TS2: 'TSO2', TSA: 'TSOA', TSC: 'TSOC', TSI: 'TSIZ', TSP: 'TSOP', TSS: 'TSSE', TST: 'TSOT',
  TT1: 'TIT1', TT2: 'TIT2', TT3: 'TIT3', TXT: 'TEXT', TXX: 'TXXX', TYE: 'TYER', UFI: 'UFID', ULT: 'USLT', WAF: 'WOAF', WAR: 'WOAR',
  WAS: 'WOAS', WCM: 'WCOM', WCP: 'WCOP', WPB: 'WPUB', WXX: 'WXXX',
};

/** Fields held by one text frame each. */
const TEXT_FRAMES: Partial<Record<FieldId, string>> = {
  title: 'TIT2', artist: 'TPE1', album: 'TALB', albumArtist: 'TPE2', genre: 'TCON', composer: 'TCOM', lyricist: 'TEXT', conductor: 'TPE3',
  remixer: 'TPE4', grouping: 'TIT1', bpm: 'TBPM', key: 'TKEY', publisher: 'TPUB', isrc: 'TSRC', language: 'TLAN', copyright: 'TCOP',
  encodedBy: 'TENC', discSubtitle: 'TSST', titleSort: 'TSOT', artistSort: 'TSOP', albumSort: 'TSOA', albumArtistSort: 'TSO2',
  composerSort: 'TSOC',
};

/** Fields held by a `TXXX` frame, by its description. The first name is written; every name is read. */
const USER_FRAMES: Partial<Record<FieldId, readonly string[]>> = {
  catalog: ['CATALOGNUMBER', 'CATALOG NUMBER', 'CATALOG'],
  barcode: ['BARCODE', 'UPC'],
  narrator: ['NARRATOR', 'NARRATEDBY'],
  series: ['SERIES'],
  seriesIndex: ['SERIES-PART', 'SERIES PART'],
};

const MULTI: ReadonlySet<FieldId> = new Set(['artist', 'albumArtist', 'genre', 'composer', 'lyricist', 'remixer', 'conductor']);
/** Frames a named field covers, or that another part of the tag repeats, so they are not listed among the custom tags. */
const KNOWN_TEXT = new Set([...Object.values(TEXT_FRAMES), 'TRCK', 'TPOS', 'TDRC', 'TYER', 'TDAT', 'TIME', 'TDOR', 'TORY', 'TCMP', 'TMOO', 'TXXX', 'TIPL', 'TMCL']);

const syncsafe = (b: Uint8Array, at: number): number =>
  ((b[at]! & 127) << 21) | ((b[at + 1]! & 127) << 14) | ((b[at + 2]! & 127) << 7) | (b[at + 3]! & 127);
const toSyncsafe = (n: number): Uint8Array => Uint8Array.of((n >>> 21) & 127, (n >>> 14) & 127, (n >>> 7) & 127, n & 127);
const size32 = (b: Uint8Array, at: number): number => ((b[at]! << 24) | (b[at + 1]! << 16) | (b[at + 2]! << 8) | b[at + 3]!) >>> 0;

function removeUnsync(b: Uint8Array): Uint8Array {
  const out = new Uint8Array(b.length);
  let n = 0;
  for (let i = 0; i < b.length; i++) {
    out[n++] = b[i]!;
    if (b[i] === 0xff && b[i + 1] === 0) i++;
  }
  return out.subarray(0, n);
}

/** The whole tag's length from its first 10 bytes, or 0 when they are not an ID3v2 header. */
export function id3Size(head: Uint8Array): number {
  if (!startsWith(head, 'ID3') || head.length < 10 || head[3]! < 2 || head[3]! > 4) return 0;
  return 10 + syncsafe(head, 6) + (head[3] === 4 && head[5]! & 0x10 ? 10 : 0);
}

const FRAME_ID = /^[A-Z][A-Z0-9]{3}$/;

/** Some writers (old iTunes) put plain sizes in 2.4 tags. True when plain sizes lead from frame to frame and syncsafe ones do not. */
function plainSizes(body: Uint8Array): boolean {
  const follow = (read: (b: Uint8Array, at: number) => number): boolean => {
    let at = 0;
    while (at + 10 <= body.length && body[at] !== 0) {
      if (!FRAME_ID.test(fromLatin1(body.subarray(at, at + 4)))) return false;
      at += 10 + read(body, at + 4);
    }
    return at <= body.length;
  };
  return !follow(syncsafe) && follow(size32);
}

function parseFrames(body: Uint8Array, version: Id3Version): Frame[] {
  const frames: Frame[] = [];
  const plain = version === 4 && plainSizes(body);
  let at = 0;
  const head = version === 2 ? 6 : 10;
  while (at + head <= body.length && body[at] !== 0) {
    const raw = fromLatin1(body.subarray(at, at + (version === 2 ? 3 : 4)));
    if (version === 2 ? !/^[A-Z][A-Z0-9]{2}$/.test(raw) : !/^[A-Z][A-Z0-9 ]{3}$/.test(raw)) break;
    const size = version === 2 ? (body[at + 3]! << 16) | (body[at + 4]! << 8) | body[at + 5]! : version === 4 && !plain ? syncsafe(body, at + 4) : size32(body, at + 4);
    const flags = version === 2 ? 0 : (body[at + 8]! << 8) | body[at + 9]!;
    const start = at + head;
    if (start + size > body.length) break;
    at = start + size;
    let data: Uint8Array = body.slice(start, at);
    if (version === 2) {
      const id = FROM_22[raw];
      if (!id) continue;
      frames.push({ id, data: id === 'APIC' ? picture22(data) : data });
      continue;
    }
    const id = raw.trimEnd().length === 3 ? FROM_22[raw.trimEnd()] : raw;
    if (!id) continue;
    const [compressed, encrypted, grouped, unsynced, sized] =
      version === 3 ? [flags & 0x80, flags & 0x40, flags & 0x20, 0, 0] : [flags & 0x08, flags & 0x04, flags & 0x40, flags & 0x02, flags & 0x01];
    if (encrypted) {
      frames.push({ id, data, opaque: { flags, version } });
      continue;
    }
    if (version === 3) data = data.subarray((compressed ? 4 : 0) + (grouped ? 1 : 0));
    else {
      data = data.subarray((grouped ? 1 : 0) + (sized ? 4 : 0));
      if (unsynced) data = removeUnsync(data);
    }
    if (compressed) {
      try {
        data = unzlibSync(data);
      } catch {
        continue;
      }
    }
    if (data.length) frames.push({ id, data });
  }
  return frames;
}

/** A 2.2 picture names its type in three letters; later versions use a MIME type. */
function picture22(b: Uint8Array): Uint8Array {
  const kind = fromLatin1(b.subarray(1, 4)).toUpperCase();
  const mime = kind === 'PNG' ? 'image/png' : kind === '-->' ? '-->' : 'image/jpeg';
  return concat([b.subarray(0, 1), latin1(mime), Uint8Array.of(0), b.subarray(4)]);
}

export function parseId3(b: Uint8Array): Id3Tag | null {
  const size = id3Size(b);
  if (!size) return null;
  const version = b[3] as Id3Version;
  const flags = b[5]!;
  let body = b.subarray(10, Math.min(b.length, 10 + syncsafe(b, 6)));
  if (flags & 0x80 && version < 4) body = removeUnsync(body);
  if (flags & 0x40 && version === 3) body = body.subarray(4 + size32(body, 0));
  else if (flags & 0x40 && version === 4) body = body.subarray(syncsafe(body, 0));
  return { version, frames: parseFrames(body, version), size };
}

/* Text in frames. */

function decode(b: Uint8Array, encoding: number): string {
  if (encoding === 0) return fromLatin1(b);
  if (encoding === 3) return fromUtf8(b);
  return fromUtf16(b, encoding === 1);
}

/** The text up to the next terminator and where the data after it starts. */
function cString(b: Uint8Array, at: number, encoding: number): [text: string, next: number] {
  if (encoding === 1 || encoding === 2) {
    let end = at;
    while (end + 1 < b.length && (b[end] !== 0 || b[end + 1] !== 0)) end += 2;
    return [decode(b.subarray(at, end), encoding), Math.min(b.length, end + 2)];
  }
  let end = b.indexOf(0, at);
  if (end === -1) end = b.length;
  return [decode(b.subarray(at, end), encoding), Math.min(b.length, end + 1)];
}

/** Every value in a text frame's body: 2.4 separates several with a null. */
function textValues(b: Uint8Array): string[] {
  const encoding = b[0] ?? 0;
  if (encoding > 3) return [fromLatin1(b)];
  const out: string[] = [];
  let at = 1;
  while (at < b.length) {
    const [text, next] = cString(b, at, encoding);
    out.push(text);
    at = next;
  }
  return out;
}

function encodingFor(version: Id3Version, ...texts: string[]): number {
  if (version === 4) return 3;
  return texts.every(isLatin1) ? 0 : 1;
}

const BOM = Uint8Array.of(0xff, 0xfe);
function encode(s: string, encoding: number): Uint8Array {
  if (encoding === 0) return latin1(s);
  if (encoding === 3) return utf8(s);
  return concat([BOM, utf16(s, true)]);
}
const zero = (encoding: number): Uint8Array => new Uint8Array(encoding === 1 || encoding === 2 ? 2 : 1);

function textFrame(id: string, values: readonly string[], version: Id3Version): Frame {
  // 2.3 has no agreed separator between values, so several share one string.
  const list = version === 4 ? values : [values.join('; ')];
  const enc = encodingFor(version, ...list);
  const parts: Uint8Array[] = [Uint8Array.of(enc)];
  list.forEach((v, i) => {
    if (i) parts.push(zero(enc));
    parts.push(encode(v, enc));
  });
  return { id, data: concat(parts) };
}

function userFrame(description: string, value: string, version: Id3Version): Frame {
  const enc = encodingFor(version, description, value);
  return { id: 'TXXX', data: concat([Uint8Array.of(enc), encode(description, enc), zero(enc), encode(value, enc)]) };
}

function userText(f: Frame): { description: string; value: string } {
  const enc = f.data[0] ?? 0;
  const [description, next] = cString(f.data, 1, enc);
  return { description, value: joinValues(textValues(concat([Uint8Array.of(enc), f.data.subarray(next)]))) };
}

/** `COMM` and `USLT`: a language, a description and a text. */
function languageText(f: Frame): { language: Uint8Array; description: string; value: string } {
  const enc = f.data[0] ?? 0;
  const [description, next] = cString(f.data, 4, enc);
  return { language: f.data.slice(1, 4), description, value: cString(f.data, next, enc)[0] };
}

function languageFrame(id: string, language: Uint8Array, description: string, value: string, version: Id3Version): Frame {
  const enc = encodingFor(version, description, value);
  return { id, data: concat([Uint8Array.of(enc), language, encode(description, enc), zero(enc), encode(value, enc)]) };
}

function readPicture(f: Frame): Picture | null {
  const enc = f.data[0] ?? 0;
  const [claimed, at] = cString(f.data, 1, 0);
  if (claimed === '-->') return null;
  const [description, next] = cString(f.data, at + 1, enc);
  const data = f.data.slice(next);
  if (!data.length) return null;
  return { type: f.data[at] ?? 0, mime: sniffImage(data) ?? (claimed.includes('/') ? claimed : 'image/jpeg'), data, description };
}

function pictureFrame(p: Picture, version: Id3Version): Frame {
  const enc = encodingFor(version, p.description);
  return { id: 'APIC', data: concat([Uint8Array.of(enc), latin1(p.mime), Uint8Array.of(0, p.type), encode(p.description, enc), zero(enc), p.data]) };
}

/* Fields. */

/** "(17)Rock", "17", "(17)(18)" as names. */
export function genreNames(value: string): string {
  const out: string[] = [];
  let rest = value.trim();
  for (let m = /^\((\d{1,3}|RX|CR)\)/.exec(rest); m; m = /^\((\d{1,3}|RX|CR)\)/.exec(rest)) {
    out.push(m[1] === 'RX' ? 'Remix' : m[1] === 'CR' ? 'Cover' : (GENRES[Number(m[1])] ?? ''));
    rest = rest.slice(m[0].length);
  }
  if (rest.startsWith('((')) rest = rest.slice(1);
  if (/^\d{1,3}$/.test(rest)) rest = GENRES[Number(rest)] ?? rest;
  // "(17)Rock": the words after a number refine it, so they stand alone.
  if (rest) return rest;
  return joinValues(out);
}

const isComment = (f: Frame): boolean => f.id === 'COMM' && !/^iTun|^Songs-DB|^MusicMatch/i.test(languageText(f).description);

/** The comment frame the field shows: the one with no description, else the first a person wrote. */
function commentFrame(frames: readonly Frame[]): Frame | undefined {
  const list = frames.filter(isComment);
  return list.find((f) => languageText(f).description === '') ?? list[0];
}

const STARS = [1, 64, 128, 196, 255];

function popularity(f: Frame): { email: string; rating: number; counter: Uint8Array } {
  const [email, at] = cString(f.data, 0, 0);
  return { email, rating: f.data[at] ?? 0, counter: f.data.slice(at + 1) };
}

export function readId3(tag: Id3Tag | null): Tags {
  const tags: Tags = { fields: {}, pictures: [], custom: [] };
  if (!tag) return tags;
  const { fields } = tags;
  const frames = tag.frames.filter((f) => !f.opaque);
  const text = (id: string): string => {
    const f = frames.find((x) => x.id === id);
    return f ? joinValues(textValues(f.data)) : '';
  };
  const put = (id: FieldId, value: string) => {
    if (value) fields[id] = value;
  };
  for (const [field, id] of Object.entries(TEXT_FRAMES) as [FieldId, string][]) {
    if (field === 'genre') put(field, joinValues(frames.filter((f) => f.id === id).flatMap((f) => textValues(f.data).map(genreNames))));
    else put(field, text(id));
  }
  put('mood', text('TMOO'));
  const [track, trackTotal] = splitPair(text('TRCK'));
  const [disc, discTotal] = splitPair(text('TPOS'));
  put('track', track);
  put('trackTotal', trackTotal);
  put('disc', disc);
  put('discTotal', discTotal);
  put('compilation', text('TCMP') === '1' ? '1' : '');

  let date = text('TDRC');
  if (!date) {
    date = text('TYER');
    const day = text('TDAT');
    if (/^\d{4}$/.test(date) && /^\d{4}$/.test(day)) date += `-${day.slice(2)}-${day.slice(0, 2)}`;
  }
  put('date', date);
  put('originalDate', text('TDOR') || text('TORY'));

  const comment = commentFrame(frames);
  if (comment) put('comment', languageText(comment).value);
  const lyrics = frames.find((f) => f.id === 'USLT');
  if (lyrics) put('lyrics', languageText(lyrics).value.replace(/\r\n?/g, '\n'));
  const url = frames.find((f) => f.id === 'WXXX' && cString(f.data, 1, f.data[0] ?? 0)[0] === '');
  if (url) put('url', fromLatin1(url.data.subarray(cString(url.data, 1, url.data[0] ?? 0)[1])).replace(/\0.*$/s, ''));
  const pop = frames.find((f) => f.id === 'POPM');
  if (pop) {
    const { rating } = popularity(pop);
    if (rating) put('rating', String(rating < 32 ? 1 : rating < 96 ? 2 : rating < 160 ? 3 : rating < 224 ? 4 : 5));
  }

  for (const f of frames) {
    if (f.id === 'TXXX') {
      const { description, value } = userText(f);
      const field = userField(description);
      if (field === 'mood') fields.mood ??= value;
      else if (field) {
        if (value) fields[field] ??= value;
      } else if (value) tags.custom.push({ key: description, value });
    } else if (f.id === 'APIC') {
      const p = readPicture(f);
      if (p) tags.pictures.push(p);
    } else if (isCustomFrame(f)) {
      const value = f.id[0] === 'W' ? fromLatin1(f.data).replace(/\0.*$/s, '') : joinValues(textValues(f.data));
      if (value) tags.custom.push({ key: f.id, value });
    }
  }
  return tags;
}

function userField(description: string): FieldId | null {
  const name = description.toUpperCase();
  if (name === 'MOOD') return 'mood';
  for (const [field, names] of Object.entries(USER_FRAMES) as [FieldId, readonly string[]][]) if (names.includes(name)) return field;
  return null;
}

/** A text or link frame shown among the custom tags by its frame id. */
const isCustomFrame = (f: Frame): boolean => !f.opaque && ((/^T/.test(f.id) && !KNOWN_TEXT.has(f.id)) || (/^W/.test(f.id) && f.id !== 'WXXX'));

const ENG = latin1('eng');

/** The date frames of a version. 2.3 splits a date into a year and a day; 2.4 keeps it whole. */
function dateFrames(date: string, version: Id3Version): Frame[] {
  if (version === 4) return [textFrame('TDRC', [date], 4)];
  const out = [textFrame('TYER', [/^\d{4}/.exec(date)?.[0] ?? date], version)];
  const day = /^\d{4}-(\d{2})-(\d{2})/.exec(date);
  if (day) out.push(textFrame('TDAT', [`${day[2]}${day[1]}`], version));
  const time = /T(\d{2}):(\d{2})/.exec(date);
  if (time) out.push(textFrame('TIME', [`${time[1]}${time[2]}`], version));
  return out;
}

/** `frames` with `edit` applied, in `version`. */
export function editId3(frames: readonly Frame[], edit: TagEdit, version: Id3Version): Frame[] {
  let out = edit.strip ? [] : [...frames];
  const drop = (test: (f: Frame) => boolean) => {
    out = out.filter((f) => !test(f));
  };
  const { fields } = edit;
  const before = readId3({ version, frames: out, size: 0 }).fields;

  for (const [field, id] of Object.entries(TEXT_FRAMES) as [FieldId, string][]) {
    const value = fields[field];
    if (value === undefined) continue;
    drop((f) => f.id === id);
    if (value) out.push(textFrame(id, MULTI.has(field) ? splitValues(value) : [value], version));
  }
  for (const [field, names] of Object.entries(USER_FRAMES) as [FieldId, readonly string[]][]) {
    const value = fields[field];
    if (value === undefined) continue;
    drop((f) => f.id === 'TXXX' && userField(userText(f).description) === field);
    if (value) out.push(userFrame(names[0]!, value, version));
  }
  if (fields.mood !== undefined) {
    drop((f) => f.id === 'TMOO' || (f.id === 'TXXX' && userField(userText(f).description) === 'mood'));
    if (fields.mood) out.push(version === 4 ? textFrame('TMOO', [fields.mood], 4) : userFrame('MOOD', fields.mood, version));
  }
  for (const [id, first, second] of [['TRCK', 'track', 'trackTotal'], ['TPOS', 'disc', 'discTotal']] as const) {
    if (fields[first] === undefined && fields[second] === undefined) continue;
    const n = fields[first] ?? before[first] ?? '';
    const total = fields[second] ?? before[second] ?? '';
    drop((f) => f.id === id);
    if (n || total) out.push(textFrame(id, [total ? `${n || '0'}/${total}` : n], version));
  }
  if (fields.compilation !== undefined) {
    drop((f) => f.id === 'TCMP');
    if (fields.compilation === '1') out.push(textFrame('TCMP', ['1'], version));
  }
  if (fields.date !== undefined) {
    drop((f) => ['TDRC', 'TYER', 'TDAT', 'TIME', 'TRDA'].includes(f.id));
    if (fields.date) out.push(...dateFrames(fields.date, version));
  }
  if (fields.originalDate !== undefined) {
    drop((f) => f.id === 'TDOR' || f.id === 'TORY');
    if (fields.originalDate) out.push(version === 4 ? textFrame('TDOR', [fields.originalDate], 4) : textFrame('TORY', [fields.originalDate.slice(0, 4)], version));
  }
  if (fields.comment !== undefined) {
    const old = commentFrame(out);
    drop((f) => f === old);
    if (fields.comment) out.push(languageFrame('COMM', old ? languageText(old).language : ENG, '', fields.comment, version));
  }
  if (fields.lyrics !== undefined) {
    const old = out.find((f) => f.id === 'USLT');
    drop((f) => f.id === 'USLT');
    if (fields.lyrics) out.push(languageFrame('USLT', old ? languageText(old).language : ENG, '', fields.lyrics, version));
  }
  if (fields.url !== undefined) {
    drop((f) => f.id === 'WXXX' && cString(f.data, 1, f.data[0] ?? 0)[0] === '');
    if (fields.url) out.push({ id: 'WXXX', data: concat([Uint8Array.of(0, 0), latin1(fields.url)]) });
  }
  if (fields.rating !== undefined) {
    const old = out.find((f) => f.id === 'POPM');
    const kept = old ? popularity(old) : { email: 'Windows Media Player 9 Series', counter: new Uint8Array(0) };
    drop((f) => f.id === 'POPM');
    const stars = STARS[Number(fields.rating) - 1];
    if (stars) out.push({ id: 'POPM', data: concat([latin1(kept.email), Uint8Array.of(0, stars), kept.counter]) });
  }
  if (edit.custom) {
    drop((f) => isCustomFrame(f) || (f.id === 'TXXX' && !userField(userText(f).description)));
    for (const { key, value } of edit.custom) if (key.trim() && value) out.push(customFrame(key.trim(), value, version));
  }
  if (edit.pictures) {
    drop((f) => f.id === 'APIC' && readPicture(f) !== null);
    for (const p of edit.pictures) out.push(pictureFrame(p, version));
  }
  return out;
}

function customFrame(key: CustomTag['key'], value: string, version: Id3Version): Frame {
  const probe: Frame = { id: key, data: new Uint8Array(0) };
  if (FRAME_ID.test(key) && isCustomFrame(probe)) return key[0] === 'W' ? { id: key, data: latin1(value) } : textFrame(key, [value], version);
  return userFrame(key, value, version);
}

/* Changing version. */

const LANGUAGE_FRAMES = new Set(['COMM', 'USLT']);

function convertFrame(f: Frame, from: Id3Version, to: Id3Version): Frame | null {
  if (f.opaque) return f.opaque.version === to ? f : null;
  if (from === to) return f;
  if (f.id === 'CHAP' || f.id === 'CTOC') return convertChapter(f, from, to);
  if (f.id === 'TXXX') {
    const { description, value } = userText(f);
    return userFrame(description, value, to);
  }
  if (f.id === 'TIPL' || f.id === 'TMCL' || f.id === 'IPLS') {
    const values = textValues(f.data);
    const enc = encodingFor(to, ...values);
    return { id: to === 4 ? (f.id === 'IPLS' ? 'TIPL' : f.id) : 'IPLS', data: concat([Uint8Array.of(enc), ...values.flatMap((v) => [encode(v, enc), zero(enc)])]) };
  }
  if (f.id[0] === 'T') return textFrame(f.id, textValues(f.data), to);
  if (LANGUAGE_FRAMES.has(f.id)) {
    const { language, description, value } = languageText(f);
    return languageFrame(f.id, language, description, value, to);
  }
  if (f.id === 'APIC') {
    const p = readPicture(f);
    return p ? pictureFrame(p, to) : f;
  }
  // Everything else is either plain bytes or, in 2.3's two encodings, already legal in 2.4.
  if (to === 3 && (f.id === 'WXXX' || f.id === 'GEOB' || f.id === 'SYLT') && f.data[0]! > 1) return null;
  return f;
}

/** Chapter frames hold frames of their own, whose sizes are written the tag's way. */
function convertChapter(f: Frame, from: Id3Version, to: Id3Version): Frame {
  let [, at] = cString(f.data, 0, 0);
  if (f.id === 'CHAP') at += 16;
  else {
    const count = f.data[at + 1] ?? 0;
    at += 2;
    for (let i = 0; i < count; i++) at = cString(f.data, at, 0)[1];
  }
  const inner = parseFrames(f.data.subarray(at), from).flatMap((x) => convertFrame(x, from, to) ?? []);
  return { id: f.id, data: concat([f.data.subarray(0, at), serializeFrames(inner, to)]) };
}

/** `frames` rewritten for another version. Dates move between their 2.3 and 2.4 frames. */
export function convertFrames(frames: readonly Frame[], from: Id3Version, to: Id3Version): Frame[] {
  if (from === to) return [...frames];
  const { date, originalDate, mood } = readId3({ version: from, frames: [...frames], size: 0 }).fields;
  const moved = new Set(['TDRC', 'TYER', 'TDAT', 'TIME', 'TRDA', 'TDOR', 'TORY', 'TMOO']);
  const out = frames.filter((f) => !moved.has(f.id)).flatMap((f) => convertFrame(f, from, to) ?? []);
  const fields: TagEdit['fields'] = {};
  if (date) fields.date = date;
  if (originalDate) fields.originalDate = originalDate;
  if (mood) fields.mood = mood;
  return editId3(out, { fields }, to);
}

function serializeFrames(frames: readonly Frame[], version: Id3Version): Uint8Array {
  return concat(
    frames.flatMap((f) => [
      latin1(f.id),
      version === 4 ? toSyncsafe(f.data.length) : u32be(f.data.length),
      f.opaque ? Uint8Array.of(f.opaque.flags >> 8, f.opaque.flags & 255) : new Uint8Array(2),
      f.data,
    ]),
  );
}

/** Room left after the frames, so another editor can add a little without rewriting the file. */
const PADDING = 1024;

export function buildId3(frames: readonly Frame[], version: Id3Version): Uint8Array {
  if (!frames.length) return new Uint8Array(0);
  const body = serializeFrames(frames, version);
  const size = body.length + PADDING;
  if (size >= 2 ** 28) throw new MetadataError('too-large', 'an ID3 tag holds 256 MB');
  return concat([latin1('ID3'), Uint8Array.of(version, 0, 0), toSyncsafe(size), body, new Uint8Array(PADDING)]);
}

/** An existing tag (or none) with `edit` applied and the version `options` asks for, ready to write. */
export function rewriteId3(tag: Id3Tag | null, edit: TagEdit, options: WriteOptions): Uint8Array {
  const from = tag?.version ?? 3;
  const to: Id3Version = options.id3 === '2.4' ? 4 : options.id3 === '2.3' ? 3 : from === 4 ? 4 : 3;
  const base = tag && !edit.strip ? convertFrames(tag.frames, from, to) : [];
  return buildId3(editId3(base, edit, to), to);
}

/** The tag's name for the file facts: "ID3v2.3". */
export const id3Label = (tag: Id3Tag | null): string => (tag ? `ID3v2.${tag.version}` : '');
