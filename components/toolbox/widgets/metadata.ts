/**
 * The metadata editor's engine for the page Rust draws (web-rs/crates/ui/src/browser/toolbox/metadata/). Reading,
 * writing, unpacking and packing stay the site's own TypeScript (`lib/toolbox/metadata/`): about 4,000 lines that
 * rewrite each format byte for byte and leave what they were not asked about alone, which no Rust crate does for these
 * twenty-one formats. Files and pictures stay on this side and are named to Rust by number.
 */
import { buildFile, failureOf } from '@/components/toolbox/metadata/save';
import { openArchive } from '@/components/toolbox/metadata/archives';
import { coverFrom } from '@/components/toolbox/metadata/cover-image';
import {
  canOpenFolder,
  canPickFiles,
  filesFromDrop,
  mayWrite,
  openFolder,
  pickFiles,
  writeOver,
  type Archive,
  type Picked,
} from '@/components/toolbox/metadata/intake';
import { reportClientError } from '@/lib/client-errors';
import { blobSource, imageSize } from '@/lib/toolbox/metadata/bytes';
import type { Format } from '@/lib/toolbox/metadata/formats';
import type { Family, Picture, TagEdit, Tags, WriteOptions } from '@/lib/toolbox/metadata/types';
import { register } from './register';

interface Held {
  picked: Picked;
  format?: Format;
  family?: Family;
  tags?: Tags;
}

let next = 1;
const files = new Map<number, Held>();
const archives = new Map<number, Archive>();
const pictures = new Map<number, Picture>();
const made = new Map<number, Blob>();

/** A picture's number. The same bytes of the same kind are the same picture, so covers can be compared by number. */
function pictureId(p: Picture): number {
  for (const [id, q] of pictures) {
    if (q.mime === p.mime && q.data.length === p.data.length && q.data.every((v, i) => v === p.data[i])) return id;
  }
  const id = next++;
  pictures.set(id, p);
  return id;
}

function pictureRef(p: Picture) {
  const size = imageSize(p.data);
  return {
    data: pictureId(p),
    type: p.type,
    mime: p.mime,
    description: p.description,
    size: p.data.length,
    width: size?.width ?? 0,
    height: size?.height ?? 0,
  };
}
type PictureRef = ReturnType<typeof pictureRef>;
const picture = (r: PictureRef): Picture => ({
  type: r.type,
  mime: r.mime,
  description: r.description,
  data: pictures.get(r.data)!.data,
});

const tagsOut = (t: Tags) => ({ fields: t.fields, pictures: t.pictures.map(pictureRef), custom: t.custom });

const roots = new Map<unknown, number>();
function hold(picked: readonly Picked[]) {
  return picked.map((p) => {
    const id = next++;
    files.set(id, { picked: p });
    const target = p.root ?? p.handle;
    if (target && !roots.has(target)) roots.set(target, next++);
    return {
      id,
      name: p.file.name,
      folder: p.folder,
      size: p.file.size,
      target: target ? roots.get(target)! : 0,
      inPlace: Boolean(p.handle),
    };
  });
}

/** A failure with no known cause is a bug to fix. The report names the kind of file and nothing else about it. */
function failed(step: 'read' | 'save', name: string, e: unknown) {
  const reason = failureOf(e);
  if (reason === 'unknown') {
    const extension = /\.([a-z0-9]{1,8})$/i.exec(name)?.[1] ?? 'none';
    reportClientError(
      new Error(`Metadata editor could not ${step} .${extension}: ${e instanceof Error ? e.name : typeof e}`),
      { source: 'toolbox:metadata' },
    );
  }
  return { failed: reason };
}

async function read(id: number) {
  const held = files.get(id)!;
  const { file } = held.picked;
  try {
    const source = blobSource(file);
    const { detectFormat } = await import('@/lib/toolbox/metadata/formats');
    const format = await detectFormat(source, file.name);
    if (!format) return { unknown: true };
    const { tags, info, family, preview } = await format.engine.read(source);
    Object.assign(held, { format, family: family ?? format.family, tags });
    return {
      family: family ?? format.family,
      info,
      tags: tagsOut(tags),
      preview: preview ? pictureRef(preview) : null,
      format: {
        id: format.id,
        fields: [...format.fields],
        pictures: format.pictures,
        custom: format.custom,
        strip: format.strip,
        required: [...format.required],
      },
    };
  } catch (e) {
    return failed('read', file.name, e);
  }
}

/** An archive's editable files, each as if picked from a folder, and everything in it by its place. */
async function open(id: number) {
  const { picked } = files.get(id)!;
  try {
    const inside = await openArchive(picked);
    if (!inside) return null;
    const archive = inside[0]?.from?.archive;
    const at = next++;
    if (archive) archives.set(at, archive);
    const held = hold(inside).map((h, i) => ({ ...h, entry: archive!.files.indexOf(inside[i]!.from!.entry) }));
    return { archive: at, name: archive?.name ?? '', paths: archive?.files.map((f) => f.path) ?? [], inside: held };
  } catch (e) {
    return failed('read', picked.file.name, e);
  }
}

/** The file with what `edit` says written into it, read back once; the answer is the new blob's number. */
async function write(id: number, edit: string, options: string) {
  const held = files.get(id)!;
  const { file } = held.picked;
  try {
    const draft = JSON.parse(edit) as {
      tags: { fields: Tags['fields']; pictures: PictureRef[]; custom: Tags['custom'] };
      strip: boolean;
    };
    const open = { blob: file, format: held.format!, tags: held.tags!, family: held.family! } as unknown as Parameters<
      typeof buildFile
    >[0];
    // A picture the file already had is handed back as the file's own bytes, so an edit names only what differs.
    const own = held.tags!.pictures.map((p) => ({ p, id: pictureId(p) }));
    const wanted = draft.tags.pictures.map(
      (r) =>
        own.find((o) => o.id === r.data && o.p.type === r.type && o.p.description === r.description)?.p ?? picture(r),
    );
    const tags = { fields: draft.tags.fields, pictures: wanted, custom: draft.tags.custom };
    const blob = await buildFile(open, { tags, strip: draft.strip, name: null }, JSON.parse(options) as WriteOptions);
    const out = next++;
    made.set(out, blob);
    return { out };
  } catch (e) {
    return failed('save', file.name, e);
  }
}

/** Put a built file over the original, and read it again. */
async function overwrite(id: number, out: number) {
  const held = files.get(id)!;
  try {
    const written = await writeOver(held.picked.handle!, made.get(out)!);
    held.picked = { ...held.picked, file: written };
    const { tags, info } = await held.format!.engine.read(blobSource(written));
    held.tags = tags;
    return { size: written.size, info, tags: tagsOut(tags) };
  } catch (e) {
    return failed('save', held.picked.file.name, e);
  }
}

interface ZipItem {
  name: string;
  out?: number;
  /** For what an opened archive holds that was not edited: the archive and the place in it. */
  archive?: number;
  entry?: number;
  /** An edited file of an archive keeps the way its original was packed. */
  from?: number;
}

async function zip(list: string) {
  try {
    const { bundle } = await import('@/lib/toolbox/metadata/bundle');
    const items = (JSON.parse(list) as ZipItem[]).map((item) => {
      if (item.out) {
        const from = item.from ? files.get(item.from)!.picked.from?.entry : undefined;
        return {
          name: item.name,
          data: made.get(item.out)!,
          modified: Date.now(),
          ...(from ? { pack: from.packs } : {}),
        };
      }
      const entry = archives.get(item.archive!)!.files[item.entry!]!;
      return { name: item.name, data: entry.data, modified: entry.modified, pack: entry.packs };
    });
    const out = next++;
    made.set(out, await bundle(items));
    return { out };
  } catch (e) {
    return failed('save', 'bundle.zip', e);
  }
}

async function cover(from: Blob | number, limit: number, square: boolean) {
  try {
    const blob =
      typeof from === 'number'
        ? new Blob([pictures.get(from)!.data as BlobPart], { type: pictures.get(from)!.mime })
        : from;
    return pictureRef(await coverFrom(blob, { limit, square }));
  } catch {
    return { failed: 'cover' };
  }
}

register('metadata', {
  can: () => ({ files: canPickFiles(), folders: canOpenFolder() }),
  hold: (list: File[]) => hold(list.map((file) => ({ file, folder: '' }))),
  /** Must be called inside the drop, before anything is waited for. */
  drop: (data: DataTransfer) => filesFromDrop(data).then(hold),
  pick: () => pickFiles().then((list) => list && hold(list)),
  folder: () => openFolder().then((list) => list && hold(list)),
  open,
  read,
  write,
  overwrite,
  mayWrite: (id: number) => mayWrite(files.get(id)!.picked),
  zip,
  cover,
  made: (out: number) => made.get(out),
  file: (id: number) => files.get(id)?.picked.file,
  picture: (id: number) => {
    const p = pictures.get(id);
    return p && new Blob([p.data as BlobPart], { type: p.mime });
  },
  /** The list was cleared: everything is let go. */
  clear: () => {
    files.clear();
    archives.clear();
    pictures.clear();
    made.clear();
    roots.clear();
  },
  /** Saved files are let go once handed over. */
  drop_made: () => made.clear(),
});
