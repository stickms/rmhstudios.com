/**
 * Tags kept as plain `NAME=value` pairs: Vorbis comments (FLAC, Ogg) and APEv2 share this. A field may be written under
 * several names in the wild; all are read, and an edit replaces them all with the first.
 */
import { joinValues, splitPair, splitValues } from './bytes';
import type { CustomTag, FieldId, Fields, TagEdit } from './types';

export type Pair = [name: string, value: string];
export type NameMap = Partial<Record<FieldId, readonly string[]>>;

export interface NamedStyle {
  names: NameMap;
  /** Whether "3 of 12" is one value (`3/12`) or two names. Both are read. */
  total: 'slash' | 'names';
}

/** Fields that may hold several values, each its own pair. */
const MULTI: ReadonlySet<FieldId> = new Set(['artist', 'albumArtist', 'genre', 'composer', 'lyricist', 'conductor', 'remixer', 'narrator']);

const PAIRED = [
  ['track', 'trackTotal'],
  ['disc', 'discTotal'],
] as const;

function lookup(names: NameMap): Map<string, FieldId> {
  const map = new Map<string, FieldId>();
  for (const [field, list] of Object.entries(names) as [FieldId, readonly string[]][]) for (const name of list) map.set(name.toUpperCase(), field);
  return map;
}

export function readNamed(pairs: readonly Pair[], style: NamedStyle): { fields: Fields; custom: CustomTag[] } {
  const known = lookup(style.names);
  const values = new Map<FieldId, string[]>();
  const custom = new Map<string, CustomTag & { all: string[] }>();
  for (const [name, value] of pairs) {
    if (!value.trim()) continue;
    const field = known.get(name.toUpperCase());
    if (field) values.set(field, [...(values.get(field) ?? []), value]);
    else {
      const seen = custom.get(name.toUpperCase());
      if (seen) seen.all.push(value);
      else custom.set(name.toUpperCase(), { key: name, value, all: [value] });
    }
  }
  const fields: Fields = {};
  for (const [field, list] of values) fields[field] = MULTI.has(field) ? joinValues(list) : list[0]!;
  for (const [n, total] of PAIRED) {
    const whole = fields[n];
    if (!whole?.includes('/')) continue;
    const [first, second] = splitPair(whole);
    fields[n] = first;
    if (second) fields[total] ??= second;
  }
  if (fields.compilation && !/^(1|true|yes)$/i.test(fields.compilation)) delete fields.compilation;
  else if (fields.compilation) fields.compilation = '1';
  return { fields, custom: [...custom.values()].map(({ key, all }) => ({ key, value: joinValues(all) })) };
}

export function editNamed(pairs: readonly Pair[], edit: TagEdit, style: NamedStyle): Pair[] {
  const known = lookup(style.names);
  const before = edit.strip ? {} : readNamed(pairs, style).fields;
  let out: Pair[] = edit.strip ? [] : [...pairs];
  const fields: Fields = { ...edit.fields };
  // A total lives beside its number, so a change to either rewrites both.
  for (const [n, total] of PAIRED) {
    if (fields[n] === undefined && fields[total] === undefined) continue;
    fields[n] ??= before[n] ?? '';
    fields[total] ??= before[total] ?? '';
  }
  const set = new Set(Object.keys(fields) as FieldId[]);
  out = out.filter(([name]) => {
    const field = known.get(name.toUpperCase());
    return !field || !set.has(field);
  });
  for (const field of set) {
    const value = fields[field] ?? '';
    const name = style.names[field]?.[0];
    if (!name) continue;
    if (style.total === 'slash') {
      if (field === 'trackTotal' || field === 'discTotal') continue;
      if (field === 'track' || field === 'disc') {
        const total = fields[field === 'track' ? 'trackTotal' : 'discTotal'];
        if (value || total) out.push([name, total ? `${value || '0'}/${total}` : value]);
        continue;
      }
    }
    if (!value) continue;
    for (const v of MULTI.has(field) ? splitValues(value) : [value]) out.push([name, v]);
  }
  if (edit.custom) {
    out = out.filter(([name]) => known.has(name.toUpperCase()));
    for (const { key, value } of edit.custom) if (key.trim() && value) out.push([key.trim(), value]);
  }
  return out;
}
