/**
 * RMH Studios — Library types (client-safe).
 *
 * The library used to be a static catalog of PDFs bundled in `public/library`, keyed by
 * `data/library-metadata.json`. Those books were migrated into object storage as
 * LibraryDocument rows, the bundled files and the catalog were removed, and the database
 * (see library.server.ts) is the only source of truth. This file keeps the `LibraryBook`
 * shape the shelf, the readers and the API share. Pure types: no fs, no secrets.
 */

/** A table-of-contents entry: a chapter/section title and the page it starts on. */
export type TocEntry = {
  title: string;
  page: number;
  depth?: number;
};

export type LibraryBook = {
  /** URL-safe identifier derived from the filename. */
  slug: string;
  /** Original filename of the upload (e.g. "everything-platform.pdf"). */
  filename: string;
  /** Public URL the browser can fetch the PDF from. */
  url: string;
  /** Clean, human-readable title (DeepSeek-generated). */
  title: string;
  /** One-sentence description (DeepSeek-generated; may be empty). */
  description: string;
  /** Total page count (for EPUBs, the number of spine documents/sections). */
  pages: number;
  /** Document format: PDFs render in the 3D book reader, EPUBs in the EPUB reader. */
  format: 'pdf' | 'epub';
  /** Public URL of the rendered first-page cover image, or null if none. */
  coverUrl: string | null;
  /** Deterministic accent hue (0–360) used for the spine tint / cover fallback. */
  hue: number;
  /** Pre-computed table of contents (chapter → page), when known. May be empty. */
  toc: TocEntry[];
  /** Where the book comes from. Every book is now a database row. */
  source?: 'upload';
  /** LibraryDocument id for uploaded books (used for delete/report/edit). */
  id?: string;
  /** Uploader attribution, for user-uploaded books. */
  uploadedBy?: {
    handle: string | null;
    name: string | null;
  } | null;
  /**
   * Curated/official entry — admin-curated books. Curated
   * books fill the top section of the shelf; community uploads sit below.
   */
  curated?: boolean;
  /** Manual sort order within a section (lower first); only set for DB rows. */
  position?: number;
  /** ISO upload date, for community attribution ("Uploaded … · {date}"). */
  createdAt?: string | null;
  /** Hidden from non-admins (only ever surfaced to admins in edit mode). */
  hidden?: boolean;
  /** Reported by a user — surfaced to admins in edit mode. */
  reported?: boolean;
};
