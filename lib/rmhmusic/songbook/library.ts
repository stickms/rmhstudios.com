/**
 * The songs library's pure rules (client-safe): how the folder list is ordered and indented, and how a
 * search box's text becomes a query. `components/rmhmusic/learn/songs/SongLibrary.tsx` draws them.
 */
import type { FolderRow } from './songbook-schema';

export interface FolderLine extends FolderRow {
  /** 0 for a top-level folder, 1 for a folder inside it, and so on. */
  depth: number;
}

/**
 * The folders as an indented outline: each folder followed by the folders inside it, siblings by
 * name. A folder whose parent is missing (a parent the viewer cannot list) is shown at the top level.
 */
export function folderLines(folders: readonly FolderRow[]): FolderLine[] {
  const ids = new Set(folders.map((f) => f.id));
  const kids = new Map<string | null, FolderRow[]>();
  for (const f of folders) {
    const key = f.parentId !== null && ids.has(f.parentId) ? f.parentId : null;
    const list = kids.get(key);
    if (list) list.push(f);
    else kids.set(key, [f]);
  }
  const out: FolderLine[] = [];
  const seen = new Set<string>();
  const walk = (parent: string | null, depth: number) => {
    const list = [...(kids.get(parent) ?? [])].sort((a, b) => a.name.localeCompare(b.name, 'en'));
    for (const f of list) {
      if (seen.has(f.id)) continue;
      seen.add(f.id);
      out.push({ ...f, depth });
      walk(f.id, depth + 1);
    }
  };
  walk(null, 0);
  return out;
}

/** The text sent to the search endpoint: trimmed, and undefined when empty so the query is left out. */
export function searchText(raw: string): string | undefined {
  const q = raw.trim().slice(0, 80);
  return q === '' ? undefined : q;
}
