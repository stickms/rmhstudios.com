/**
 * RMH Datacenter's pictures for the effects kit's WebGL effects, drawn from the estate's own data.
 *
 *   public/rmh-datacenter/hall-<campus>.svg   one per campus: its hall, under a lancet window glazed by its PUE. The
 *                                            facilities page's particle disintegration morphs between them.
 *   public/rmh-datacenter/nave-stone.svg     the cooling page's hall in stone, and
 *   public/rmh-datacenter/nave-glass.svg     the same hall glazed by inlet temperature (open air, the worst case);
 *                                            the liquid cursor wipes the stone away to show the glass.
 *
 * WebGL needs pictures from our own origin, and SVG keeps them small and exact. Text is left out on purpose: an SVG
 * drawn as an image cannot use the site's web fonts. Re-run after changing a hall, a PUE or the thermal model:
 *
 *     pnpm exec tsx scripts/gen-datacenter-pictures.ts
 *
 * `lib/datacenter/__tests__/pictures.test.ts` fails when a written file is stale.
 */
import { mkdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { datacenterPictures } from '../lib/datacenter/pictures';

if (process.argv[1] && fileURLToPath(import.meta.url) === process.argv[1]) {
  const dir = join(process.cwd(), 'public', 'rmh-datacenter');
  mkdirSync(dir, { recursive: true });
  for (const [name, svg] of Object.entries(datacenterPictures())) {
    writeFileSync(join(dir, name), svg);
    process.stdout.write(`wrote public/rmh-datacenter/${name}\n`);
  }
}
