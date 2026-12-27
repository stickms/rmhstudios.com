/**
 * Ogg Vorbis and Opus. The tag is the stream's second packet, laid out over numbered, checksummed pages, so a tag that
 * needs more or fewer pages renumbers every page after it. The sound inside the pages is untouched.
 */
import { concat, crcOgg, readExact, startsWith, u32le, utf8, view } from './bytes';
import { MetadataError, type Engine, type FileInfo, type Source } from './types';
import { buildComments, editComments, parseComments, readComments, type Comments } from './vorbis';

interface Page {
  start: number;
  /** Where its data starts and ends. */
  body: number;
  end: number;
  flags: number;
  serial: number;
  sequence: number;
  lacing: Uint8Array;
}

type Codec = { name: string; prefix: Uint8Array; headers: number };

const CODECS: Record<'vorbis' | 'opus', Codec> = {
  vorbis: { name: 'Ogg Vorbis', prefix: concat([Uint8Array.of(3), utf8('vorbis')]), headers: 3 },
  opus: { name: 'Opus', prefix: utf8('OpusTags'), headers: 2 },
};

function pageAt(b: Uint8Array, at: number): Page | null {
  if (at + 27 > b.length || !startsWith(b, 'OggS', at)) return null;
  const count = b[at + 26]!;
  const lacing = b.subarray(at + 27, at + 27 + count);
  const body = at + 27 + count;
  const end = body + lacing.reduce((n, x) => n + x, 0);
  if (end > b.length) return null;
  const v = view(b);
  return { start: at, body, end, flags: b[at + 5]!, serial: v.getUint32(at + 14, true), sequence: v.getUint32(at + 18, true), lacing };
}

/** The header packets, and where the first page of sound starts. */
function headers(b: Uint8Array): { codec: Codec; packets: Uint8Array[]; pages: Page[]; sound: number } {
  const first = pageAt(b, 0);
  if (!first) throw new MetadataError('damaged', 'no Ogg page');
  const id = b.subarray(first.body, first.end);
  const codec = startsWith(id, 'OpusHead') ? CODECS.opus : startsWith(id, [1, 0x76, 0x6f, 0x72, 0x62, 0x69, 0x73]) ? CODECS.vorbis : null;
  if (!codec) throw new MetadataError('layout', 'not a Vorbis or Opus stream');
  const packets: Uint8Array[] = [];
  const pages: Page[] = [];
  let open: Uint8Array[] = [];
  let at = 0;
  while (packets.length < codec.headers) {
    const page = pageAt(b, at);
    if (!page) throw new MetadataError('damaged', 'headers cut short');
    // Another stream alongside this one (a video's sound): its pages interleave, and this editor does not weave them.
    if (page.serial !== first.serial) throw new MetadataError('layout', 'several streams');
    pages.push(page);
    let from = page.body;
    let run = 0;
    for (const size of page.lacing) {
      run += size;
      if (size === 255) continue;
      packets.push(concat([...open, b.subarray(from, from + run)]));
      open = [];
      from += run;
      run = 0;
    }
    if (run) open.push(b.subarray(from, from + run));
    at = page.end;
  }
  if (packets.length > codec.headers) throw new MetadataError('layout', 'sound shares a page with the headers');
  return { codec, packets, pages, sound: at };
}

function commentsOf(codec: Codec, packet: Uint8Array): Comments {
  if (!startsWith(packet, codec.prefix as unknown as number[])) throw new MetadataError('damaged', 'no comment packet');
  return parseComments(packet.subarray(codec.prefix.length));
}

function buildPage(flags: number, serial: number, sequence: number, granule: Uint8Array, lacing: readonly number[], body: Uint8Array): Uint8Array {
  const page = concat([utf8('OggS'), Uint8Array.of(0, flags), granule, u32le(serial), u32le(sequence), new Uint8Array(4), Uint8Array.of(lacing.length, ...lacing), body]);
  view(page).setUint32(22, crcOgg(page), true);
  return page;
}

const NO_PACKET_ENDS = new Uint8Array(8).fill(255);

/** `packets` laid over pages of at most 255 segments, numbered from 1. */
function paginate(packets: readonly Uint8Array[], serial: number): Uint8Array[] {
  const lacing: number[] = [];
  for (const p of packets) {
    for (let left = p.length; ; left -= 255) {
      lacing.push(Math.min(255, left));
      if (left < 255) break;
    }
  }
  const data = concat(packets);
  const pages: Uint8Array[] = [];
  let at = 0;
  for (let i = 0; i < lacing.length; i += 255) {
    const segments = lacing.slice(i, i + 255);
    const size = segments.reduce((n, x) => n + x, 0);
    const continued = i > 0 && lacing[i - 1] === 255;
    const ends = segments.some((x) => x < 255);
    pages.push(buildPage(continued ? 1 : 0, serial, pages.length + 1, ends ? new Uint8Array(8) : NO_PACKET_ENDS, segments, data.subarray(at, at + size)));
    at += size;
  }
  return pages;
}

export const oggEngine: Engine = {
  async read(src) {
    const { codec, packets, head, b } = await load(src);
    const tags = readComments(commentsOf(codec, packets[1]!));
    return { tags, info: { ...(await oggInfo(src, b.subarray(head.body, head.end), codec)), format: `${codec.name}, Vorbis comments` } };
  },
  async write(src, edit) {
    const b = await readExact(src, 0, src.size);
    const { codec, packets, pages, sound } = headers(b);
    const first = pages[0]!;
    const next = editComments(commentsOf(codec, packets[1]!), edit, true);
    const framing = codec === CODECS.vorbis ? [Uint8Array.of(1)] : [];
    const comment = concat([codec.prefix, buildComments(next), ...framing]);
    const written = paginate([comment, ...packets.slice(2)], first.serial);
    const shift = written.length + 1 - pages.length;
    if (shift === 0) return [{ start: 0, end: first.end }, ...written, { start: sound, end: src.size }];
    const rest = b.slice(sound);
    const v = view(rest);
    for (let page = pageAt(rest, 0); page; page = pageAt(rest, page.end)) {
      // A second song chained onto the end is a stream of its own, with its own numbers.
      if (page.serial === first.serial) {
        v.setUint32(page.start + 18, page.sequence + shift, true);
        v.setUint32(page.start + 22, 0, true);
        v.setUint32(page.start + 22, crcOgg(rest.subarray(page.start, page.end)), true);
      }
    }
    return [{ start: 0, end: first.end }, ...written, rest];
  },
};

/** The headers alone, reading more of the file only when a large cover needs it. */
async function load(src: Source) {
  for (let size = 1 << 18; ; size *= 8) {
    const b = await src.read(0, size);
    try {
      const h = headers(b);
      return { ...h, b, head: h.pages[0]! };
    } catch (err) {
      if (size >= src.size || !(err instanceof MetadataError) || err.reason !== 'damaged') throw err;
    }
  }
}

async function oggInfo(src: Source, id: Uint8Array, codec: Codec): Promise<Omit<FileInfo, 'format'>> {
  const v = view(id);
  const opus = codec === CODECS.opus;
  const channels = id[opus ? 9 : 11]!;
  const sampleRate = opus ? 48000 : v.getUint32(12, true);
  const tail = await src.read(Math.max(0, src.size - 65536), src.size);
  for (let at = tail.length - 27; at >= 0; at--) {
    if (!startsWith(tail, 'OggS', at)) continue;
    const t = view(tail);
    const samples = t.getUint32(at + 6, true) + t.getUint32(at + 10, true) * 2 ** 32 - (opus ? v.getUint16(10, true) : 0);
    if (samples <= 0 || samples > 2 ** 52) break;
    const seconds = samples / sampleRate;
    return { channels, sampleRate, seconds, bitrate: Math.round((src.size * 8) / seconds) };
  }
  return { channels, sampleRate };
}
