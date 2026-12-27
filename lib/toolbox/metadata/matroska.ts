/**
 * Matroska and WebM. Everything in the file names places by their distance from the start of the segment, so a write
 * lays the segment's parts out again: the parts that changed are new, the clusters are copied, and the two indexes
 * (`SeekHead` and `Cues`) get the new places. Places are written at a fixed width, so the layout is known in one pass.
 */
import { concat, fromUtf8, joinValues, latin1, readExact, sniffImage, splitValues, u32be, u64be, utf8, view } from './bytes';
import { FRONT_COVER, MetadataError, type CustomTag, type Engine, type FieldId, type Fields, type FileInfo, type Part, type Picture, type Source, type TagEdit } from './types';

const ID = {
  ebml: 0x1a45dfa3, docType: 0x4282, segment: 0x18538067, seekHead: 0x114d9b74, seek: 0x4dbb, seekId: 0x53ab, seekPosition: 0x53ac, info: 0x1549a966,
  title: 0x7ba9, scale: 0x2ad7b1, duration: 0x4489, dateUtc: 0x4461, tracks: 0x1654ae6b, track: 0xae, trackType: 0x83, video: 0xe0, width: 0xb0, height: 0xba, audio: 0xe1,
  rate: 0xb5, channels: 0x9f, cluster: 0x1f43b675, cues: 0x1c53bb6b, cuePoint: 0xbb, cuePositions: 0xb7, cueCluster: 0xf1, attachments: 0x1941a469,
  attached: 0x61a7, fileName: 0x466e, fileMime: 0x4660, fileData: 0x465c, fileUid: 0x46ae, fileDescription: 0x467e, tags: 0x1254c367, tag: 0x7373,
  targets: 0x63c0, targetLevel: 0x68ca, targetName: 0x63ca, simple: 0x67c8, tagName: 0x45a3, tagString: 0x4487, tagLanguage: 0x447a, tagDefault: 0x4484,
  void: 0xec, crc: 0xbf,
} as const;

interface Element {
  id: number;
  start: number;
  body: number;
  end: number;
  /** A live recording leaves the size out. */
  unknown?: boolean;
}

/** A variable-length number at `at`: its value, its length, and whether it is the "unknown" value. */
function vint(b: Uint8Array, at: number, keepMarker: boolean): { value: number; length: number; unknown: boolean } | null {
  const first = b[at];
  if (!first) return null;
  const length = Math.clz32(first) - 23;
  if (at + length > b.length) return null;
  let value = keepMarker ? first : first & (0xff >> length);
  let ones = (first & (0xff >> length)) === 0xff >> length;
  for (let i = 1; i < length; i++) {
    value = value * 256 + b[at + i]!;
    ones &&= b[at + i] === 0xff;
  }
  return { value, length, unknown: ones };
}

function headerAt(b: Uint8Array, at: number): { id: number; head: number; size: number; unknown: boolean } | null {
  const id = vint(b, at, true);
  if (!id || id.length > 4) return null;
  const size = vint(b, at + id.length, false);
  return size ? { id: id.value, head: id.length + size.length, size: size.value, unknown: size.unknown } : null;
}

function elements(b: Uint8Array, start = 0, end = b.length): Element[] {
  const out: Element[] = [];
  let at = start;
  while (at < end) {
    const h = headerAt(b, at);
    if (!h || at + h.head + h.size > end) break;
    out.push({ id: h.id, start: at, body: at + h.head, end: at + h.head + h.size });
    at += h.head + h.size;
  }
  return out;
}

const inside = (b: Uint8Array, e: Element | undefined): Uint8Array => (e ? b.slice(e.body, e.end) : new Uint8Array(0));
const first = (b: Uint8Array, id: number): Element | undefined => elements(b).find((e) => e.id === id);
const uint = (b: Uint8Array): number => b.reduce((n, x) => n * 256 + x, 0);
const text = (b: Uint8Array): string => fromUtf8(b).replace(/\0+$/, '');
const float = (b: Uint8Array): number => (b.length === 8 ? view(b).getFloat64(0) : b.length === 4 ? view(b).getFloat32(0) : 0);

function idBytes(id: number): Uint8Array {
  const all = u32be(id);
  return all.subarray(id > 0xffffff ? 0 : id > 0xffff ? 1 : id > 0xff ? 2 : 3);
}

/** A size in 8 bytes, which holds any. */
function sizeBytes(n: number): Uint8Array {
  if (n < 126) return Uint8Array.of(0x80 | n);
  const b = u64be(n);
  b[0] = 0x01;
  return b;
}

const element = (id: number, ...body: Uint8Array[]): Uint8Array => {
  const data = concat(body);
  return concat([idBytes(id), sizeBytes(data.length), data]);
};

function uintBytes(n: number): Uint8Array {
  const all = u64be(n);
  const lead = all.findIndex((x) => x !== 0);
  return all.subarray(lead === -1 ? 7 : lead);
}

/* Tags: named values, each about the file, its season or its show. */

interface Simple {
  name: string;
  value: string;
}
interface TagGroup {
  level: number;
  /** The target as it was read. One that names a track or chapter is never edited. */
  targets: Uint8Array;
  scoped: boolean;
  simples: Simple[];
  raw?: Uint8Array;
}

/** Where each field is kept: a target level (50 the film or episode, 60 the season, 70 the show) and a name. */
const NAMES: Partial<Record<FieldId, readonly [level: number, ...names: string[]]>> = {
  show: [70, 'TITLE'], season: [60, 'PART_NUMBER'], episode: [50, 'PART_NUMBER'], date: [50, 'DATE_RELEASED', 'DATE_RECORDED', 'DATE'], genre: [50, 'GENRE'],
  artist: [50, 'ARTIST', 'LEAD_PERFORMER', 'ACTOR'], director: [50, 'DIRECTOR'], description: [50, 'DESCRIPTION', 'SUMMARY'], longDescription: [50, 'SYNOPSIS'],
  comment: [50, 'COMMENT'], copyright: [50, 'COPYRIGHT'], network: [50, 'PUBLISHER', 'DISTRIBUTED_BY'], keywords: [50, 'KEYWORDS'], language: [50, 'LANGUAGE'],
  album: [50, 'ALBUM'], composer: [50, 'COMPOSER'], software: [50, 'ENCODER'],
};
export const MKV_FIELDS: readonly FieldId[] = [
  'title', 'show', 'season', 'episode', 'date', 'genre', 'artist', 'director', 'description', 'longDescription', 'comment', 'copyright', 'network', 'keywords', 'album', 'composer', 'software',
];

const MULTI: ReadonlySet<FieldId> = new Set(['genre', 'artist', 'director']);

function parseTags(b: Uint8Array): TagGroup[] {
  return elements(b).filter((e) => e.id === ID.tag).map((e) => {
    const body = inside(b, e);
    const targets = inside(body, first(body, ID.targets));
    const level = first(targets, ID.targetLevel);
    return {
      raw: b.slice(e.start, e.end),
      targets,
      level: level ? uint(inside(targets, level)) : 50,
      scoped: elements(targets).some((t) => t.id !== ID.targetLevel && t.id !== ID.targetName && uint(inside(targets, t)) !== 0),
      simples: elements(body).filter((s) => s.id === ID.simple).map((s) => {
        const c = inside(body, s);
        return { name: text(inside(c, first(c, ID.tagName))), value: text(inside(c, first(c, ID.tagString))) };
      }),
    };
  });
}

function fieldOf(level: number, name: string): FieldId | null {
  for (const [field, [at, ...names]] of Object.entries(NAMES) as [FieldId, [number, ...string[]]][]) if (at === level && names.includes(name.toUpperCase())) return field;
  // The file's own title lives in its header; a tag may repeat it.
  return level === 50 && name.toUpperCase() === 'TITLE' ? 'title' : null;
}

function readTags(groups: readonly TagGroup[], title: string): { fields: Fields; custom: CustomTag[] } {
  const values = new Map<FieldId, string[]>();
  const custom: CustomTag[] = [];
  for (const g of groups) {
    if (g.scoped) continue;
    for (const s of g.simples) {
      if (!s.value) continue;
      const field = fieldOf(g.level, s.name);
      if (field) values.set(field, [...(values.get(field) ?? []), s.value]);
      else if (g.level === 50) custom.push({ key: s.name, value: s.value });
    }
  }
  const fields: Fields = {};
  for (const [field, list] of values) fields[field] = MULTI.has(field) ? joinValues(list) : list[0]!;
  if (title) fields.title = title;
  return { fields, custom };
}

function editTags(groups: readonly TagGroup[], edit: TagEdit): TagGroup[] {
  const out = edit.strip ? [] : groups.map((g) => ({ ...g, simples: [...g.simples] }));
  const drop = (test: (level: number, s: Simple) => boolean) => {
    for (const g of out) {
      if (g.scoped) continue;
      const kept = g.simples.filter((s) => !test(g.level, s));
      if (kept.length === g.simples.length) continue;
      g.simples = kept;
      delete g.raw;
    }
  };
  const add = (level: number, name: string, value: string) => {
    let g = out.find((x) => x.level === level && !x.scoped);
    if (!g) {
      const kind = level === 70 ? 'COLLECTION' : level === 60 ? 'SEASON' : 'EPISODE';
      g = { level, scoped: false, simples: [], targets: concat([element(ID.targetLevel, uintBytes(level)), ...(level > 50 ? [element(ID.targetName, latin1(kind))] : [])]) };
      out.push(g);
    }
    g.simples.push({ name, value });
    delete g.raw;
  };
  for (const [field, value] of Object.entries(edit.fields) as [FieldId, string][]) {
    drop((level, s) => fieldOf(level, s.name) === field);
    const place = NAMES[field];
    if (!place || !value) continue;
    for (const v of MULTI.has(field) ? splitValues(value) : [value]) add(place[0], place[1]!, v);
  }
  if (edit.custom) {
    drop((level, s) => level === 50 && !fieldOf(50, s.name));
    for (const { key, value } of edit.custom) if (key.trim() && value) add(50, key.trim().toUpperCase().replace(/\s+/g, '_'), value);
  }
  return out.filter((g) => g.raw || g.simples.length);
}

function buildTags(groups: readonly TagGroup[]): Uint8Array {
  if (!groups.length) return new Uint8Array(0);
  return element(
    ID.tags,
    ...groups.map(
      (g) =>
        g.raw ??
        element(
          ID.tag,
          element(ID.targets, g.targets),
          ...g.simples.map((s) => element(ID.simple, element(ID.tagName, utf8(s.name)), element(ID.tagLanguage, latin1('und')), element(ID.tagDefault, Uint8Array.of(1)), element(ID.tagString, utf8(s.value)))),
        ),
    ),
  );
}

/* Attachments: covers by their well-known names, and fonts, which are left alone. */

const COVER_NAME = /^(small_)?cover(_land)?\.(jpe?g|png)$/i;

function attachments(b: Uint8Array): { raw: Uint8Array; cover: Picture | null }[] {
  return elements(b).filter((e) => e.id === ID.attached).map((e) => {
    const body = inside(b, e);
    const name = text(inside(body, first(body, ID.fileName)));
    const raw = b.slice(e.start, e.end);
    if (!COVER_NAME.test(name)) return { raw, cover: null };
    const data = inside(body, first(body, ID.fileData));
    return { raw, cover: { type: /^cover\./i.test(name) ? FRONT_COVER : 0, mime: sniffImage(data) ?? text(inside(body, first(body, ID.fileMime))), data, description: '' } };
  });
}

function buildAttachments(old: Uint8Array, edit: TagEdit): Uint8Array {
  // Fonts belong to the subtitles, so even a strip keeps them.
  const kept = attachments(old).filter((a) => !a.cover || (!edit.pictures && !edit.strip)).map((a) => a.raw);
  const covers = [...(edit.pictures ?? [])].sort((a, b) => Number(b.type === FRONT_COVER) - Number(a.type === FRONT_COVER)).slice(0, 2).map((p, i) => {
    const ext = p.mime === 'image/png' ? 'png' : 'jpg';
    return element(
      ID.attached,
      element(ID.fileName, latin1(`${i ? 'small_cover' : 'cover'}.${ext}`)),
      element(ID.fileMime, latin1(p.mime)),
      element(ID.fileUid, uintBytes(1 + Math.floor(Math.random() * 2 ** 48))),
      element(ID.fileData, p.data),
    );
  });
  const all = [...kept, ...covers];
  return all.length ? element(ID.attachments, ...all) : new Uint8Array(0);
}

/* The file. */

interface Layout {
  head: Uint8Array;
  docType: string;
  /** The segment's children, by their places in the file. */
  parts: Element[];
  segment: Element;
}

async function layout(src: Source): Promise<Layout> {
  const start = await src.read(0, 4096);
  const ebml = headerAt(start, 0);
  if (ebml?.id !== ID.ebml) throw new MetadataError('damaged', 'no EBML header');
  const headEnd = ebml.head + ebml.size;
  const head = start.slice(0, headEnd);
  const docType = text(inside(head.subarray(ebml.head), first(head.subarray(ebml.head), ID.docType)));
  const s = headerAt(start, headEnd);
  if (s?.id !== ID.segment) throw new MetadataError('damaged', 'no segment');
  const body = headEnd + s.head;
  const segment: Element = { id: ID.segment, start: headEnd, body, end: s.unknown ? src.size : Math.min(src.size, body + s.size), unknown: s.unknown };
  const parts: Element[] = [];
  let at = body;
  while (at < segment.end) {
    const h = headerAt(await src.read(at, at + 12), 0);
    if (!h) break;
    // Where a live cluster ends can only be told by reading all of it.
    if (h.unknown) throw new MetadataError('layout', 'live recording');
    parts.push({ id: h.id, start: at, body: at + h.head, end: Math.min(segment.end, at + h.head + h.size) });
    at += h.head + h.size;
  }
  return { head, docType, parts, segment };
}

const SINGLE: readonly number[] = [ID.info, ID.tracks, ID.cues, ID.attachments, ID.tags];

export const matroskaEngine: Engine = {
  async read(src) {
    const { docType, parts } = await layout(src);
    const part = async (id: number) => {
      const e = parts.find((p) => p.id === id);
      return e ? readExact(src, e.body, e.end) : new Uint8Array(0);
    };
    const info = await part(ID.info);
    const tags = readTags(parseTags(await part(ID.tags)), text(inside(info, first(info, ID.title))));
    const facts = movieInfo(info, await part(ID.tracks), src.size);
    return {
      tags: { ...tags, pictures: attachments(await part(ID.attachments)).flatMap((a) => a.cover ?? []) },
      info: { ...facts.info, format: docType === 'webm' ? 'WebM' : 'Matroska' },
      family: facts.video ? 'video' : 'audio',
    };
  },
  async write(src, edit) {
    const { head, parts, segment } = await layout(src);
    const load = async (id: number) => {
      const e = parts.find((p) => p.id === id);
      return e ? readExact(src, e.body, e.end) : new Uint8Array(0);
    };
    const groups = editTags(parts.filter((p) => p.id === ID.tags).length ? parseTags(await load(ID.tags)) : [], edit);
    const oldInfo = await load(ID.info);
    // A checksum covers its parent's bytes, so a rewritten parent goes without one.
    const dropped = [ID.crc, ...(edit.fields.title !== undefined || edit.strip ? [ID.title] : []), ...(edit.strip ? [ID.dateUtc] : [])] as number[];
    const info = element(
      ID.info,
      ...elements(oldInfo).filter((e) => !dropped.includes(e.id)).map((e) => oldInfo.slice(e.start, e.end)),
      ...(edit.fields.title ? [element(ID.title, utf8(edit.fields.title))] : []),
    );
    const made = new Map<number, Uint8Array>([[ID.info, info], [ID.tags, buildTags(groups)], [ID.attachments, buildAttachments(await load(ID.attachments), edit)]]);
    const cues = await load(ID.cues);

    // The new order: the index of places, then the parts as they were, with tags or covers the file did not have last.
    interface Slot {
      id: number;
      size: number;
      old?: Element;
      bytes?: Uint8Array;
    }
    const slots: Slot[] = [];
    const seen = new Set<number>();
    for (const e of parts) {
      if (e.id === ID.seekHead || e.id === ID.void || e.id === ID.crc) continue;
      const bytes = made.get(e.id);
      if (bytes) {
        if (!seen.has(e.id) && bytes.length) slots.push({ id: e.id, size: bytes.length, bytes });
        seen.add(e.id);
      } else if (e.id === ID.cues) slots.push({ id: e.id, size: moveCues(cues, () => 0).length, old: e });
      else slots.push({ id: e.id, size: e.end - e.start, old: e });
    }
    for (const [id, bytes] of made) if (!seen.has(id) && bytes.length) slots.push({ id, size: bytes.length, bytes });

    const indexed = slots.filter((s, i) => SINGLE.includes(s.id) && slots.findIndex((x) => x.id === s.id) === i);
    const seekHead = (place: (s: Slot) => number) =>
      element(ID.seekHead, ...indexed.map((s) => element(ID.seek, element(ID.seekId, idBytes(s.id)), element(ID.seekPosition, u64be(place(s))))));
    const places = new Map<Slot, number>();
    const moved = new Map<number, number>();
    let at = seekHead(() => 0).length;
    for (const s of slots) {
      places.set(s, at);
      if (s.old) moved.set(s.old.start - segment.body, at);
      at += s.size;
    }
    const out: Part[] = [head, concat([idBytes(ID.segment), sizeOf8(at)]), seekHead((s) => places.get(s) ?? 0)];
    for (const s of slots) {
      if (s.bytes) out.push(s.bytes);
      else if (s.id === ID.cues) out.push(moveCues(cues, (old) => moved.get(old) ?? old));
      else out.push({ start: s.old!.start, end: s.old!.end });
    }
    return out;
  },
};

function sizeOf8(n: number): Uint8Array {
  const b = u64be(n);
  b[0] = 0x01;
  return b;
}

/** The seek index with every cluster's place put through `place`, at a fixed width. */
function moveCues(b: Uint8Array, place: (old: number) => number): Uint8Array {
  const parts = elements(b).filter((e) => e.id !== ID.crc).map((point) => {
    if (point.id !== ID.cuePoint) return b.slice(point.start, point.end);
    const body = inside(b, point);
    return element(
      ID.cuePoint,
      ...elements(body).map((c) => {
        if (c.id !== ID.cuePositions) return body.slice(c.start, c.end);
        const pos = inside(body, c);
        return element(ID.cuePositions, ...elements(pos).map((p) => (p.id === ID.cueCluster ? element(ID.cueCluster, u64be(place(uint(inside(pos, p))))) : pos.slice(p.start, p.end))));
      }),
    );
  });
  return element(ID.cues, ...parts);
}

function movieInfo(info: Uint8Array, tracks: Uint8Array, bytes: number): { info: Omit<FileInfo, 'format'>; video: boolean } {
  const out: Omit<FileInfo, 'format'> = {};
  const scale = uint(inside(info, first(info, ID.scale))) || 1_000_000;
  const seconds = (float(inside(info, first(info, ID.duration))) * scale) / 1e9;
  if (seconds > 0) Object.assign(out, { seconds, bitrate: Math.round((bytes * 8) / seconds) });
  let video = false;
  for (const e of elements(tracks).filter((x) => x.id === ID.track)) {
    const body = inside(tracks, e);
    const v = inside(body, first(body, ID.video));
    const a = inside(body, first(body, ID.audio));
    if (v.length) {
      video = true;
      out.width ??= uint(inside(v, first(v, ID.width)));
      out.height ??= uint(inside(v, first(v, ID.height)));
    } else if (a.length) {
      out.sampleRate ??= Math.round(float(inside(a, first(a, ID.rate)))) || 8000;
      out.channels ??= uint(inside(a, first(a, ID.channels))) || 1;
    }
  }
  return { info: out, video };
}
