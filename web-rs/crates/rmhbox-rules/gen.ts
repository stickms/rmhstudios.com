/**
 * Writes `src/generated.rs` from `lib/rmhbox`: events, constants and the minigame registry.
 * `npx tsx web-rs/crates/rmhbox-rules/gen.ts`
 */
import { writeFileSync } from 'node:fs';
import { join } from 'node:path';
import * as constants from '../../../lib/rmhbox/constants';
import { C2S, S2C } from '../../../lib/rmhbox/events';
import { MINIGAME_REGISTRY } from '../../../lib/rmhbox/minigame-registry';

const str = (s: string) => JSON.stringify(s).replace(/\u2028|\u2029/g, '');
const num = (n: number) => (Number.isInteger(n) ? `${n}.0` : `${n}`);
let out = '// Written by gen.ts from lib/rmhbox. Do not edit.\n\n';

for (const [name, table] of [
  ['c2s', C2S],
  ['s2c', S2C],
] as const) {
  out += `pub mod ${name} {\n`;
  for (const [k, v] of Object.entries(table)) out += `    pub const ${k}: &str = ${str(v)};\n`;
  out += '}\n\n';
}

out += 'pub mod constants {\n';
for (const [k, v] of Object.entries(constants)) {
  if (typeof v === 'number') out += `    pub const ${k}: ${Number.isInteger(v) ? 'i64' : 'f64'} = ${v};\n`;
  else if (typeof v === 'string') out += `    pub const ${k}: &str = ${str(v)};\n`;
  else if (Array.isArray(v) && v.every((x) => typeof x === 'string'))
    out += `    pub const ${k}: &[&str] = &[${v.map(str).join(', ')}];\n`;
  else if (Array.isArray(v) && v.every((x) => typeof x === 'number'))
    out += `    pub const ${k}: &[f64] = &[${v.map(num).join(', ')}];\n`;
  else console.warn('not written:', k);
}
out += '}\n\n';

const value = (v: unknown) =>
  typeof v === 'boolean'
    ? `Value::Bool(${v})`
    : typeof v === 'number'
      ? `Value::Num(${num(v)})`
      : `Value::Text(${str(String(v))})`;
const opt = (n: number | undefined) => (n === undefined ? 'None' : `Some(${num(n)})`);
const list = (l: string[]) => `&[${l.map(str).join(', ')}]`;

out += 'use crate::types::{Minigame, Setting, Value};\n\npub static MINIGAMES: &[Minigame] = &[\n';
for (const d of Object.values(MINIGAME_REGISTRY)) {
  const settings = (d.settingsSchema ?? [])
    .map(
      (s) =>
        `Setting { key: ${str(s.key)}, kind: ${str(s.type)}, label: ${str(s.label)}, description: ${str(s.description)}, default: ${value(s.default)}, min: ${opt(s.min)}, max: ${opt(s.max)}, step: ${opt(s.step)}, options: ${list(s.options ?? [])}, max_length: ${opt(s.maxLength)} }`,
    )
    .join(',\n            ');
  const a = d.preloadAssets;
  out += `    Minigame {
        id: ${str(d.id)},
        display_name: ${str(d.displayName)},
        description: ${str(d.description)},
        category: ${str(d.category)},
        icon: ${str(d.icon)},
        min_players: ${d.minPlayers},
        max_players: ${d.maxPlayers},
        estimated_seconds: ${d.estimatedDurationSeconds},
        supports_teams: ${d.supportsTeams},
        instruction_seconds: ${d.instructionDurationSeconds},
        preload_images: ${list(a.images)},
        preload_sounds: ${list(a.sounds)},
        preload_data: ${list(a.data)},
        preload_bytes: ${a.estimatedSizeBytes},
        join_policy: ${str(d.joinInProgressPolicy)},
        tags: ${list(d.tags)},
        settings: &[
            ${settings}
        ],
    },\n`;
}
out += '];\n';
writeFileSync(join(import.meta.dirname, 'src/generated.rs'), out);
