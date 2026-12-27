/**
 * File names from tags and tags from file names, with one pattern for both: `{track} {title}`. A pattern's own text
 * must match the name; each field takes as little as it can, and the last takes the rest. Pure.
 */
import { toInt } from './bytes';
import { safeEntryName } from '../convert/archive';
import type { FieldId, Fields } from './types';

/** The fields a pattern may name. */
export const PATTERN_FIELDS: readonly FieldId[] = [
  'title', 'artist', 'album', 'albumArtist', 'track', 'disc', 'date', 'genre', 'composer', 'show', 'season', 'episode', 'series', 'seriesIndex', 'volume', 'publisher',
];

/** Fields that are whole numbers in a name, padded to two digits when one is made. */
const NUMBERS: ReadonlySet<FieldId> = new Set(['track', 'disc', 'season', 'episode', 'seriesIndex', 'volume']);

type Piece = { text: string } | { field: FieldId | 'skip' };

/** The pattern in pieces, or null when it names something that is not a field. */
export function parsePattern(pattern: string): Piece[] | null {
  const out: Piece[] = [];
  for (const m of pattern.matchAll(/\{([^{}]*)\}|([^{}]+)|[{}]/g)) {
    if (m[2] !== undefined) out.push({ text: m[2] });
    else {
      const name = m[1];
      if (name === undefined || (name !== 'skip' && !(PATTERN_FIELDS as readonly string[]).includes(name))) return null;
      out.push({ field: name as FieldId | 'skip' });
    }
  }
  return out;
}

const stemOf = (name: string): string => name.replace(/\.[^./\\]{1,8}$/, '');
export const extensionPart = (name: string): string => name.slice(stemOf(name).length);

/** The fields a file name holds by `pattern`, or null when the name does not fit it. */
export function fromFileName(name: string, pattern: string): Fields | null {
  const pieces = parsePattern(pattern);
  if (!pieces?.some((p) => 'field' in p)) return null;
  const fields: (FieldId | 'skip')[] = [];
  const source = pieces
    .map((p, i) => {
      if ('text' in p) return p.text.replace(/[.*+?^${}()|[\]\\]/g, '\\$&').replace(/\s+/g, '\\s+');
      fields.push(p.field);
      if (p.field !== 'skip' && NUMBERS.has(p.field)) return '(\\d+(?:\\.\\d+)?)';
      if (p.field === 'date') return '(\\d{4}(?:-\\d\\d){0,2})';
      return i === pieces.length - 1 ? '(.+)' : '(.+?)';
    })
    .join('');
  // Underscores stand for spaces in names made by older programs, unless the pattern uses them itself.
  const stem = pattern.includes('_') || stemOf(name).includes(' ') ? stemOf(name) : stemOf(name).replace(/_/g, ' ');
  const m = new RegExp(`^\\s*${source}\\s*$`, 'iu').exec(stem);
  if (!m) return null;
  const out: Fields = {};
  fields.forEach((field, i) => {
    const value = m[i + 1]!.trim();
    if (field === 'skip' || !value) return;
    out[field] = NUMBERS.has(field) ? value.replace(/^0+(?=\d)/, '') : value;
  });
  return out;
}

/** The patterns tried on names the editor has not seen, most telling first. */
export const NAME_PATTERNS: readonly string[] = [
  '{disc}-{track} {title}', '{track} - {artist} - {title}', '{track}. {artist} - {title}', '{track} - {title}', '{track}. {title}', '{track} {title}', '{show} S{season}E{episode} {title}',
  '{show} - S{season}E{episode} - {title}', '{artist} - {title}', '{series} {seriesIndex} - {title}', '{title}',
];

/** The first known pattern every name fits. */
export function guessPattern(names: readonly string[], allowed: ReadonlySet<FieldId>): string {
  const usable = NAME_PATTERNS.filter((p) => parsePattern(p)!.every((x) => !('field' in x) || x.field === 'skip' || allowed.has(x.field)));
  return usable.find((p) => names.length > 0 && names.every((n) => fromFileName(n, p))) ?? '{title}';
}

/**
 * A file name from tags, keeping the original's extension. A `/` makes a folder. Text beside an empty field goes with
 * it, so a track without a number is "Title" and not " - Title". Null when every field is empty.
 */
export function toFileName(original: string, pattern: string, fields: Fields): string | null {
  const pieces = parsePattern(pattern);
  if (!pieces) return null;
  let any = false;
  const folders = splitFolders(pieces).map((parts) => {
    let out = '';
    let pending = '';
    let missing = false;
    for (const p of parts) {
      if ('text' in p) {
        pending += missing && !out ? p.text.replace(/^[\s\-–._]+/, '') : p.text;
        continue;
      }
      let value = p.field === 'skip' ? '' : (fields[p.field] ?? '').trim();
      if (value && p.field !== 'skip' && NUMBERS.has(p.field) && toInt(value) !== null) value = value.replace(/^\d+/, (d) => d.padStart(2, '0'));
      if (p.field === 'date') value = value.slice(0, 4);
      if (!value) {
        // A separator before a missing value is dropped; an opening bracket keeps its place for the next one.
        pending = out ? '' : pending.replace(/[\s\-–._]+$/, '');
        missing = true;
        continue;
      }
      any = true;
      out += pending + value.replace(/[/\\]/g, '-');
      pending = '';
    }
    out += /^[\s\-–._]*$/.test(pending) ? '' : pending;
    return out.replace(/\(\s*\)|\[\s*\]/g, '').replace(/\s+/g, ' ').trim();
  });
  if (!any) return null;
  const path = folders.filter(Boolean).map((part, i, list) => safeEntryName(i === list.length - 1 ? part + extensionPart(original) : part.replace(/\.+$/, '')));
  return path.length ? path.join('/') : null;
}

function splitFolders(pieces: readonly Piece[]): Piece[][] {
  const out: Piece[][] = [[]];
  for (const p of pieces) {
    if (!('text' in p)) {
      out.at(-1)!.push(p);
      continue;
    }
    p.text.split('/').forEach((text, i) => {
      if (i) out.push([]);
      if (text) out.at(-1)!.push({ text });
    });
  }
  return out;
}
