import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { reportClientError } from '@/lib/client-errors';
import { downloadBlob } from '@/lib/shared/download';
import { uniqueName } from '@/lib/toolbox/convert/archive';
import { compareFiles, type SortBy } from '@/lib/toolbox/metadata/batch';
import { targetPath } from '@/lib/toolbox/metadata/archive';
import { blobSource } from '@/lib/toolbox/metadata/bytes';
import { LAYOUTS } from '@/lib/toolbox/metadata/fields';
import * as S from '@/lib/toolbox/metadata/session';
import type { Family } from '@/lib/toolbox/metadata/types';
import { openArchive } from './archives';
import { isCoverName } from './cover-image';
import { mayWrite, writeOver, type Archive, type Picked } from './intake';
import { buildFile, failureOf, loadSettings, storeSettings, type EditorSettings, type Failure, type OpenFile } from './save';

const loadFormats = () => import('@/lib/toolbox/metadata/formats');

export interface Problem {
  name: string;
  reason: Failure;
}

export interface SaveReport {
  /** Written over the original, or handed over as a download. */
  saved: number;
  how: 'download' | 'original' | 'both';
  failed: Problem[];
}

/** An edit: the document as it is, to the document as it should be. */
export type Edit = (doc: S.Doc, files: ReadonlyMap<string, OpenFile>) => S.Doc;

/** What it takes to edit one file. */
export interface Editing {
  apply: (edit: Edit, key?: string | null) => void;
  coverLimit: number;
}

let nextId = 1;
export const newId = (): string => `m${nextId++}`;

export const orderOf = (family: Family) => {
  const l = LAYOUTS[family];
  return l.order ? { order: l.order, part: l.part } : null;
};

const NO_FILES: ReadonlyMap<string, OpenFile> = new Map();

/**
 * The metadata editor's files, edits and saving. The files that were read and the document of edits are apart: an edit
 * only ever makes a new document, so undo needs nothing but the last one.
 */
export function useMetadata() {
  const [files, setFiles] = useState(NO_FILES);
  const [history, setHistory] = useState(S.newHistory);
  const [settings, setSettingsState] = useState<EditorSettings>(loadSettings);
  const [reading, setReading] = useState(0);
  const [problems, setProblems] = useState<Problem[]>([]);
  const [refused, setRefused] = useState<string[]>([]);
  /** A `cover.jpg` found beside the tracks of a folder, by folder. */
  const [offers, setOffers] = useState<ReadonlyMap<string, File>>(new Map());
  const [saving, setSaving] = useState<{ done: number; total: number } | null>(null);
  const [report, setReport] = useState<SaveReport | null>(null);
  /** The draft each file was last saved with, so a file is only "saved" until it changes again. */
  const [savedAs, setSavedAs] = useState<ReadonlyMap<string, S.Draft>>(new Map());

  const doc = history.doc;
  // What the async parts read once they get going.
  const latest = useRef({ files, doc, settings });
  latest.current = { files, doc, settings };

  const apply = useCallback((edit: Edit, key: string | null = null) => {
    setHistory((h) => S.record(h, edit(h.doc, latest.current.files), key, Date.now()));
    setReport(null);
  }, []);
  const undo = useCallback(() => setHistory(S.undo), []);
  const redo = useCallback(() => setHistory(S.redo), []);

  const setSettings = useCallback((patch: Partial<EditorSettings>) => {
    setSettingsState((s) => {
      const next = { ...s, ...patch };
      storeSettings(next);
      return next;
    });
  }, []);

  const add = useCallback(async (given: readonly Picked[]) => {
    if (!given.length) return;
    setReading((n) => n + given.length);
    setProblems([]);
    setRefused([]);
    setReport(null);
    const read: OpenFile[] = [];
    const failed: Problem[] = [];
    const unknown: string[] = [];
    const picked: Picked[] = [];
    const opened: { name: string; inside: Picked[] }[] = [];
    // One at a time: unpacking takes memory.
    for (const p of given) {
      try {
        const inside = await openArchive(p);
        if (!inside) picked.push(p);
        else {
          picked.push(...inside);
          opened.push({ name: p.file.name, inside });
          setReading((n) => n - 1 + inside.length);
        }
      } catch (e) {
        const reason = failureOf(e);
        failed.push({ name: p.file.name, reason });
        if (reason === 'unknown') reportFailure('read', p.file.name, e);
        setReading((n) => n - 1);
      }
    }
    try {
      const { detectFormat } = await loadFormats();
      // A few at a time: an album opens quickly, and a folder of thousands does not open every file at once.
      const queue = [...picked];
      const work = async () => {
        for (let p = queue.shift(); p; p = queue.shift()) {
          const { file, folder, handle, root, from } = p;
          try {
            const source = blobSource(file);
            const format = await detectFormat(source, file.name);
            if (!format) {
              // The text files beside an album are not worth a word. A file chosen by itself is.
              if (!folder) unknown.push(file.name);
              continue;
            }
            const { tags, info, family, preview } = await format.engine.read(source);
            read.push({
              id: newId(), name: file.name, folder, size: file.size, blob: file, format, family: family ?? format.family, info, tags,
              ...(preview ? { preview } : {}), ...(handle ? { handle } : {}), ...(root ? { root } : {}), ...(from ? { from } : {}),
            });
          } catch (e) {
            const reason = failureOf(e);
            failed.push({ name: file.name, reason });
            if (reason === 'unknown') reportFailure('read', file.name, e);
          } finally {
            setReading((n) => n - 1);
          }
        }
      };
      await Promise.all(Array.from({ length: 6 }, work));
    } catch {
      // The editor's own code did not load.
      failed.push(...picked.map((p) => ({ name: p.file.name, reason: 'unknown' as const })));
      setReading(0);
    }

    // `cover.jpg` in an album's folder is that album's cover, and not a picture to edit.
    const audioFolders = new Set(read.filter((f) => f.family === 'audio' && f.folder).map((f) => S.albumFolder(f.folder)));
    const covers = read.filter((f) => f.family === 'image' && audioFolders.has(S.albumFolder(f.folder)) && isCoverName(f.name));
    if (covers.length) setOffers((old) => new Map([...old, ...covers.map((c) => [c.folder, c.blob] as const)]));
    const kept = read.filter((f) => !covers.includes(f));

    if (kept.length) {
      const next = new Map([...latest.current.files, ...kept.map((f) => [f.id, f] as const)]);
      latest.current.files = next;
      setFiles(next);
      const compare = (a: string, b: string, g: Pick<S.Group, 'family'>) => {
        const [x, y] = [next.get(a)!, next.get(b)!];
        return compareFiles({ name: `${x.folder}/${x.name}`, fields: S.placeFields(x, x.tags.fields) }, { name: `${y.folder}/${y.name}`, fields: S.placeFields(y, y.tags.fields) }, 'number', orderOf(g.family));
      };
      // Adding files is not an edit: they join every step of the history, so undoing one never takes a file away.
      const place = (d: S.Doc) => S.addFiles(d, next, kept.map((f) => f.id), compare);
      setHistory((h) => ({ past: h.past.map(place), doc: place(h.doc), future: h.future.map(place), key: null, at: 0 }));
    }
    const used = new Set(read.map((f) => f.from));
    const troubled = failed.length > 0 || unknown.length > 0;
    for (const { name, inside } of opened) if (!troubled && !inside.some((p) => used.has(p.from))) failed.push({ name, reason: 'nothing' });
    // A folder with nothing for the editor in it.
    if (!read.length && !failed.length && !unknown.length) failed.push({ name: given[0]!.folder.split('/')[0] || given[0]!.file.name, reason: 'nothing' });
    setProblems(failed);
    setRefused(unknown);
  }, []);

  const clear = useCallback(() => {
    setFiles(NO_FILES);
    setHistory(S.newHistory());
    setOffers(new Map());
    setSavedAs(new Map());
    setReport(null);
    setProblems([]);
    setRefused([]);
  }, []);

  const sort = useCallback(
    (groupId: string, by: SortBy) =>
      apply((d, all) => {
        const g = d.groups.find((x) => x.id === groupId);
        if (!g) return d;
        const item = (id: string) => ({ name: all.get(id)!.name, fields: S.placeFields(all.get(id)!, d.drafts[id]!.tags.fields) });
        return S.setOrder(d, all, groupId, [...g.files].sort((a, b) => compareFiles(item(a), item(b), by, orderOf(g.family))));
      }),
    [apply],
  );

  const changed = useMemo(() => {
    const out = new Set<string>();
    for (const [id, draft] of Object.entries(doc.drafts)) {
      const file = files.get(id);
      if (file && S.isChanged(file, draft)) out.add(id);
    }
    return out;
  }, [doc, files]);
  const unsaved = useMemo(() => [...changed].some((id) => savedAs.get(id) !== doc.drafts[id]), [changed, savedAs, doc]);

  const save = useCallback(async (zipName: string) => {
    const { files: all, doc: d, settings: o } = latest.current;
    const ids = d.groups.flatMap((g) => g.files).filter((id) => all.has(id) && S.isChanged(all.get(id)!, d.drafts[id]!));
    if (!ids.length) return;
    setReport(null);
    setSaving({ done: 0, total: ids.length });
    const failed: Problem[] = [];
    const saved = new Map<string, S.Draft>();
    const downloads: { id: string; blob: Blob }[] = [];
    const rewritten = new Map<string, OpenFile>();
    const fail = (file: OpenFile, e: unknown, reason = failureOf(e)) => {
      failed.push({ name: file.name, reason });
      if (reason === 'unknown') reportFailure('save', file.name, e);
    };
    try {
      // One question per folder, asked before any work so the click still counts.
      const allowed = new Map<unknown, boolean>();
      if (o.saveAs === 'original') {
        for (const id of ids) {
          const f = all.get(id)!;
          const target = f.root ?? f.handle;
          if (target && !allowed.has(target)) allowed.set(target, await mayWrite(f));
        }
      }
      for (const [i, id] of ids.entries()) {
        const file = all.get(id)!;
        const draft = d.drafts[id]!;
        try {
          const blob = await buildFile(file, draft, o);
          if (o.saveAs === 'original' && file.handle) {
            if (!allowed.get(file.root ?? file.handle)) fail(file, null, 'denied');
            else {
              const written = await writeOver(file.handle, blob);
              const { tags, info } = await file.format.engine.read(blobSource(written));
              rewritten.set(id, { ...file, blob: written, size: written.size, tags, info });
              saved.set(id, draft);
            }
          } else {
            downloads.push({ id, blob });
            saved.set(id, draft);
          }
        } catch (e) {
          fail(file, e);
        }
        setSaving({ done: i + 1, total: ids.length });
      }

      const nameOf = (id: string) => all.get(id)!.name;
      const last = (path: string) => path.slice(path.lastIndexOf('/') + 1);
      const lose = (some: typeof downloads, e: unknown) => {
        for (const { id } of some) {
          saved.delete(id);
          fail(all.get(id)!, e);
        }
      };
      // An archive comes back whole, with the edited files in it and the rest as they were.
      const archives = new Map<Archive, typeof downloads>();
      const loose = downloads.filter((x) => {
        const archive = all.get(x.id)!.from?.archive;
        if (!archive || o.saveAs === 'separate') return true;
        archives.set(archive, [...(archives.get(archive) ?? []), x]);
        return false;
      });
      const { bundle } = await import('@/lib/toolbox/metadata/bundle');
      for (const [archive, edited] of archives) {
        try {
          const byEntry = new Map(edited.map((x) => [all.get(x.id)!.from!.entry, x]));
          const taken = new Set(archive.files.filter((f) => !byEntry.has(f)).map((f) => f.path.toLowerCase()));
          const whole = archive.files.map((entry) => {
            const x = byEntry.get(entry);
            if (!x) return { name: entry.path, data: entry.data, modified: entry.modified, pack: entry.packs };
            const folder = entry.path.slice(0, Math.max(0, entry.path.lastIndexOf('/')));
            return { name: uniqueName(targetPath(folder, nameOf(x.id), d.drafts[x.id]!.name), taken), data: x.blob, modified: Date.now(), pack: entry.packs };
          });
          await hand(await bundle(whole), `${archive.name}.zip`);
        } catch (e) {
          lose(edited, e);
        }
      }

      if (loose.length) {
        const taken = new Set<string>();
        const folders = new Set(loose.map(({ id }) => all.get(id)!.folder)).size > 1;
        const named = loose.map(({ id, blob }) => ({
          data: blob, modified: Date.now(), name: uniqueName(targetPath(folders ? all.get(id)!.folder : '', nameOf(id), d.drafts[id]!.name), taken),
        }));
        try {
          if (named.length === 1 || o.saveAs === 'separate') for (const f of named) await hand(f.data, last(f.name));
          else await hand(await bundle(named), zipName);
        } catch (e) {
          lose(loose, e);
        }
      }
    } catch (e) {
      // The part that makes ZIPs did not load, so nothing meant as a download was handed over.
      for (const { id } of downloads) {
        saved.delete(id);
        fail(all.get(id)!, e);
      }
    }

    if (rewritten.size) {
      const next = new Map(latest.current.files);
      for (const [id, f] of rewritten) if (next.has(id)) next.set(id, f);
      latest.current.files = next;
      setFiles(next);
      // What was stripped is gone from the file now, so the drafts need not say so again.
      setHistory((h) => ({ ...h, doc: S.settle(h.doc, next, [...rewritten.keys()], d) }));
    }
    setSavedAs((old) => new Map([...old, ...saved]));
    setSaving(null);
    setReport({ saved: saved.size, failed, how: rewritten.size ? (downloads.length ? 'both' : 'original') : 'download' });
  }, []);

  useEffect(() => {
    if (!unsaved) return;
    const onBeforeUnload = (event: BeforeUnloadEvent) => event.preventDefault();
    window.addEventListener('beforeunload', onBeforeUnload);
    return () => window.removeEventListener('beforeunload', onBeforeUnload);
  }, [unsaved]);

  /** The parts a row needs, which do not change as other rows do. */
  const editing = useMemo<Editing>(() => ({ apply, coverLimit: settings.coverLimit }), [apply, settings.coverLimit]);

  return {
    editing, files, doc, apply, undo, redo, canUndo: history.past.length > 0, canRedo: history.future.length > 0,
    settings, setSettings, add, reading, problems, refused, clear, sort, offers, changed, savedAs, unsaved, save, saving, report,
  };
}

/** Hand over a download, and wait a little: browsers drop those that start in the same moment. */
async function hand(blob: Blob, name: string): Promise<void> {
  downloadBlob(blob, name);
  await new Promise((resolve) => setTimeout(resolve, 250));
}

export type Metadata = ReturnType<typeof useMetadata>;

/** A failure with no known cause is a bug to fix. The report names the kind of file and nothing else about it. */
function reportFailure(step: 'read' | 'save', name: string, e: unknown): void {
  const extension = /\.([a-z0-9]{1,8})$/i.exec(name)?.[1] ?? 'none';
  reportClientError(new Error(`Metadata editor could not ${step} .${extension}: ${e instanceof Error ? e.name : typeof e}`), { source: 'toolbox:metadata' });
}
