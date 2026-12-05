/** Convert between JSON, YAML and TOML. Parsing and writing are the `yaml` and `smol-toml` packages'. */

import { parse as parseYaml, stringify as stringifyYaml } from 'yaml';
import { parse as parseToml, stringify as stringifyToml } from 'smol-toml';

export type DataFormat = 'json' | 'yaml' | 'toml';
export const DATA_FORMATS: readonly DataFormat[] = ['json', 'yaml', 'toml'];

export type ParseResult = { ok: true; value: unknown } | { ok: false; message: string };
export type WriteResult = { ok: true; text: string } | { ok: false; reason: 'toml-root' | 'unsupported' };

export function parseData(text: string, format: DataFormat): ParseResult {
  if (text.trim() === '') return { ok: true, value: null };
  try {
    switch (format) {
      case 'json':
        return { ok: true, value: JSON.parse(text) as unknown };
      case 'yaml':
        return { ok: true, value: parseYaml(text) as unknown };
      case 'toml':
        return { ok: true, value: parseToml(text) as unknown };
    }
  } catch (err) {
    return { ok: false, message: err instanceof Error ? err.message.split('\n')[0] ?? String(err) : String(err) };
  }
}

export function writeData(value: unknown, format: DataFormat, indent = 2): WriteResult {
  try {
    switch (format) {
      case 'json':
        return { ok: true, text: JSON.stringify(value, null, indent) ?? '' };
      case 'yaml':
        return { ok: true, text: stringifyYaml(value, { indent }) };
      case 'toml':
        if (value === null || typeof value !== 'object' || Array.isArray(value)) return { ok: false, reason: 'toml-root' };
        return { ok: true, text: stringifyToml(value as Record<string, unknown>) };
    }
  } catch {
    return { ok: false, reason: 'unsupported' };
  }
}
