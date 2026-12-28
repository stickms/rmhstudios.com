/**
 * RMH Studios — Library, the measured pages of an EPUB, kept on the device (client-only).
 *
 * Measuring a book takes a second or so and gives the same answer until the file, the page size or the browser's text
 * changes, or the reader picks another face, size or line spacing, so all of those are in the key. Its own database, not the reader's: raising that one's version would lock a
 * tab still on the older code out of the reader's places.
 */

import { openDB, type IDBPDatabase } from 'idb';
import type { EpubLayout } from './epub-pages';

const DB_NAME = 'rmh-library-layout';
const STORE = 'layouts';
/** Raise it when the measuring changes. */
const VERSION = 2;
/** The books remembered; the oldest goes first. */
const KEEP = 40;

interface Row {
  slug: string;
  key: string;
  at: number;
  layout: EpubLayout;
}

/** How wide this browser sets a line of text: another font, or another version of it, breaks lines elsewhere. */
function textWidth(): string {
  const ctx = document.createElement('canvas').getContext('2d');
  if (!ctx) return '';
  return ['serif', 'sans-serif', 'monospace']
    .map((font) => {
      ctx.font = `100px ${font}`;
      return ctx.measureText('The quick brown fox, 1234567890').width.toFixed(2);
    })
    .join('/');
}

export function layoutKey(bytes: number, width: number, height: number, type: string): string {
  return [VERSION, bytes, `${width}x${height}`, type, window.devicePixelRatio, textWidth(), navigator.userAgent].join('|');
}

async function withDb<T>(run: (db: IDBPDatabase) => Promise<T>): Promise<T | null> {
  try {
    const db = await openDB(DB_NAME, 1, {
      upgrade(up) {
        up.createObjectStore(STORE, { keyPath: 'slug' }).createIndex('at', 'at');
      },
    });
    try {
      return await run(db);
    } finally {
      db.close();
    }
  } catch {
    return null; // storage unavailable: the book is measured again next time
  }
}

export function readLayout(slug: string, key: string): Promise<EpubLayout | null> {
  return withDb(async (db) => {
    const row = (await db.get(STORE, slug)) as Row | undefined;
    return row?.key === key ? row.layout : null;
  });
}

export async function writeLayout(slug: string, key: string, layout: EpubLayout): Promise<void> {
  await withDb(async (db) => {
    const row: Row = { slug, key, at: Date.now(), layout };
    await db.put(STORE, row);
    const old = await db.getAllKeysFromIndex(STORE, 'at');
    for (const extra of old.slice(0, Math.max(0, old.length - KEEP))) await db.delete(STORE, extra);
  });
}
