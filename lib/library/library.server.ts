/**
 * RMH Studios — Library data layer (server-only).
 *
 * Every book is a LibraryDocument row (uploaded or curated) with its file and cover in
 * object storage. The bookshelf and the reader loaders call these. The bundled static
 * catalog this layer used to merge in has been removed (see lib/library/library.ts).
 */
import { prisma } from '@/lib/prisma.server';
import type { LibraryBook } from './library';
import { mapDocToBook, type LibraryDocRow } from './merge';

const DOC_SELECT = {
  id: true,
  slug: true,
  title: true,
  description: true,
  pages: true,
  format: true,
  coverKey: true,
  official: true,
  position: true,
  hidden: true,
  reported: true,
  createdAt: true,
  toc: true,
  uploadedBy: { select: { handle: true, name: true } },
} as const;

/**
 * The shelf (the /library loader) renders covers, titles and badges. It never
 * opens a book, so it never reads `toc` — a per-book JSON outline that can run
 * to hundreds of entries — and the reader routes load that through {@link getBook}.
 * Dropping it keeps the outline out of the SSR payload. `mapDocToBook` yields
 * `toc: []` for a row without one.
 */
const SHELF_SELECT = { ...DOC_SELECT, toc: false } as const;

/**
 * Every visible book. Ordering is left to the page, which splits curated from
 * community; we sort by title as a stable default.
 */
export async function listAllBooks(): Promise<LibraryBook[]> {
  const docs = await prisma.libraryDocument.findMany({
    where: { hidden: false },
    select: SHELF_SELECT,
    orderBy: [{ position: 'asc' }, { createdAt: 'desc' }],
  });
  return docs.map((d: LibraryDocRow) => mapDocToBook(d)).sort((a, b) => a.title.localeCompare(b.title));
}

/**
 * Everything, including hidden rows, for the admin edit manager. Hidden books are
 * never returned by {@link listAllBooks}, so this must only be called behind an
 * admin check.
 */
export async function listAllBooksForAdmin(): Promise<LibraryBook[]> {
  const docs = await prisma.libraryDocument.findMany({
    select: DOC_SELECT,
    orderBy: [{ position: 'asc' }, { createdAt: 'desc' }],
  });
  return docs.map((d: LibraryDocRow) => mapDocToBook(d)).sort((a, b) => a.title.localeCompare(b.title));
}

/** Resolve a book by slug. A hidden row resolves to nothing. */
export async function getBook(slug: string): Promise<LibraryBook | undefined> {
  const doc = await prisma.libraryDocument.findUnique({ where: { slug }, select: DOC_SELECT });
  if (!doc || doc.hidden) return undefined;
  return mapDocToBook(doc as LibraryDocRow);
}

/** Whether a slug is already taken by an uploaded book (used during upload). */
export async function uploadSlugExists(slug: string): Promise<boolean> {
  const existing = await prisma.libraryDocument.findUnique({ where: { slug }, select: { id: true } });
  return existing !== null;
}
