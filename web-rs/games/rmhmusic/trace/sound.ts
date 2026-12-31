/**
 * The recorded zones of the sampled instruments, taken from the TypeScript (which
 * `scripts/rmhmusic/build-instruments.ts` writes) into `data/sound.rs`, which the crate includes.
 *
 *   pnpm exec tsx --tsconfig tsconfig.site.json web-rs/games/rmhmusic/trace/sound.ts
 */
import { mkdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { INSTRUMENT_IDS } from '@/lib/rmhmusic/learn/audio/instruments/types';
import { ZONES } from '@/lib/rmhmusic/learn/audio/instruments/zones-data';

const float = (n: number) => (Number.isInteger(n) ? `${n}.0` : String(n));

const out = [
  '// Written by trace/sound.ts from zones-data.ts. In the order of `InstrumentId::ALL`:',
  '// (file, key centre, tune cents, gain dB, start offset s).',
  `pub(super) const ZONES: [&[Zone]; ${INSTRUMENT_IDS.length}] = [`,
  ...INSTRUMENT_IDS.flatMap((id) => [
    `    // ${id}`,
    '    &[',
    ...ZONES[id].map(
      (z) =>
        `        (${JSON.stringify(z.file)}, ${z.keyCenter}, ${float(z.tuneCents)}, ${float(z.gainDb)}, ${float(z.startOffsetS)}),`,
    ),
    '    ],',
  ]),
  '];',
  '',
].join('\n');

const folder = join(import.meta.dirname, '../data');
mkdirSync(folder, { recursive: true });
writeFileSync(join(folder, 'sound.rs'), out);
console.log(`data/sound.rs: ${(out.length / 1024).toFixed(1)} KB`);
