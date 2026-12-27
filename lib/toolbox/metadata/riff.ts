/**
 * WAV and AIFF: files made of named chunks, with an ID3 tag in one of them. WAV files also have a `LIST INFO` chunk,
 * which is what Windows shows, so the fields it can hold are written there too.
 */
import { ascii, concat, fromLatin1, fromUtf8, isAscii, latin1, readExact, startsWith, u32be, u32le, utf8, view } from './bytes';
import { id3Label, parseId3, readId3, rewriteId3 } from './id3';
import { MetadataError, type Engine, type FieldId, type Fields, type FileInfo, type Part, type Source, type TagEdit } from './types';

interface Chunk {
  id: string;
  /** Where its data starts, and its length without the pad byte. */
  start: number;
  size: number;
}

async function chunks(src: Source, littleEndian: boolean): Promise<Chunk[]> {
  const out: Chunk[] = [];
  let at = 12;
  while (at + 8 <= src.size) {
    const head = await src.read(at, at + 8);
    const id = ascii(head, 0, 4);
    if (!/^[\x20-\x7e]{4}$/.test(id)) break;
    const size = view(head).getUint32(4, littleEndian);
    // A recorder that never came back to fill the length in leaves it at the maximum: the chunk runs to the end.
    out.push({ id, start: at + 8, size: Math.min(size, src.size - at - 8) });
    at += 8 + size + (size & 1);
  }
  return out;
}

const INFO: Partial<Record<FieldId, string>> = {
  title: 'INAM', artist: 'IART', album: 'IPRD', date: 'ICRD', genre: 'IGNR', comment: 'ICMT', copyright: 'ICOP', track: 'ITRK', encodedBy: 'ITCH', language: 'ILNG',
};

type InfoItem = [id: string, value: string];

function parseInfo(b: Uint8Array): InfoItem[] {
  const out: InfoItem[] = [];
  const v = view(b);
  for (let at = 4; at + 8 <= b.length; ) {
    const size = v.getUint32(at + 4, true);
    const raw = b.subarray(at + 8, at + 8 + size);
    const text = fromUtf8(raw);
    out.push([ascii(b, at, 4), (text.includes('\ufffd') ? fromLatin1(raw) : text).replace(/\0+$/, '')]);
    at += 8 + size + (size & 1);
  }
  return out;
}

function infoFields(items: readonly InfoItem[]): Fields {
  const fields: Fields = {};
  for (const [field, id] of Object.entries(INFO) as [FieldId, string][]) {
    const value = items.find(([i]) => i === id || (field === 'track' && i.toUpperCase() === 'IPRT'))?.[1].trim();
    if (value) fields[field] = value;
  }
  return fields;
}

function buildInfo(items: readonly InfoItem[]): Uint8Array {
  if (!items.length) return new Uint8Array(0);
  const body = concat([
    latin1('INFO'),
    ...items.flatMap(([id, value]) => {
      const text = concat([isAscii(value) ? latin1(value) : utf8(value), Uint8Array.of(0)]);
      return [latin1(id), u32le(text.length), text, new Uint8Array(text.length & 1)];
    }),
  ]);
  return concat([latin1('LIST'), u32le(body.length), body]);
}

function editInfo(items: readonly InfoItem[], edit: TagEdit): InfoItem[] {
  let out = edit.strip ? [] : [...items];
  for (const [field, id] of Object.entries(INFO) as [FieldId, string][]) {
    const value = edit.fields[field];
    if (value === undefined) continue;
    out = out.filter(([i]) => i !== id && !(field === 'track' && i.toUpperCase() === 'IPRT'));
    if (value) out.push([id, value]);
  }
  return out;
}

const isId3 = (c: Chunk): boolean => c.id === 'id3 ' || c.id === 'ID3 ';

async function readTag(src: Source, list: readonly Chunk[]) {
  const chunk = list.find(isId3);
  return chunk ? parseId3(await readExact(src, chunk.start, chunk.start + chunk.size)) : null;
}

async function infoList(src: Source, list: readonly Chunk[]): Promise<{ chunk: Chunk; items: InfoItem[] } | null> {
  for (const chunk of list) {
    if (chunk.id !== 'LIST' || chunk.size < 4) continue;
    const data = await src.read(chunk.start, chunk.start + chunk.size);
    if (startsWith(data, 'INFO')) return { chunk, items: parseInfo(data) };
  }
  return null;
}

/** The kept chunks as ranges with fresh padding, so a file that left its pad byte out comes back well formed. */
function keep(list: readonly Chunk[]): Part[] {
  return list.flatMap((c): Part[] => [{ start: c.start - 8, end: c.start + c.size }, ...(c.size & 1 ? [new Uint8Array(1)] : [])]);
}

const sizeOf = (parts: readonly Part[]): number => parts.reduce((n, p) => n + (p instanceof Uint8Array ? p.length : p.end - p.start), 0);

export const wavEngine: Engine = {
  async read(src) {
    const list = await chunks(src, true);
    const tag = await readTag(src, list);
    const tags = readId3(tag);
    const info = await infoList(src, list);
    if (info) tags.fields = { ...infoFields(info.items), ...tags.fields };
    return { tags, info: { ...(await waveInfo(src, list)), format: ['WAV', id3Label(tag), info ? 'LIST INFO' : ''].filter(Boolean).join(', ') } };
  },
  async write(src, edit, options) {
    const head = await readExact(src, 0, 12);
    if (startsWith(head, 'RF64')) throw new MetadataError('layout', 'RF64');
    const list = await chunks(src, true);
    const tag = await readTag(src, list);
    const info = await infoList(src, list);
    // A file with only `LIST INFO` gets a full ID3 tag that starts from it.
    const carried = !tag && info && !edit.strip ? infoFields(info.items) : {};
    const id3 = rewriteId3(tag, { ...edit, fields: { ...carried, ...edit.fields } }, options);
    const dropped = (c: Chunk) => isId3(c) || c === info?.chunk || (edit.strip && ['bext', 'iXML', '_PMX', 'cart'].includes(c.id));
    const out: Part[] = keep(list.filter((c) => !dropped(c)));
    const infoChunk = buildInfo(editInfo(info?.items ?? [], edit));
    if (infoChunk.length) out.push(infoChunk);
    if (id3.length) out.push(concat([latin1('id3 '), u32le(id3.length), id3, new Uint8Array(id3.length & 1)]));
    const size = sizeOf(out) + 4;
    if (size > 0xffffffff) throw new MetadataError('too-large', 'RIFF is 32-bit');
    return [concat([latin1('RIFF'), u32le(size), latin1('WAVE')]), ...out];
  },
};

async function waveInfo(src: Source, list: readonly Chunk[]): Promise<Omit<FileInfo, 'format'>> {
  const fmt = list.find((c) => c.id === 'fmt ');
  const data = list.find((c) => c.id === 'data');
  if (!fmt || fmt.size < 16) return {};
  const v = view(await readExact(src, fmt.start, fmt.start + 16));
  const bytesPerSecond = v.getUint32(8, true);
  return { channels: v.getUint16(2, true), sampleRate: v.getUint32(4, true), bitrate: bytesPerSecond * 8, ...(data && bytesPerSecond ? { seconds: data.size / bytesPerSecond } : {}) };
}

const AIFF_TEXT: Partial<Record<FieldId, string>> = { title: 'NAME', artist: 'AUTH', copyright: '(c) ', comment: 'ANNO' };

export const aiffEngine: Engine = {
  async read(src) {
    const list = await chunks(src, false);
    const tag = await readTag(src, list);
    const tags = readId3(tag);
    for (const [field, id] of Object.entries(AIFF_TEXT) as [FieldId, string][]) {
      const chunk = list.find((c) => c.id === id);
      if (chunk && !tags.fields[field]) {
        const text = fromLatin1(await src.read(chunk.start, chunk.start + chunk.size)).replace(/\0/g, '').trim();
        if (text) tags.fields[field] = text;
      }
    }
    return { tags, info: { ...(await aiffInfo(src, list)), format: ['AIFF', id3Label(tag)].filter(Boolean).join(', ') } };
  },
  async write(src, edit, options) {
    const list = await chunks(src, false);
    const tag = await readTag(src, list);
    const carried: Fields = {};
    if (!tag && !edit.strip) Object.assign(carried, (await aiffEngine.read(src)).tags.fields);
    const id3 = rewriteId3(tag, { ...edit, fields: { ...carried, ...edit.fields } }, options);
    // The plain text chunks that would now disagree with the tag go.
    const stale = new Set((Object.entries(AIFF_TEXT) as [FieldId, string][]).filter(([f]) => edit.strip || edit.fields[f] !== undefined).map(([, id]) => id));
    const out: Part[] = keep(list.filter((c) => !isId3(c) && !stale.has(c.id)));
    if (id3.length) out.push(concat([latin1('ID3 '), u32be(id3.length), id3, new Uint8Array(id3.length & 1)]));
    const kind = await readExact(src, 8, 12);
    return [concat([latin1('FORM'), u32be(sizeOf(out) + 4), kind]), ...out];
  },
};

async function aiffInfo(src: Source, list: readonly Chunk[]): Promise<Omit<FileInfo, 'format'>> {
  const comm = list.find((c) => c.id === 'COMM');
  if (!comm || comm.size < 18) return {};
  const b = await readExact(src, comm.start, comm.start + 18);
  const v = view(b);
  // The rate is an 80-bit float: an exponent and a 64-bit mantissa.
  const sampleRate = v.getUint32(10) * 2 ** ((v.getUint16(8) & 0x7fff) - 16383 - 31);
  const frames = v.getUint32(2);
  return { channels: v.getUint16(0), ...(sampleRate > 0 ? { sampleRate, seconds: frames / sampleRate, bitrate: sampleRate * v.getUint16(0) * v.getUint16(6) } : {}) };
}

