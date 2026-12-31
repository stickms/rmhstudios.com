/**
 * The sound credits as data, from `lib/rmhmusic/learn/audio/instruments/credits.ts`:
 *
 *   pnpm exec tsx web-rs/games/rmhmusic/trace/credits.ts
 *
 * The licence texts are legal text and are copied, never typed again.
 */
import { writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { INSTRUMENT_CATALOG } from '@/lib/rmhmusic/learn/audio/instruments/catalog';
import { CREDIT_ORDER, SOUND_CREDITS } from '@/lib/rmhmusic/learn/audio/instruments/credits';
import { INSTRUMENT_IDS } from '@/lib/rmhmusic/learn/audio/instruments/types';

/** A Rust raw string, which needs no escapes. */
const raw = (s: string) => {
  if (s.includes('"#')) throw new Error(`cannot quote: ${s}`);
  return `r#"${s}"#`;
};
const some = (s: string | null) => (s === null ? 'None' : `Some(${raw(s)})`);

const entries = CREDIT_ORDER.map((id) => {
  const c = SOUND_CREDITS[id];
  const sounds = INSTRUMENT_IDS.filter((i) => INSTRUMENT_CATALOG[i].credit === id);
  return `    Credit {
        id: ${raw(id)},
        work: ${raw(c.work)},
        author: ${raw(c.author)},
        licence: ${raw(c.licence)},
        licence_url: ${some(c.licenceUrl)},
        source_url: ${raw(c.sourceUrl)},
        fetched_from: ${some(c.fetchedFrom)},
        note: ${some(c.note)},
        changes: ${raw(c.changes)},
        licence_text: ${some(c.licenceText)},
        sounds: &[${sounds.map(raw).join(', ')}],
    },`;
});

writeFileSync(
  join(import.meta.dirname, '../src/ui/home/credits_data.rs'),
  `// Written by \`trace/credits.ts\`; do not edit.
use super::credits::Credit;

#[rustfmt::skip]
pub static CREDITS: &[Credit] = &[
${entries.join('\n')}
];
`,
);
