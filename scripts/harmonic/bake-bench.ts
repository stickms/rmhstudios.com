/** Times the lightmap bake of a level. `pnpm exec tsx scripts/harmonic/bake-bench.ts <level> [fast|full]` */
import { compileLevel } from '../../lib/harmonic-game/compiler';
import { HARMONIC_MATERIAL_LOOKUP } from '../../lib/harmonic-game/assets';
import { findHarmonicLevel } from '../../lib/harmonic-game/levels';

const id = process.argv[2] ?? 'h1_whiteout';
const mode = (process.argv[3] ?? 'fast') as 'fast' | 'full';
const level = findHarmonicLevel(id)!;
for (let i = 0; i < 2; i++) {
  const c = compileLevel(level.source(), { materials: HARMONIC_MATERIAL_LOOKUP, bake: mode });
  process.stdout.write(
    `${id} ${mode} total ${c.stats.ms.toFixed(0)}ms ${JSON.stringify(c.stats.bake)} faces ${c.stats.faces} leaves ${c.stats.leaves}\n`,
  );
}
