/**
 * The metadata editor's shared vocabulary (`/tools/metadata`).
 *
 * Every format is read into the same shape: named fields (all strings, so a half-typed value is never rewritten),
 * pictures, and the file's own other tags as `custom` pairs. An engine is handed only what changed, and leaves every
 * byte it was not asked about alone. Nothing here re-encodes sound, video or pictures.
 */

/** What a file is, which decides the fields and the group tools it gets. */
export type Family = 'audio' | 'video' | 'image' | 'book' | 'comic' | 'document';

export type FieldId =
  // Shared by most families.
  | 'title' | 'artist' | 'date' | 'genre' | 'description' | 'comment' | 'copyright' | 'publisher' | 'language' | 'keywords'
  | 'titleSort' | 'rating' | 'url'
  // Music.
  | 'album' | 'albumArtist' | 'track' | 'trackTotal' | 'disc' | 'discTotal' | 'discSubtitle' | 'composer' | 'lyricist'
  | 'conductor' | 'remixer' | 'grouping' | 'bpm' | 'key' | 'mood' | 'catalog' | 'isrc' | 'barcode' | 'encodedBy' | 'lyrics'
  | 'compilation' | 'originalDate' | 'artistSort' | 'albumSort' | 'albumArtistSort' | 'composerSort' | 'narrator'
  // Series: books, comics and audiobooks.
  | 'series' | 'seriesIndex'
  // Video.
  | 'show' | 'season' | 'episode' | 'network' | 'director' | 'longDescription' | 'mediaKind'
  // Books and comics.
  | 'authorSort' | 'isbn' | 'translator' | 'illustrator' | 'volume' | 'issueCount' | 'penciller' | 'inker' | 'colorist'
  | 'letterer' | 'coverArtist' | 'editor' | 'ageRating' | 'manga'
  // Documents.
  | 'subject' | 'category' | 'company' | 'manager' | 'lastModifiedBy' | 'modified' | 'software' | 'producer'
  // Pictures.
  | 'make' | 'model' | 'lens' | 'gps' | 'altitude';

export type Fields = Partial<Record<FieldId, string>>;

export interface Picture {
  /** The ID3 and FLAC picture type: 3 is the front cover, 4 the back, 5 a leaflet page, 6 the disc, 8 the artist. */
  type: number;
  mime: string;
  data: Uint8Array;
  description: string;
}

export const FRONT_COVER = 3;

/** A tag the editor has no named field for, by the file's own name for it. */
export interface CustomTag {
  key: string;
  value: string;
}

export interface Tags {
  fields: Fields;
  pictures: Picture[];
  custom: CustomTag[];
}

/** Facts about the file that are shown and never written. */
export interface FileInfo {
  /** The container and tag kinds, as names that are not translated: "MP3, ID3v2.3". */
  format: string;
  seconds?: number;
  /** Bits per second. */
  bitrate?: number;
  sampleRate?: number;
  channels?: number;
  width?: number;
  height?: number;
  pages?: number;
  /** Exposure facts of a photo, already formatted ("1/250 s", "f/2.8", "ISO 100", "35 mm"). */
  exposure?: string;
}

export interface ReadResult {
  tags: Tags;
  info: FileInfo;
  /** Set when the content says what the name does not: an MP4 that holds only sound. */
  family?: Family;
  /** A picture that stands for the file and cannot be changed here, such as a comic's first page. */
  preview?: Picture;
}

/** What to change. A field that is absent is left alone; an empty string removes it. */
export interface TagEdit {
  fields: Fields;
  /** The full new list of pictures, when they changed. */
  pictures?: Picture[];
  /** The full new list of custom tags, when they changed. */
  custom?: CustomTag[];
  /** Drop every tag in the file first, known to the editor or not, then write `fields`, `pictures` and `custom`. */
  strip?: boolean;
}

export interface WriteOptions {
  /** The ID3 version MP3, WAV and AIFF files get. `keep` leaves a file's own version, and starts new tags as 2.3. */
  id3: 'keep' | '2.3' | '2.4';
  /** The old 128-byte tag at the end of an MP3: `keep` updates one that is there, `always` adds one, `never` removes it. */
  id3v1: 'keep' | 'always' | 'never';
}

export const DEFAULT_WRITE_OPTIONS: WriteOptions = { id3: 'keep', id3v1: 'keep' };

/** Random access to a file, so a video of several gigabytes is never read whole. */
export interface Source {
  size: number;
  /** The bytes from `start` to `end`, cut short at the end of the file. */
  read(start: number, end: number): Promise<Uint8Array>;
}

/** A piece of the output: new bytes, or a range copied from the source as it is. */
export type Part = Uint8Array | { start: number; end: number };

export interface Engine {
  read(src: Source): Promise<ReadResult>;
  write(src: Source, edit: TagEdit, options: WriteOptions): Promise<Part[]>;
}

export type MetadataFailure =
  /** The file does not have the structure its type promises. */
  | 'damaged'
  /** A password protects it. */
  | 'encrypted'
  /** A digital signature covers it, which any change would break. */
  | 'signed'
  /** A layout of this format the editor cannot rewrite safely. */
  | 'layout'
  /** The new tags do not fit the format's limits. */
  | 'too-large'
  /** The format cannot hold this change, such as a new location in a HEIC with no EXIF. */
  | 'no-room'
  /** An archive that has to be unpacked with another program. */
  | 'archive';

export class MetadataError extends Error {
  constructor(
    readonly reason: MetadataFailure,
    detail = '',
  ) {
    super(detail ? `${reason}: ${detail}` : reason);
    this.name = 'MetadataError';
  }
}

export function emptyTags(): Tags {
  return { fields: {}, pictures: [], custom: [] };
}
