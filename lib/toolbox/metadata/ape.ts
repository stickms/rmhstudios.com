/**
 * APEv2: the tag of WavPack, Monkey's Audio, Musepack and TTA files, kept at the end of the file. Some MP3s have one
 * too, beside their ID3 tag; there the editor removes only what its own edit made stale.
 */
import { concat, fromLatin1, fromUtf8, latin1, sniffImage, startsWith, u32le, utf8, view } from './bytes';
import { editNamed, readNamed, type NamedStyle, type Pair } from './named';
import { FRONT_COVER, type Engine, type Picture, type Source, type TagEdit, type Tags } from './types';

interface Item {
  key: string;
  flags: number;
  value: Uint8Array;
}

export interface ApeTag {
  items: Item[];
  /** Where the tag starts and ends in the file. */
  start: number;
  end: number;
}

const STYLE: NamedStyle = {
  total: 'slash',
  names: {
    title: ['Title'], artist: ['Artist'], album: ['Album'], albumArtist: ['Album Artist', 'AlbumArtist'], date: ['Year'], genre: ['Genre'],
    track: ['Track'], trackTotal: ['TrackTotal', 'TotalTracks'], disc: ['Disc'], discTotal: ['DiscTotal', 'TotalDiscs'], discSubtitle: ['DiscSubtitle'],
    composer: ['Composer'], lyricist: ['Lyricist'], conductor: ['Conductor'], remixer: ['MixArtist', 'Remixer'], grouping: ['Grouping'], bpm: ['BPM'],
    key: ['Key', 'InitialKey'], mood: ['Mood'], publisher: ['Label', 'Publisher'], catalog: ['CatalogNumber', 'Catalog'], isrc: ['ISRC'],
    barcode: ['Barcode', 'EAN/UPC'], language: ['Language'], copyright: ['Copyright'], encodedBy: ['EncodedBy'], comment: ['Comment'],
    lyrics: ['Lyrics', 'Unsyncedlyrics'], compilation: ['Compilation'], originalDate: ['OriginalYear', 'OriginalDate'], titleSort: ['TITLESORT'],
    artistSort: ['ARTISTSORT'], albumSort: ['ALBUMSORT'], albumArtistSort: ['ALBUMARTISTSORT'], composerSort: ['COMPOSERSORT'],
    narrator: ['Narrator'], series: ['Series'], seriesIndex: ['Series-Part'], url: ['Related', 'WWW'],
  },
};

export const APE_FIELDS = Object.keys(STYLE.names) as (keyof typeof STYLE.names)[];

const isText = (item: Item): boolean => ((item.flags >> 1) & 3) !== 1;
const isCover = (item: Item): boolean => !isText(item) && /^cover art/i.test(item.key);

/** The tag that ends at `end`, if there is one. */
export async function findApe(src: Source, end: number): Promise<ApeTag | null> {
  if (end < 32) return null;
  const foot = await src.read(end - 32, end);
  if (!startsWith(foot, 'APETAGEX')) return null;
  const v = view(foot);
  const size = v.getUint32(12, true);
  const count = v.getUint32(16, true);
  const hasHeader = (v.getUint32(20, true) & 0x80000000) !== 0;
  const bodyStart = end - size;
  if (bodyStart < 0 || size < 32) return null;
  const body = await src.read(bodyStart, end - 32);
  const items: Item[] = [];
  let at = 0;
  for (let i = 0; i < count && at + 9 < body.length; i++) {
    const b = view(body);
    const length = b.getUint32(at, true);
    const flags = b.getUint32(at + 4, true);
    const stop = body.indexOf(0, at + 8);
    if (stop === -1 || stop + 1 + length > body.length) break;
    items.push({ key: fromLatin1(body.subarray(at + 8, stop)), flags, value: body.slice(stop + 1, stop + 1 + length) });
    at = stop + 1 + length;
  }
  return { items, start: Math.max(0, bodyStart - (hasHeader ? 32 : 0)), end };
}

const pairsOf = (items: readonly Item[]): Pair[] =>
  items.filter(isText).flatMap((item) => fromUtf8(item.value).split('\0').map((value): Pair => [item.key, value]));

function coverOf(item: Item): Picture | null {
  const stop = item.value.indexOf(0);
  const data = item.value.slice(stop + 1);
  const mime = sniffImage(data);
  return mime ? { type: /back/i.test(item.key) ? 4 : FRONT_COVER, mime, data, description: '' } : null;
}

export function readApe(tag: ApeTag | null): Tags {
  if (!tag) return { fields: {}, pictures: [], custom: [] };
  return { ...readNamed(pairsOf(tag.items), STYLE), pictures: tag.items.filter(isCover).flatMap((i) => coverOf(i) ?? []) };
}

function buildApe(items: readonly Item[]): Uint8Array {
  if (!items.length) return new Uint8Array(0);
  const body = concat(items.flatMap((i) => [u32le(i.value.length), u32le(i.flags), latin1(i.key), Uint8Array.of(0), i.value]));
  const frame = (flags: number) => concat([latin1('APETAGEX'), u32le(2000), u32le(body.length + 32), u32le(items.length), u32le(flags), new Uint8Array(8)]);
  return concat([frame(0xa0000000), body, frame(0x80000000)]);
}

export function editApe(tag: ApeTag | null, edit: TagEdit): Uint8Array {
  const items = edit.strip ? [] : (tag?.items ?? []);
  const kept = items.filter((i) => !isText(i) && !(edit.pictures && isCover(i)));
  const grouped = new Map<string, { key: string; values: string[] }>();
  for (const [key, value] of editNamed(pairsOf(items), edit, STYLE)) {
    const seen = grouped.get(key.toLowerCase());
    if (seen) seen.values.push(value);
    else grouped.set(key.toLowerCase(), { key, values: [value] });
  }
  const flags = new Map(items.filter(isText).map((i) => [i.key.toLowerCase(), i.flags]));
  const text = [...grouped.values()].map(({ key, values }): Item => ({ key, flags: flags.get(key.toLowerCase()) ?? 0, value: utf8(values.join('\0')) }));
  const covers = (edit.pictures ?? []).filter((p) => p.type === FRONT_COVER || p.type === 4 || p.type === 0).slice(0, 2).map((p): Item => {
    const name = p.type === 4 ? 'Cover Art (Back)' : 'Cover Art (Front)';
    return { key: name, flags: 2, value: concat([utf8(`${name}.${p.mime === 'image/png' ? 'png' : 'jpg'}`), Uint8Array.of(0), p.data]) };
  });
  return buildApe([...text, ...kept, ...covers]);
}

/** An MP3's second tag, without the items `edit` replaced in its ID3 tag, so the two never disagree. */
export function dropStaleApe(tag: ApeTag, edit: TagEdit): Uint8Array {
  if (edit.strip) return new Uint8Array(0);
  const fields = Object.fromEntries(Object.keys(edit.fields).map((f) => [f, '']));
  const rest: TagEdit = { fields };
  // The number is kept with its total here, so either change drops both.
  if ('track' in fields || 'trackTotal' in fields) Object.assign(fields, { track: '', trackTotal: '' });
  if ('disc' in fields || 'discTotal' in fields) Object.assign(fields, { disc: '', discTotal: '' });
  if (edit.pictures) rest.pictures = [];
  return editApe(tag, rest);
}

/** The end of the sound: before an ID3v1 tag, when there is one. */
export async function beforeId3v1(src: Source): Promise<number> {
  if (src.size < 128) return src.size;
  return startsWith(await src.read(src.size - 128, src.size - 125), 'TAG') ? src.size - 128 : src.size;
}

export const apeEngine: Engine = {
  async read(src) {
    const tag = await findApe(src, await beforeId3v1(src));
    const head = await src.read(0, 64);
    const info = apeInfo(head);
    return { tags: readApe(tag), info: { ...info, format: tag ? `${info.format}, APEv2` : info.format } };
  },
  async write(src, edit) {
    const end = await beforeId3v1(src);
    const tag = await findApe(src, end);
    // The old ID3v1 tag goes with an edit: it holds the same fields, cut short.
    return [{ start: 0, end: tag?.start ?? end }, editApe(tag, edit)];
  },
};

function apeInfo(head: Uint8Array): { format: string; seconds?: number; sampleRate?: number; channels?: number } {
  const v = view(head);
  if (startsWith(head, 'wvpk')) {
    const samples = v.getUint32(12, true);
    const rates = [6000, 8000, 9600, 11025, 12000, 16000, 22050, 24000, 32000, 44100, 48000, 64000, 88200, 96000, 192000];
    const flags = v.getUint32(24, true);
    const sampleRate = rates[(flags >>> 23) & 15];
    const channels = flags & 4 ? 1 : 2;
    return sampleRate && samples !== 0xffffffff ? { format: 'WavPack', seconds: samples / sampleRate, sampleRate, channels } : { format: 'WavPack', channels };
  }
  if (startsWith(head, 'TTA1')) {
    const sampleRate = v.getUint32(10, true);
    return { format: 'TTA', sampleRate, channels: v.getUint16(6, true), seconds: v.getUint32(14, true) / Math.max(1, sampleRate) };
  }
  if (startsWith(head, 'MAC ')) return { format: "Monkey's Audio" };
  return { format: 'Musepack' };
}
