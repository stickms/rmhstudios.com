/**
 * Which fields each kind of file offers, and how they are arranged: the ones a group of files usually shares (an
 * album's artist, a show's season), the ones that differ per file and sit in its row, and the rest. Pure data; the
 * translated names are in `components/toolbox/metadata/field-copy.ts`.
 */
import type { Family, FieldId } from './types';

export type FieldInput = 'text' | 'long' | 'number' | 'date' | 'list' | 'switch' | 'rating' | 'place' | 'genre' | 'mediaKind' | 'ageRating' | 'manga';

const INPUTS: Partial<Record<FieldId, FieldInput>> = {
  description: 'long', longDescription: 'long', comment: 'long', lyrics: 'long', date: 'date', originalDate: 'date', modified: 'date', genre: 'genre', keywords: 'list', compilation: 'switch',
  rating: 'rating', gps: 'place', track: 'number', trackTotal: 'number', disc: 'number', discTotal: 'number', season: 'number', episode: 'number', bpm: 'number', issueCount: 'number',
  volume: 'number', mediaKind: 'mediaKind', ageRating: 'ageRating', manga: 'manga', artist: 'list', albumArtist: 'text', composer: 'list',
};
export const fieldInput = (field: FieldId): FieldInput => INPUTS[field] ?? 'text';

export interface Layout {
  /** Fields a group usually has in common, offered for all its files at once. */
  shared: readonly FieldId[];
  /** The number that orders a group's files: a track, an episode, a book in its series. */
  order: FieldId | null;
  /** The order's total, and the part it restarts in (a disc). */
  total?: FieldId;
  part?: FieldId;
  partTotal?: FieldId;
  /** Fields edited in the file's own row, beside the number. */
  row: readonly FieldId[];
  /** The other fields worth showing first. */
  main: readonly FieldId[];
  /** Everything else, behind "More fields". */
  more: readonly FieldId[];
}

export const LAYOUTS: Record<Family, Layout> = {
  audio: {
    shared: ['album', 'albumArtist', 'date', 'genre'],
    order: 'track',
    total: 'trackTotal',
    part: 'disc',
    partTotal: 'discTotal',
    row: ['title', 'artist'],
    main: ['composer', 'comment', 'lyrics', 'rating'],
    more: [
      'compilation', 'publisher', 'catalog', 'barcode', 'isrc', 'copyright', 'originalDate', 'discSubtitle', 'lyricist', 'conductor', 'remixer', 'grouping', 'bpm', 'key', 'mood',
      'language', 'narrator', 'series', 'seriesIndex', 'titleSort', 'artistSort', 'albumSort', 'albumArtistSort', 'composerSort', 'encodedBy', 'url', 'description', 'longDescription',
    ],
  },
  video: {
    shared: ['show', 'season', 'date', 'genre'],
    order: 'episode',
    row: ['title'],
    main: ['description', 'artist', 'director', 'gps'],
    more: ['longDescription', 'network', 'mediaKind', 'comment', 'copyright', 'keywords', 'publisher', 'titleSort', 'composer', 'album', 'make', 'model', 'software', 'encodedBy'],
  },
  image: {
    shared: ['artist', 'copyright', 'keywords', 'gps'],
    order: null,
    row: ['title'],
    main: ['description', 'date', 'rating'],
    more: ['comment', 'make', 'model', 'lens', 'altitude', 'software'],
  },
  book: {
    shared: ['artist', 'series', 'publisher', 'language'],
    order: 'seriesIndex',
    row: ['title'],
    main: ['date', 'keywords', 'description', 'isbn'],
    more: ['authorSort', 'titleSort', 'translator', 'illustrator', 'editor', 'copyright'],
  },
  comic: {
    shared: ['series', 'volume', 'publisher', 'artist'],
    order: 'seriesIndex',
    total: 'issueCount',
    row: ['title'],
    main: ['date', 'genre', 'description', 'penciller'],
    more: ['inker', 'colorist', 'letterer', 'coverArtist', 'editor', 'translator', 'keywords', 'language', 'ageRating', 'manga', 'url', 'comment'],
  },
  document: {
    shared: ['artist', 'company', 'keywords', 'category'],
    order: null,
    row: ['title'],
    main: ['subject', 'comment', 'date', 'modified'],
    more: ['lastModifiedBy', 'manager', 'language', 'copyright', 'software', 'producer'],
  },
};

/** Every field of a family that `supported` holds, in the order an editor lists them. */
export function familyFields(family: Family, supported: ReadonlySet<FieldId>): { main: FieldId[]; more: FieldId[] } {
  const l = LAYOUTS[family];
  const order = [l.order, l.total, l.part, l.partTotal].filter((f): f is FieldId => Boolean(f));
  const keep = (list: readonly FieldId[]) => list.filter((f) => supported.has(f));
  return { main: keep([...l.row, ...l.shared, ...order, ...l.main]), more: keep(l.more) };
}

/** A year, a month, a day or a day and time: what every format here can hold. */
export function isValidDate(value: string): boolean {
  const m = /^(\d{4})(?:-(\d\d)(?:-(\d\d)(?:[T ]\d\d:\d\d(?::\d\d(?:\.\d+)?)?(?:Z|[+-]\d\d:?\d\d)?)?)?)?$/.exec(value);
  return Boolean(m) && (!m![2] || (Number(m![2]) >= 1 && Number(m![2]) <= 12)) && (!m![3] || (Number(m![3]) >= 1 && Number(m![3]) <= 31));
}

/** The file picker's filter. A name not on it can still be dropped, and is then looked at by its content. */
export const ACCEPT = [
  'audio/*', 'video/*', 'image/jpeg', 'image/png', 'image/webp', 'image/heic', 'image/heif', 'image/avif', 'application/pdf', 'application/epub+zip',
  ...'mp3 aac flac ogg oga opus m4a m4b m4r wav aif aiff ape wv mpc tta mp4 m4v mov 3gp mkv mka webm jpg jpeg png webp heic heif avif epub cbz pdf docx docm dotx xlsx xlsm pptx pptm odt ods odp odg zip 7z rar tar tgz tbz2 txz gz bz2 xz'.split(' ').map((e) => `.${e}`),
].join(',');
