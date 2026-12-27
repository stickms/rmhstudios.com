/**
 * The metadata editor's state and every edit made to it. Pure: the page keeps one `Doc` and a history of them, so undo
 * is putting an earlier one back. The files as they were read live outside it, in a map that edits never touch.
 */
import { DEFAULT_NUMBERING, joinPart, numberList, startPart, type NumberingOptions } from './batch';
import { toInt } from './bytes';
import { LAYOUTS } from './fields';
import type { Format } from './formats';
import { FRONT_COVER, type CustomTag, type Family, type FieldId, type FileInfo, type Fields, type Picture, type TagEdit, type Tags } from './types';

export type FileFormat = Pick<Format, 'id' | 'fields' | 'pictures' | 'custom' | 'strip' | 'required' | 'mime'>;

/** A file as it was read. */
export interface Loaded {
  id: string;
  name: string;
  /** The folder it was dropped or opened from, when that is known. */
  folder: string;
  size: number;
  format: FileFormat;
  family: Family;
  info: FileInfo;
  tags: Tags;
  preview?: Picture;
}
export type Files = ReadonlyMap<string, Loaded>;

/** What a file should become: all of its tags, not only the changed ones. */
export interface Draft {
  tags: Tags;
  /** Every tag in the file goes first, known here or not. */
  strip: boolean;
  /** A new name, with folders if it has any. */
  name: string | null;
}

export interface Group {
  id: string;
  family: Family;
  /** In list order. */
  files: readonly string[];
  /** Numbers follow the list order while this is set. */
  numbering: NumberingOptions | null;
}

export interface Doc {
  groups: readonly Group[];
  drafts: Readonly<Record<string, Draft>>;
}

export const EMPTY_DOC: Doc = { groups: [], drafts: {} };

/* What changed. */

const samePictures = (a: readonly Picture[], b: readonly Picture[]): boolean =>
  a.length === b.length && a.every((p, i) => p.data === b[i]!.data && p.type === b[i]!.type && p.description === b[i]!.description);
const sameCustom = (a: readonly CustomTag[], b: readonly CustomTag[]): boolean => a.length === b.length && a.every((t, i) => t.key === b[i]!.key && t.value === b[i]!.value);

/** Tags with a name and a value. One still being typed is not written, and does not make a file changed. */
const filled = (tags: readonly CustomTag[]): CustomTag[] => (tags.every((t) => t.key.trim() && t.value) ? [...tags] : tags.filter((t) => t.key.trim() && t.value));

/** What to write to turn a file into its draft, or null when nothing would change. */
export function editOf(file: Loaded, draft: Draft): TagEdit | null {
  const fields: Fields = {};
  for (const f of file.format.fields) {
    const next = draft.tags.fields[f] ?? '';
    if (draft.strip ? next : next !== (file.tags.fields[f] ?? '')) fields[f] = next;
  }
  if (draft.strip) return { fields, pictures: draft.tags.pictures, custom: filled(draft.tags.custom), strip: true };
  const pictures = !samePictures(file.tags.pictures, draft.tags.pictures);
  const custom = !sameCustom(file.tags.custom, filled(draft.tags.custom));
  if (!pictures && !custom && !Object.keys(fields).length) return null;
  return { fields, ...(pictures ? { pictures: draft.tags.pictures } : {}), ...(custom ? { custom: filled(draft.tags.custom) } : {}) };
}

export const isChanged = (file: Loaded, draft: Draft): boolean => draft.name !== null || editOf(file, draft) !== null;

/** The fields that no longer say what the file does, to mark them. */
export function changedFields(file: Loaded, draft: Draft): Set<FieldId> {
  return new Set([...file.format.fields].filter((f) => (draft.tags.fields[f] ?? '') !== (file.tags.fields[f] ?? '')));
}

/* Changing drafts. */

function mapDrafts(doc: Doc, ids: Iterable<string>, change: (d: Draft, id: string) => Draft): Doc {
  const drafts = { ...doc.drafts };
  let changed = false;
  for (const id of ids) {
    const old = drafts[id];
    if (!old) continue;
    const next = change(old, id);
    if (next === old) continue;
    drafts[id] = next;
    changed = true;
  }
  return changed ? { ...doc, drafts } : doc;
}

const mapGroup = (doc: Doc, id: string, change: (g: Group) => Group): Doc => ({ ...doc, groups: doc.groups.map((g) => (g.id === id ? change(g) : g)) });

/** Set fields on each file by its id, leaving out what its format cannot hold. An empty value removes a field. */
export function applyFields(doc: Doc, files: Files, changes: Readonly<Record<string, Fields>>): Doc {
  return mapDrafts(doc, Object.keys(changes), (d, id) => {
    const allowed = files.get(id)?.format.fields;
    const fields: Fields = { ...d.tags.fields };
    let changed = false;
    for (const [key, value] of Object.entries(changes[id]!) as [FieldId, string][]) {
      if (!allowed?.has(key) || (fields[key] ?? '') === value) continue;
      if (value) fields[key] = value;
      else delete fields[key];
      changed = true;
    }
    return changed ? { ...d, tags: { ...d.tags, fields } } : d;
  });
}

export function setFields(doc: Doc, files: Files, ids: readonly string[], fields: Fields): Doc {
  return applyFields(doc, files, Object.fromEntries(ids.map((id) => [id, fields])));
}

/** Change the text of `fields` in every file that has it. */
export function mapText(doc: Doc, files: Files, ids: readonly string[], fields: readonly FieldId[], change: (text: string) => string): Doc {
  const changes: Record<string, Fields> = {};
  for (const id of ids) {
    const now = doc.drafts[id]?.tags.fields ?? {};
    changes[id] = Object.fromEntries(fields.filter((f) => now[f]).map((f) => [f, change(now[f]!)]));
  }
  return applyFields(doc, files, changes);
}

export const setCustom = (doc: Doc, id: string, custom: CustomTag[]): Doc => mapDrafts(doc, [id], (d) => ({ ...d, tags: { ...d.tags, custom } }));
export const setPictures = (doc: Doc, id: string, pictures: Picture[]): Doc => mapDrafts(doc, [id], (d) => ({ ...d, tags: { ...d.tags, pictures } }));
export const setName = (doc: Doc, file: Loaded, name: string | null): Doc => mapDrafts(doc, [file.id], (d) => ({ ...d, name: name === file.name || name === '' ? null : name }));

/** The picture that stands for a file: its front cover, or the only picture it has. */
export const coverOf = (pictures: readonly Picture[]): Picture | undefined => pictures.find((p) => p.type === FRONT_COVER) ?? pictures[0];

/** Put `cover` in place of the cover each file has, or take that away. Its other pictures stay. */
export function setCover(doc: Doc, files: Files, ids: readonly string[], cover: Picture | null): Doc {
  return mapDrafts(doc, ids, (d, id) => {
    const kind = files.get(id)?.format.pictures;
    if (!kind || kind === 'none') return d;
    const old = coverOf(d.tags.pictures);
    const rest = kind === 'one' ? [] : d.tags.pictures.filter((p) => p !== old);
    if (!cover && !old) return d;
    return { ...d, tags: { ...d.tags, pictures: cover ? [{ ...cover, type: FRONT_COVER }, ...rest] : rest } };
  });
}

/** Take every tag out of the files that allow it. */
export function stripFiles(doc: Doc, files: Files, ids: readonly string[]): Doc {
  return mapDrafts(doc, ids, (d, id) => (files.get(id)?.format.strip ? { ...d, strip: true, tags: { fields: {}, pictures: [], custom: [] } } : d));
}

/** Back to what the files say. */
export function resetFiles(doc: Doc, files: Files, ids: readonly string[]): Doc {
  return mapDrafts(doc, ids, (d, id) => (files.has(id) && isChanged(files.get(id)!, d) ? draftFrom(files.get(id)!) : d));
}

export const draftFrom = (file: Loaded): Draft => ({ tags: file.tags, strip: false, name: null });

/** After files were written over: a draft that was saved is what its file now says, and nothing is left to strip. */
export function settle(doc: Doc, files: Files, ids: readonly string[], saved: Doc): Doc {
  return mapDrafts(doc, ids, (d, id) => (d === saved.drafts[id] ? { ...draftFrom(files.get(id)!), name: d.name } : d.strip ? { ...d, strip: false } : d));
}

/* What several files say together. */

/** A field's value across `ids`: the value itself, or that it differs. Files that cannot hold it do not count. */
export function sharedValue(doc: Doc, files: Files, ids: readonly string[], field: FieldId): { value: string; mixed: boolean } {
  let value: string | null = null;
  for (const id of ids) {
    if (!files.get(id)?.format.fields.has(field)) continue;
    const next = doc.drafts[id]?.tags.fields[field] ?? '';
    if (value === null) value = next;
    else if (value !== next) return { value: '', mixed: true };
  }
  return { value: value ?? '', mixed: false };
}

/** The covers across `ids`, each once, with how many files have none. */
export function sharedCovers(doc: Doc, ids: readonly string[]): { covers: Picture[]; without: number } {
  const seen = new Map<Uint8Array, Picture>();
  let without = 0;
  for (const id of ids) {
    const cover = coverOf(doc.drafts[id]?.tags.pictures ?? []);
    if (!cover) without++;
    else if (!seen.has(cover.data) && ![...seen.keys()].some((k) => sameBytes(k, cover.data))) seen.set(cover.data, cover);
  }
  return { covers: [...seen.values()], without };
}

/** Whether two pictures are one, cheaply: the same size, and the same bytes at places spread through it. */
function sameBytes(a: Uint8Array, b: Uint8Array): boolean {
  if (a.length !== b.length) return false;
  const step = Math.max(1, Math.floor(a.length / 512));
  for (let i = 0; i < a.length; i += step) if (a[i] !== b[i]) return false;
  return true;
}

export const supportedBy = (files: Files, ids: readonly string[]): Set<FieldId> => new Set(ids.flatMap((id) => [...(files.get(id)?.format.fields ?? [])]));

/* Order and numbers. */

const partField = (g: Group): FieldId | undefined => LAYOUTS[g.family].part;

export function partsOf(doc: Doc, g: Group): number[] {
  const part = partField(g);
  return g.files.map((id) => (part && toInt(doc.drafts[id]?.tags.fields[part])) || 1);
}

/**
 * How a group should be numbered when that is first turned on: from 1 with totals, unless its own numbers say that only
 * part of the album is here. Tracks 5 to 9 of 12 stay 5 to 9, and "12" is not made "5".
 */
export function suggestNumbering(doc: Doc, g: Group): NumberingOptions {
  const l = LAYOUTS[g.family];
  const at = (id: string, f: FieldId | undefined) => (f ? toInt(doc.drafts[id]?.tags.fields[f]) : null);
  const several = new Set(partsOf(doc, g)).size > 1;
  const now = g.files.map((id) => at(id, l.order ?? undefined)).filter((n): n is number => n !== null);
  const least = Math.min(...now);
  const run = !several && now.length === g.files.length && new Set(now).size === now.length && Math.max(...now) - least === now.length - 1;
  const more = g.files.some((id) => (at(id, l.total) ?? 0) > g.files.length);
  return { ...DEFAULT_NUMBERING, start: run && least > 0 ? least : 1, totals: !(more && !several) };
}

/** Write the numbers a group's order gives, when they follow it. */
function renumber(doc: Doc, files: Files, groupId: string): Doc {
  const g = doc.groups.find((x) => x.id === groupId);
  const l = g && LAYOUTS[g.family];
  if (!g?.numbering || !l?.order) return doc;
  const numbers = numberList(g.files.map((id) => doc.drafts[id]!.tags.fields), { order: l.order, total: l.total, part: l.part, partTotal: l.partTotal }, g.numbering);
  return applyFields(doc, files, Object.fromEntries(g.files.map((id, i) => [id, numbers[i]!])));
}

export function setNumbering(doc: Doc, files: Files, groupId: string, numbering: NumberingOptions | null): Doc {
  const g = doc.groups.find((x) => x.id === groupId);
  const next = mapGroup(doc, groupId, (x) => ({ ...x, numbering }));
  if (!g || g.numbering || !numbering) return renumber(next, files, groupId);
  // The first numbers a group gets take its discs from their folders, where the tags do not say.
  const discs = g.files.flatMap((id) => {
    const { disc } = placeFields(files.get(id)!, doc.drafts[id]!.tags.fields);
    return disc ? [[id, { disc }] as const] : [];
  });
  return renumber(applyFields(next, files, Object.fromEntries(discs)), files, groupId);
}

/** A new order for a group, with nothing else changed but the numbers, if they follow it. */
export const setOrder = (doc: Doc, files: Files, groupId: string, order: readonly string[]): Doc =>
  renumber(mapGroup(doc, groupId, (g) => ({ ...g, files: order })), files, groupId);

/** `id` moved to `to`. It joins the disc of the file it passed last, so a track dragged into disc 2 is on disc 2. */
export function moveFile(doc: Doc, files: Files, groupId: string, id: string, to: number): Doc {
  const g = doc.groups.find((x) => x.id === groupId);
  const from = g?.files.indexOf(id) ?? -1;
  if (!g || from < 0 || to === from || to < 0 || to >= g.files.length) return doc;
  const passed = g.files[to]!;
  const order = g.files.filter((x) => x !== id);
  order.splice(to, 0, id);
  const part = partField(g);
  const disc = part ? doc.drafts[passed]?.tags.fields[part] : undefined;
  const moved = part && disc && disc !== doc.drafts[id]?.tags.fields[part] ? setFields(doc, files, [id], { [part]: disc }) : doc;
  return setOrder(moved, files, groupId, order);
}

function setParts(doc: Doc, files: Files, g: Group, parts: readonly number[]): Doc {
  const part = partField(g);
  if (!part) return doc;
  return renumber(applyFields(doc, files, Object.fromEntries(g.files.map((id, i) => [id, { [part]: String(parts[i]) }]))), files, g.id);
}

/** The disc from `index` on becomes the next disc, and every later one moves up. */
export function startDisc(doc: Doc, files: Files, g: Group, index: number): Doc {
  return setParts(doc, files, g, startPart(partsOf(doc, g), index));
}
export function joinDisc(doc: Doc, files: Files, g: Group, index: number): Doc {
  return setParts(doc, files, g, joinPart(partsOf(doc, g), index));
}

/* Groups. */

const DISC_FOLDER = /(?:^|\/)(?:cd|disc|disk|dvd)[ _.-]*0*(\d{1,3})(?:\b[^/]*)?$/i;

/** The disc that a folder called "CD1" or "Disc 2 (Live)" holds. */
export const discOf = (folder: string): string | undefined => DISC_FOLDER.exec(folder)?.[1];
/** The folder of the whole album: the one above, when each disc has a folder of its own. */
export const albumFolder = (folder: string): string => folder.replace(DISC_FOLDER, '');

/** A file's fields as its place in an album goes by them: a disc its tags leave out is read from its folder. */
export function placeFields(file: Loaded, fields: Fields): Fields {
  const { part } = LAYOUTS[file.family];
  const disc = part === 'disc' && !fields.disc ? discOf(file.folder) : undefined;
  return disc ? { ...fields, disc } : fields;
}

/** What puts files in one group: the album for sound, the show and season for video, and only the kind for the rest. */
function groupKey(family: Family, fields: Fields, folder: string): string {
  const clean = (s: string | undefined) => (s ?? '').trim().toLocaleLowerCase('en');
  if (family === 'audio') return fields.album ? `album ${clean(fields.album)} ${clean(fields.albumArtist) || folder}` : `folder ${folder}`;
  if (family === 'video') return fields.show ? `show ${clean(fields.show)} ${clean(fields.season)}` : '';
  return '';
}

/**
 * Add files, each to the group it belongs with. Tracks of one album land together, and in their own order. A new group
 * is named for its first file, so the same files added to an earlier document make the same groups.
 */
export function addFiles(doc: Doc, files: Files, added: readonly string[], compare: (a: string, b: string, g: Pick<Group, 'family'>) => number): Doc {
  const drafts = { ...doc.drafts };
  for (const id of added) drafts[id] = draftFrom(files.get(id)!);
  const groups = [...doc.groups];
  const keyOf = (id: string) => {
    const f = files.get(id)!;
    return `${f.family} ${groupKey(f.family, drafts[id]!.tags.fields, albumFolder(f.folder))}`;
  };
  const byKey = new Map<string, number>();
  groups.forEach((g, i) => {
    if (g.files.length) byKey.set(keyOf(g.files[0]!), i);
  });
  const arriving = new Map<string, string[]>();
  for (const id of added) arriving.set(keyOf(id), [...(arriving.get(keyOf(id)) ?? []), id]);
  for (const [key, ids] of arriving) {
    const family = files.get(ids[0]!)!.family;
    ids.sort((a, b) => compare(a, b, { family }));
    const at = byKey.get(key);
    if (at === undefined) groups.push({ id: `group-${ids[0]}`, family, files: ids, numbering: null });
    else groups[at] = { ...groups[at]!, files: [...groups[at]!.files, ...ids] };
  }
  let next: Doc = { groups, drafts };
  for (const g of groups) if (g.numbering && g.files.some((id) => added.includes(id))) next = renumber(next, files, g.id);
  return next;
}

const dropEmpty = (groups: readonly Group[]): Group[] => groups.filter((g) => g.files.length);

export function removeFiles(doc: Doc, files: Files, ids: ReadonlySet<string>): Doc {
  const drafts = Object.fromEntries(Object.entries(doc.drafts).filter(([id]) => !ids.has(id)));
  const touched = doc.groups.filter((g) => g.files.some((f) => ids.has(f)));
  let next: Doc = { drafts, groups: dropEmpty(doc.groups.map((g) => (touched.includes(g) ? { ...g, files: g.files.filter((f) => !ids.has(f)) } : g))) };
  for (const g of touched) next = renumber(next, files, g.id);
  return next;
}

/** Move files out of a group into one of their own, right after it. */
export function splitOff(doc: Doc, files: Files, groupId: string, ids: ReadonlySet<string>, id: string): Doc {
  const at = doc.groups.findIndex((g) => g.id === groupId);
  const g = doc.groups[at];
  if (!g || !ids.size || g.files.every((f) => ids.has(f))) return doc;
  const groups = [...doc.groups];
  groups.splice(at, 1, { ...g, files: g.files.filter((f) => !ids.has(f)) }, { ...g, id, files: g.files.filter((f) => ids.has(f)) });
  return renumber(renumber({ ...doc, groups }, files, groupId), files, id);
}

/** Put all of one group's files at the end of another, and give them the fields that make it one album. */
export function mergeInto(doc: Doc, files: Files, fromId: string, toId: string): Doc {
  const from = doc.groups.find((g) => g.id === fromId);
  const to = doc.groups.find((g) => g.id === toId);
  if (!from || !to || from === to || from.family !== to.family) return doc;
  const same: FieldId[] = to.family === 'audio' ? ['album', 'albumArtist'] : to.family === 'video' ? ['show', 'season'] : [];
  const fields = Object.fromEntries(same.map((f) => [f, sharedValue(doc, files, to.files, f)] as const).filter(([, v]) => v.value).map(([f, v]) => [f, v.value]));
  const merged = { ...doc, groups: doc.groups.filter((g) => g !== from).map((g) => (g === to ? { ...g, files: [...g.files, ...from.files] } : g)) };
  return renumber(setFields(merged, files, from.files, fields), files, toId);
}

/* History. */

export interface History {
  past: readonly Doc[];
  doc: Doc;
  future: readonly Doc[];
  /** Edits with the same key, close together, are one step: typing a word is not five. */
  key: string | null;
  at: number;
}

const STEPS = 100;
const PAUSE = 1200;

export const newHistory = (): History => ({ past: [], doc: EMPTY_DOC, future: [], key: null, at: 0 });

export function record(h: History, doc: Doc, key: string | null, now: number): History {
  if (doc === h.doc) return h;
  const joins = key !== null && key === h.key && now - h.at < PAUSE;
  return { past: joins ? h.past : [...h.past, h.doc].slice(-STEPS), doc, future: [], key, at: now };
}
export function undo(h: History): History {
  const doc = h.past.at(-1);
  return doc ? { past: h.past.slice(0, -1), doc, future: [h.doc, ...h.future], key: null, at: 0 } : h;
}
export function redo(h: History): History {
  const doc = h.future[0];
  return doc ? { past: [...h.past, h.doc], doc, future: h.future.slice(1), key: null, at: 0 } : h;
}
