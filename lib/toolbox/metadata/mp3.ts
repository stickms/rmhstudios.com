/** MP3 and raw AAC: an ID3v2 tag before the sound, and sometimes an APEv2 tag and an ID3v1 tag after it. */
import { beforeId3v1, dropStaleApe, findApe, readApe } from './ape';
import { fromLatin1, latin1, startsWith, toInt, view } from './bytes';
import { GENRES, genreNumber } from './genres';
import { id3Label, id3Size, parseId3, readId3, rewriteId3, type Id3Tag } from './id3';
import type { Engine, Fields, FileInfo, Part, Source, TagEdit } from './types';

const V1_TEXT = [['title', 3, 30], ['artist', 33, 30], ['album', 63, 30], ['date', 93, 4], ['comment', 97, 28]] as const;

function readV1(b: Uint8Array): Fields {
  const fields: Fields = {};
  for (const [field, at, length] of V1_TEXT) {
    const text = fromLatin1(b.subarray(at, at + length)).replace(/\0.*$/s, '').trim();
    if (text) fields[field] = text;
  }
  if (b[125] === 0 && b[126]) fields.track = String(b[126]);
  const genre = GENRES[b[127]!];
  if (genre) fields.genre = genre;
  return fields;
}

export function buildV1(fields: Fields): Uint8Array {
  const out = new Uint8Array(128);
  out.set(latin1('TAG'));
  for (const [field, at, length] of V1_TEXT) out.set(latin1(fields[field] ?? '').subarray(0, length), at);
  out[126] = Math.min(255, toInt(fields.track) ?? 0);
  out[127] = genreNumber((fields.genre ?? '').split(';')[0]!);
  return out;
}

async function readTagAt(src: Source, at: number): Promise<Id3Tag | null> {
  const size = id3Size(await src.read(at, at + 10));
  return size ? parseId3(await src.read(at, at + size)) : null;
}

const RATES = [44100, 48000, 32000];
const BITRATES: Record<string, readonly number[]> = {
  '1-1': [0, 32, 64, 96, 128, 160, 192, 224, 256, 288, 320, 352, 384, 416, 448],
  '1-2': [0, 32, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320, 384],
  '1-3': [0, 32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320],
  '2-1': [0, 32, 48, 56, 64, 80, 96, 112, 128, 144, 160, 176, 192, 224, 256],
  '2-2': [0, 8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160],
};

/** The length and bitrate, from the first frame and its Xing or VBRI header. */
export function mpegInfo(b: Uint8Array, soundBytes: number): Omit<FileInfo, 'format'> | null {
  for (let at = 0; at + 40 < b.length; at++) {
    if (b[at] !== 0xff || (b[at + 1]! & 0xe0) !== 0xe0) continue;
    const version = (b[at + 1]! >> 3) & 3;
    const layer = 4 - ((b[at + 1]! >> 1) & 3);
    const rateIndex = (b[at + 2]! >> 2) & 3;
    const bitIndex = b[at + 2]! >> 4;
    if (version === 1 || layer === 4 || rateIndex === 3 || bitIndex === 15 || bitIndex === 0) continue;
    const mpeg1 = version === 3;
    const sampleRate = RATES[rateIndex]! / (mpeg1 ? 1 : version === 2 ? 2 : 4);
    const bitrate = BITRATES[mpeg1 ? `1-${layer}` : layer === 1 ? '2-1' : '2-2']![bitIndex]! * 1000;
    const channels = b[at + 3]! >> 6 === 3 ? 1 : 2;
    const samples = layer === 1 ? 384 : layer === 3 && !mpeg1 ? 576 : 1152;
    const v = view(b);
    const side = at + 4 + (mpeg1 ? (channels === 1 ? 17 : 32) : channels === 1 ? 9 : 17);
    let frames = 0;
    if (startsWith(b, 'Xing', side) || startsWith(b, 'Info', side)) {
      if (side + 12 <= b.length && v.getUint32(side + 4) & 1) frames = v.getUint32(side + 8);
    } else if (startsWith(b, 'VBRI', at + 36) && at + 54 <= b.length) frames = v.getUint32(at + 50);
    if (frames) {
      const seconds = (frames * samples) / sampleRate;
      return { seconds, bitrate: Math.round((soundBytes * 8) / seconds), sampleRate, channels };
    }
    return { seconds: (soundBytes * 8) / bitrate, bitrate, sampleRate, channels };
  }
  return null;
}

/** The sound itself, without the tags on either side. */
async function layout(src: Source) {
  const tag = await readTagAt(src, 0);
  const end = await beforeId3v1(src);
  const v1 = end < src.size ? await src.read(end, src.size) : null;
  const ape = await findApe(src, end);
  return { tag, v1, ape, start: tag?.size ?? 0, end: ape?.start ?? end };
}

export const mp3Engine: Engine = {
  async read(src) {
    const { tag, v1, ape, start, end } = await layout(src);
    const tags = readId3(tag);
    // ID3v2 is the tag players read. The others fill in only what it leaves out.
    const others = { ...(v1 ? readV1(v1) : {}), ...readApe(ape).fields };
    if (!tag) tags.fields = others;
    const head = await src.read(start, start + 65536);
    const aac = head[0] === 0xff && (head[1]! & 0xf6) === 0xf0;
    const name = aac ? 'AAC' : 'MP3';
    const labels = [name, id3Label(tag), v1 ? 'ID3v1' : '', ape ? 'APEv2' : ''].filter(Boolean);
    return { tags, info: { ...(aac ? {} : mpegInfo(head, end - start)), format: labels.join(', ') } };
  },
  async write(src, edit, options) {
    const { tag, v1, ape, start, end } = await layout(src);
    // With no ID3v2 tag yet, the new one starts from what the old tags said, so nothing read is lost.
    const carried = !tag && !edit.strip ? { ...(v1 ? readV1(v1) : {}), ...readApe(ape).fields } : {};
    const full: TagEdit = { ...edit, fields: { ...carried, ...edit.fields } };
    const out: Part[] = [rewriteId3(tag, full, options), { start, end }];
    if (ape) out.push(dropStaleApe(ape, tag ? edit : full));
    if (options.id3v1 === 'always' || (options.id3v1 === 'keep' && v1 && !edit.strip)) {
      const fields = readId3(parseId3(out[0] as Uint8Array)).fields;
      out.push(buildV1(fields));
    }
    return out.filter((p) => !(p instanceof Uint8Array) || p.length > 0);
  },
};

