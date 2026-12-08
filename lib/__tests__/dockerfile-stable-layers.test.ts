/**
 * The web image's layer layout, as a contract (Dockerfile, "Stable layers" above the runner).
 *
 * Every deploy pushes the layers whose digest changed and the VPS pulls them, so a layer whose bytes did not change
 * must not get a new digest. A layer's digest covers every file's mtime and owner, and `COPY --link src ./dest`
 * writes the destination's missing parent directories with the current time, so the stable layers are staged at
 * their final path with a fixed owner and mtime and copied with `COPY --link --from=<stage> /layers/<name>/ /`.
 * Each rule below is one a plausible edit would break silently: the image still builds and runs, and only the
 * deploy gets slower again.
 */
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';

const ROOT = process.cwd();
const dockerfile = readFileSync(join(ROOT, 'Dockerfile'), 'utf8');
const bake = readFileSync(join(ROOT, 'docker-bake.hcl'), 'utf8');

/** The instructions of one stage (comments dropped, continuation lines joined). */
function stage(name: string): string[] {
  const lines = dockerfile.replace(/\\\n\s*/g, ' ').split('\n');
  const start = lines.findIndex((l) => new RegExp(`^FROM \\S+ AS ${name}$`).test(l.trim()));
  expect(start, `no stage ${name}`).toBeGreaterThan(-1);
  const rest = lines.slice(start + 1);
  const end = rest.findIndex((l) => /^FROM /.test(l));
  return (end === -1 ? rest : rest.slice(0, end)).map((l) => l.trim()).filter((l) => l && !l.startsWith('#'));
}

describe('Dockerfile stable layers', () => {
  const runner = stage('runner');
  const copies = runner.filter((l) => l.startsWith('COPY'));

  it('every runner COPY is --link and no RUN follows the first one', () => {
    expect(copies.length).toBeGreaterThan(5);
    for (const c of copies) expect(c, c).toMatch(/^COPY --link /);
    const firstCopy = runner.findIndex((l) => l.startsWith('COPY'));
    expect(runner.slice(firstCopy).filter((l) => l.startsWith('RUN'))).toEqual([]);
  });

  it('copies each staged tree root-to-root, so the layer has no copy-time directory', () => {
    const staged = copies.filter((c) => /\/layers?\//.test(c));
    expect(staged.map((c) => c.replace(/^COPY --link --from=(\S+) .*$/, '$1'))).toEqual([
      'prisma-client',
      'prisma-client',
      'vite-builder',
      'vite-builder',
      'vite-builder',
      'vite-builder',
      'vibe-builder',
      'server-builder',
      'runner-context',
      'runner-context',
      'runner-context',
      'runner-context',
    ]);
    for (const c of staged) {
      expect(c, c).toMatch(/^COPY --link --from=\S+ \/layers?\/(\S+\/)? \/$/);
      // The staging stage owns the chown (numeric, 1001:1001); a --chown here would rewrite the staged `app/` entry.
      expect(c, c).not.toContain('--chown');
    }
  });

  it('stages every staged tree with a numeric 1001:1001 owner and epoch mtimes, directories included', () => {
    for (const name of ['prisma-client', 'server-builder', 'vibe-builder', 'vite-builder', 'runner-context']) {
      const body = stage(name).join('\n');
      expect(body, name).toMatch(/chown -R 1001:1001 \/layers?\b/);
      expect(body, name).toMatch(/find \/layers?\S*( \/layers\S*)* -exec touch -h -d @0 \{\} \+/);
    }
  });

  it('copies no build-context path straight into the runner (a checkout mtime would give it a new digest every build)', () => {
    for (const c of copies) expect(c, c).toMatch(/--from=/);
  });

  it('only node_modules is copied any other way (prod-deps /app, see there)', () => {
    expect(copies.filter((c) => !/ \/layers?\/\S*\/ \/$/.test(c))).toEqual([
      'COPY --link --from=prod-deps --chown=1001:1001 /app /app',
    ]);
  });

  it('splits all of .output into the four staged trees, so nothing ships outside a stable-layer copy', () => {
    const split = stage('vite-builder').find((l) => l.includes('split-static-output.mjs'))!;
    for (const name of ['static', 'traced', 'output', 'nitro'])
      expect(copies, name).toContain(`COPY --link --from=vite-builder /layers/${name}/ /`);
    expect(split).toContain('mv /app/.output /layers/output/app/.output');
    expect(split).toContain('mv /app/.output/nitro.json /layers/nitro/app/.output/nitro.json');
    // worker.mjs inlines the public-asset manifest with build-time mtimes: in `output` it made that layer per-build.
    expect(split).toContain('mv /app/.output/server/worker.mjs /layers/nitro/app/.output/server/worker.mjs');
  });

  it('node_modules depend on the lockfile alone; the generated Prisma client is its own layer', () => {
    expect(dockerfile).toMatch(/^FROM deps AS prod-deps$/m);
    expect(dockerfile).toMatch(/^FROM prisma-generate AS prisma-client$/m);
    expect(copies).toContain('COPY --link --from=prod-deps --chown=1001:1001 /app /app');
    // ...and prod-deps' /app holds only node_modules, with a fixed mtime, for that whole-directory copy.
    const prodDeps = stage('prod-deps').join('\n');
    expect(prodDeps).toContain("find /app -mindepth 1 -maxdepth 1 ! -name node_modules -exec rm -rf {} +");
    expect(prodDeps).toContain('touch -d @0 /app');
    // Everything `prisma generate` wrote is carried, by the list its RUN records: the client, and the schema engine
    // it downloads, which `prisma migrate` needs in deploy.sh's read-only container (prod-deps never had it).
    expect(stage('prisma-generate').join('\n')).toMatch(/find node_modules -type f -newer \S+ *\) > \/prisma-generated\.list/);
    const client = stage('prisma-client').join('\n');
    expect(client).toContain("'/node_modules/.prisma/client/default.js$'");
    expect(client).toContain("'/node_modules/@prisma/engines/schema-engine-'");
    expect(copies).toContain('COPY --link --from=prisma-client /layers/prisma-engines/ /');
    expect(copies).toContain('COPY --link --from=prisma-client /layers/prisma-client/ /');
  });

  it('the static public/ split runs after the last change to .output/public', () => {
    const vite = stage('vite-builder');
    const split = vite.findIndex((l) => l.includes('scripts/docker/split-static-output.mjs'));
    expect(split).toBeGreaterThan(-1);
    expect(vite.findIndex((l) => l.includes('rm -rf /app/.output/public/models'))).toBeLessThan(split);
    expect(vite.slice(split + 1).filter((l) => l.startsWith('RUN') || l.startsWith('COPY'))).toEqual([]);
  });
});

describe('Dockerfile bundle gates', () => {
  const run = stage('vite-builder').find((l) => l.includes('vite build --sourcemap'));

  it('builds with HIDDEN sourcemaps (no sourceMappingURL comment ships) and runs both gates on them', () => {
    expect(run).toBeDefined();
    expect(run).toContain('vite build --sourcemap hidden');
    expect(run).toContain('pnpm run check:bundle-budget');
    expect(run).toContain('scripts/check-entry-composition.ts --strict');
  });

  it('deletes every map, and its precompressed copies, after the gates and before anything copies .output', () => {
    const gate = run!.indexOf('check-entry-composition.ts --strict');
    const del = run!.indexOf("-name '*.map' -o -name '*.map.gz'");
    expect(del).toBeGreaterThan(gate);
    expect(run).toContain('-delete');
    expect(run).toMatch(/sourcemaps left in \.output/);
  });
});

describe('image variant seed', () => {
  it('an empty seed stage a named context replaces, copied in before the generator, which prunes', () => {
    expect(dockerfile).toMatch(/^FROM scratch AS variants-seed$/m);
    const iv = stage('image-variants');
    const seed = iv.indexOf('COPY --from=variants-seed / ./public/images/_variants/');
    const gen = iv.indexOf('RUN pnpm exec tsx scripts/gen-image-variants.ts --prune');
    expect(seed).toBeGreaterThan(-1);
    expect(gen).toBeGreaterThan(seed);
  });

  it('the export stage holds only the variant files, at its root', () => {
    expect(stage('variants-export')).toEqual(['COPY --from=image-variants /app/public/images/_variants/ /']);
  });

  it('docker-bake.hcl exposes the interface CI uses', () => {
    for (const v of ['VARIANTS_SEED', 'VARIANTS_EXPORT_DIR', 'CANDIDATE_TAG']) expect(bake).toContain(`variable "${v}"`);
    expect(bake).toMatch(/target "variants-export" \{[^}]*target = "variants-export"[^}]*type=local,dest=\$\{VARIANTS_EXPORT_DIR\}/);
    for (const t of ['web', 'cache-media', 'variants-export'])
      expect(bake, t).toMatch(new RegExp(`target "${t}" \\{[^}]*contexts\\s*=\\s*variants_seed_context\\(\\)`));
    for (const [t, image] of [['web', 'IMAGE_WEB'], ['full', 'IMAGE_FULL'], ['exchange', 'IMAGE_EXCHANGE']])
      expect(bake, t).toMatch(new RegExp(`target "${t}" \\{[^}]*tags\\s*=\\s*image_tags\\(${image}\\)`));
  });
});
