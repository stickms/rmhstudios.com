/** Vorbis comments and the FLAC picture block: the tag that FLAC, Ogg Vorbis and Opus files share. */
import { concat, fromLatin1, fromUtf8, imageSize, latin1, sniffImage, u32be, u32le, utf8, view } from './bytes';
import { editNamed, readNamed, type NamedStyle, type Pair } from './named';
import { MetadataError, type FieldId, type Picture, type TagEdit, type Tags } from './types';

export interface Comments {
  vendor: Uint8Array;
  pairs: Pair[];
}

const STYLE: NamedStyle = {
  total: 'names',
  names: {
    title: ['TITLE'], artist: ['ARTIST'], album: ['ALBUM'], albumArtist: ['ALBUMARTIST', 'ALBUM ARTIST'], date: ['DATE', 'YEAR'], genre: ['GENRE'],
    track: ['TRACKNUMBER', 'TRACK'], trackTotal: ['TRACKTOTAL', 'TOTALTRACKS'], disc: ['DISCNUMBER', 'DISC'], discTotal: ['DISCTOTAL', 'TOTALDISCS'],
    discSubtitle: ['DISCSUBTITLE'], composer: ['COMPOSER'], lyricist: ['LYRICIST'], conductor: ['CONDUCTOR'], remixer: ['REMIXER'],
    grouping: ['GROUPING', 'CONTENTGROUP'], bpm: ['BPM', 'TEMPO'], key: ['KEY', 'INITIALKEY'], mood: ['MOOD'], publisher: ['LABEL', 'ORGANIZATION', 'PUBLISHER'],
    catalog: ['CATALOGNUMBER', 'LABELNO'], isrc: ['ISRC'], barcode: ['BARCODE', 'UPC', 'EAN'], language: ['LANGUAGE'], copyright: ['COPYRIGHT'],
    encodedBy: ['ENCODEDBY', 'ENCODED-BY'], comment: ['COMMENT', 'DESCRIPTION'], lyrics: ['LYRICS', 'UNSYNCEDLYRICS'], compilation: ['COMPILATION'],
    originalDate: ['ORIGINALDATE', 'ORIGINALYEAR'], titleSort: ['TITLESORT'], artistSort: ['ARTISTSORT'], albumSort: ['ALBUMSORT'],
    albumArtistSort: ['ALBUMARTISTSORT'], composerSort: ['COMPOSERSORT'], narrator: ['NARRATOR'], series: ['SERIES'], seriesIndex: ['SERIES-PART'],
    url: ['WEBSITE', 'CONTACT', 'URL'],
  },
};

export const VORBIS_FIELDS = Object.keys(STYLE.names) as FieldId[];

const PICTURE_KEY = 'METADATA_BLOCK_PICTURE';
const isPictureKey = (key: string): boolean => /^(METADATA_BLOCK_PICTURE|COVERART|COVERARTMIME)$/i.test(key);

export function parseComments(b: Uint8Array): Comments {
  const v = view(b);
  const text = (at: number): Uint8Array => {
    if (at + 4 > b.length) throw new MetadataError('damaged', 'comments');
    const size = v.getUint32(at, true);
    if (at + 4 + size > b.length) throw new MetadataError('damaged', 'comments');
    return b.slice(at + 4, at + 4 + size);
  };
  const vendor = text(0);
  let at = 4 + vendor.length;
  const count = at + 4 <= b.length ? v.getUint32(at, true) : 0;
  at += 4;
  const pairs: Pair[] = [];
  for (let i = 0; i < count; i++) {
    const raw = text(at);
    at += 4 + raw.length;
    const s = fromUtf8(raw);
    const eq = s.indexOf('=');
    if (eq > 0) pairs.push([s.slice(0, eq), s.slice(eq + 1)]);
  }
  return { vendor, pairs };
}

export function buildComments({ vendor, pairs }: Comments): Uint8Array {
  return concat([
    u32le(vendor.length),
    vendor,
    u32le(pairs.length),
    ...pairs.flatMap(([key, value]) => {
      const b = utf8(`${key}=${value}`);
      return [u32le(b.length), b];
    }),
  ]);
}

export function parsePicture(b: Uint8Array): Picture | null {
  if (b.length < 32) return null;
  const v = view(b);
  const type = v.getUint32(0);
  let at = 4;
  const mimeSize = v.getUint32(at);
  const claimed = fromLatin1(b.subarray(at + 4, at + 4 + mimeSize));
  at += 4 + mimeSize;
  if (at + 4 > b.length) return null;
  const descSize = v.getUint32(at);
  const description = fromUtf8(b.subarray(at + 4, at + 4 + descSize));
  at += 4 + descSize + 16;
  if (at + 4 > b.length || claimed === '-->') return null;
  const data = b.slice(at + 4, at + 4 + v.getUint32(at));
  return data.length ? { type, mime: sniffImage(data) ?? claimed, data, description } : null;
}

export function buildPicture(p: Picture): Uint8Array {
  const size = imageSize(p.data);
  const mime = latin1(p.mime);
  const description = utf8(p.description);
  return concat([
    u32be(p.type),
    u32be(mime.length),
    mime,
    u32be(description.length),
    description,
    u32be(size?.width ?? 0),
    u32be(size?.height ?? 0),
    u32be(size ? 24 : 0),
    u32be(0),
    u32be(p.data.length),
    p.data,
  ]);
}

function fromBase64(s: string): Uint8Array | null {
  try {
    const raw = atob(s.replace(/\s+/g, ''));
    const out = new Uint8Array(raw.length);
    for (let i = 0; i < raw.length; i++) out[i] = raw.charCodeAt(i);
    return out;
  } catch {
    return null;
  }
}
const toBase64 = (b: Uint8Array): string => btoa(fromLatin1(b));

/** The pictures kept inside comments, as Ogg files do. */
function commentPictures(pairs: readonly Pair[]): Picture[] {
  return pairs.flatMap(([key, value]) => {
    if (!isPictureKey(key) || /MIME$/i.test(key)) return [];
    const b = fromBase64(value);
    if (!b) return [];
    if (key.toUpperCase() === PICTURE_KEY) return parsePicture(b) ?? [];
    const mime = sniffImage(b);
    return mime ? [{ type: 3, mime, data: b, description: '' }] : [];
  });
}

export function readComments(c: Comments): Tags {
  return { ...readNamed(c.pairs.filter(([k]) => !isPictureKey(k)), STYLE), pictures: commentPictures(c.pairs) };
}

/** `c` with `edit` applied. With `inlinePictures` (Ogg), the pictures are comments too; FLAC keeps them in blocks. */
export function editComments(c: Comments, edit: TagEdit, inlinePictures: boolean): Comments {
  const pictures = edit.strip || edit.pictures ? [] : c.pairs.filter(([k]) => isPictureKey(k));
  const pairs = editNamed(c.pairs.filter(([k]) => !isPictureKey(k)), edit, STYLE);
  // "=" ends a name, and only printable ASCII may be in one.
  const clean = pairs.map(([k, v]): Pair => [k.replace(/[^\x20-\x3c\x3e-\x7d]/g, '_'), v]);
  const added = inlinePictures ? (edit.pictures ?? []).map((p): Pair => [PICTURE_KEY, toBase64(buildPicture(p))]) : [];
  return { vendor: c.vendor, pairs: [...clean, ...pictures, ...added] };
}
