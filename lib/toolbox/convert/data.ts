/**
 * Data files in the file converter: JSON, YAML, TOML and CSV (and TSV in), through the parsers the JSON/YAML/TOML and
 * CSV tools already use (`lib/toolbox/data-convert.ts`, `lib/toolbox/csv.ts`). Pure.
 */
import { detectDelimiter, jsonToRows, parseCsv, rowsToJson, writeCsv } from '../csv';
import { parseData, writeData } from '../data-convert';
import { extensionOf, type TargetId } from './formats';
import type { DataSettings } from './settings';

export type DataResult =
  | { ok: true; text: string }
  | { ok: false; reason: 'parse'; message: string }
  | { ok: false; reason: 'toml-root' | 'csv-shape' | 'unsupported' };

function readValue(text: string, ext: string, settings: DataSettings): { ok: true; value: unknown } | { ok: false; message: string } {
  if (ext === 'csv' || ext === 'tsv') {
    const delimiter = ext === 'tsv' ? '\t' : detectDelimiter(text);
    const { rows } = parseCsv(text, delimiter);
    return { ok: true, value: rowsToJson(rows, { header: settings.csvHeader, infer: settings.csvInfer }) };
  }
  const format = ext === 'yml' || ext === 'yaml' ? 'yaml' : ext === 'toml' ? 'toml' : 'json';
  const parsed = parseData(text, format);
  return parsed.ok ? { ok: true, value: parsed.value } : { ok: false, message: parsed.message };
}

/** `text`, read as the format its file name says, written as `target`. */
export function convertDataText(text: string, fileName: string, target: TargetId, settings: DataSettings): DataResult {
  const read = readValue(text, extensionOf(fileName), settings);
  if (!read.ok) return { ok: false, reason: 'parse', message: read.message };
  if (target === 'csv') {
    // An object holding one list (`{ "items": [...] }`) is written as that list; anything else must be a list.
    let value = read.value;
    if (value && typeof value === 'object' && !Array.isArray(value)) {
      const lists = Object.values(value).filter(Array.isArray);
      if (lists.length === 1) value = lists[0];
    }
    const rows = jsonToRows(JSON.stringify(value ?? null));
    if (!rows.ok) return { ok: false, reason: 'csv-shape' };
    return { ok: true, text: writeCsv(rows.rows, settings.csvDelimiter) };
  }
  if (target !== 'json' && target !== 'yaml' && target !== 'toml') return { ok: false, reason: 'unsupported' };
  // TOML has no "nothing" and no top-level list; JSON indent 0 writes it on one line.
  const written = writeData(read.value, target, settings.indent === 0 ? 2 : settings.indent);
  if (!written.ok) return { ok: false, reason: written.reason };
  if (target === 'json' && settings.indent === 0) return { ok: true, text: JSON.stringify(read.value) };
  return { ok: true, text: written.text.endsWith('\n') ? written.text : `${written.text}\n` };
}
