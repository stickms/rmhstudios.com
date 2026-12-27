/** FLAC: a list of metadata blocks, then the sound, which is copied as it is. */
import { id3Size } from './id3';
import { concat, readExact, startsWith, utf8, view } from './bytes';
import { MetadataError, type Engine, type FileInfo, type Part, type Source } from './types';
import { buildComments, buildPicture, editComments, parseComments, parsePicture, readComments, type Comments } from './vorbis';

const [STREAMINFO, PADDING, APPLICATION, COMMENT, CUESHEET, PICTURE] = [0, 1, 2, 4, 5, 6];

interface Block {
  type: number;
  start: number;
  size: number;
}

async function blocks(src: Source): Promise<{ list: Block[]; sound: number }> {
  // Some taggers put an ID3 tag before the FLAC stream. FLAC players skip it or fail on it, so a write leaves it out.
  let at = id3Size(await src.read(0, 10));
  if (!startsWith(await src.read(at, at + 4), 'fLaC')) throw new MetadataError('damaged', 'no fLaC');
  at += 4;
  const list: Block[] = [];
  for (;;) {
    const head = await readExact(src, at, at + 4);
    const size = view(head).getUint32(0) & 0xffffff;
    list.push({ type: head[0]! & 127, start: at + 4, size });
    at += 4 + size;
    if (head[0]! & 128) return { list, sound: at };
  }
}

const load = (src: Source, b: Block) => readExact(src, b.start, b.start + b.size);

async function comments(src: Source, list: readonly Block[]): Promise<Comments> {
  const block = list.find((b) => b.type === COMMENT);
  return block ? parseComments(await load(src, block)) : { vendor: utf8('RMH Studios'), pairs: [] };
}

function header(type: number, size: number, last: boolean): Uint8Array {
  if (size > 0xffffff) throw new MetadataError('too-large', 'a FLAC block holds 16 MB');
  return Uint8Array.of(type | (last ? 128 : 0), size >>> 16, (size >>> 8) & 255, size & 255);
}

export const flacEngine: Engine = {
  async read(src) {
    const { list, sound } = await blocks(src);
    const tags = readComments(await comments(src, list));
    for (const b of list) {
      if (b.type !== PICTURE) continue;
      const p = parsePicture(await load(src, b));
      if (p) tags.pictures.push(p);
    }
    return { tags, info: { ...(await streamInfo(src, list, sound)), format: 'FLAC, Vorbis comments' } };
  },
  async write(src, edit) {
    const { list, sound } = await blocks(src);
    const kept = list.filter(
      (b) => ![PADDING, COMMENT, STREAMINFO].includes(b.type) && !(b.type === PICTURE && (edit.pictures || edit.strip)) && !(edit.strip && [APPLICATION, CUESHEET].includes(b.type)),
    );
    const info = list.find((b) => b.type === STREAMINFO);
    if (!info) throw new MetadataError('damaged', 'no STREAMINFO');
    const out: Part[] = [utf8('fLaC')];
    const add = (type: number, data: Uint8Array) => out.push(concat([header(type, data.length, false), data]));
    add(STREAMINFO!, await load(src, info));
    // Seek points and cue sheets count from the first frame of sound, so they stay right when the tags grow.
    for (const b of kept) out.push(header(b.type, b.size, false), { start: b.start, end: b.start + b.size });
    add(COMMENT!, buildComments(editComments(await comments(src, list), edit, false)));
    for (const p of edit.pictures ?? []) add(PICTURE!, buildPicture(p));
    out.push(header(PADDING!, 4096, true), new Uint8Array(4096), { start: sound, end: src.size });
    return out;
  },
};

async function streamInfo(src: Source, list: readonly Block[], sound: number): Promise<Omit<FileInfo, 'format'>> {
  const block = list.find((b) => b.type === STREAMINFO);
  if (!block || block.size < 18) return {};
  const v = view(await load(src, block));
  const packed = v.getUint32(10);
  const sampleRate = packed >>> 12;
  const samples = (v.getUint8(13) & 15) * 2 ** 32 + v.getUint32(14);
  const seconds = samples / Math.max(1, sampleRate);
  return { sampleRate, channels: ((packed >>> 9) & 7) + 1, ...(samples ? { seconds, bitrate: Math.round(((src.size - sound) * 8) / seconds) } : {}) };
}
