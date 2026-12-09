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

/**
 * The instructions of one stage (comments dropped, continuation lines joined). As BuildKit reads it: a comment line
 * inside a continued RUN is removed before the lines are joined, so the RUN stays one instruction.
 */
function stage(name: string): string[] {
  const lines = dockerfile
    .split('\n')
    .filter((l) => !/^\s*#/.test(l))
    .join('\n')
    // `a \<newline>  b` joins as `a b`: the space before the backslash and the indent after it are one separator.
    .replace(/[ \t]*\\\n\s*/g, ' ')
    .split('\n');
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
      'public-static',
      'vite-builder',
      'vite-builder',
      'vite-builder',
      'vibe-builder',
      'server-builder',
      'runner-context',
      'runner-context',
      'runner-context',
      'runner-context',
      'build-gates',
    ]);
    for (const c of staged) {
      expect(c, c).toMatch(/^COPY --link --from=\S+ \/layers?\/(\S+\/)? \/$/);
      // The staging stage owns the chown (numeric, 1001:1001); a --chown here would rewrite the staged `app/` entry.
      expect(c, c).not.toContain('--chown');
    }
  });

  it('stages every staged tree with a numeric 1001:1001 owner and epoch mtimes, directories included', () => {
    for (const name of [
      'prisma-client',
      'server-builder',
      'vibe-builder',
      'public-static',
      'vite-builder',
      'runner-context',
      'build-gates',
    ]) {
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
    for (const name of ['traced', 'output', 'nitro'])
      expect(copies, name).toContain(`COPY --link --from=vite-builder /layers/${name}/ /`);
    // The static set is split out to a tree that does not ship; the runner takes the same files from public-static,
    // and build-gates proves the two equal (below).
    expect(split).toContain('split-static-output.mjs /app/public /app/.output/public /static-built');
    expect(copies).toContain('COPY --link --from=public-static /layers/static/ /');
    expect(copies.filter((c) => c.includes('/layers/static/'))).toHaveLength(1);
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
    const run = vite[split];
    expect(run.indexOf('rm -rf /app/.output/public/models')).toBeGreaterThan(-1);
    expect(run.indexOf('rm -rf /app/.output/public/models')).toBeLessThan(run.indexOf('split-static-output.mjs'));
    expect(vite.slice(split + 1).filter((l) => l.startsWith('RUN') || l.startsWith('COPY'))).toEqual([]);
  });

  it('builds, splits and stages .output in ONE RUN (a later RUN would copy every file up out of the layer below)', () => {
    const runs = stage('vite-builder').filter((l) => l.startsWith('RUN'));
    expect(runs).toHaveLength(1);
    for (const step of ['vite build', 'split-static-output.mjs', 'mv /app/.output /layers/output/app/.output', 'chown -R 1001:1001'])
      expect(runs[0], step).toContain(step);
  });

  it("the static layer is built from public/ alone, by Nitro's own compression, and pruned like the build", () => {
    const body = stage('public-static');
    expect(dockerfile).toMatch(/^FROM deps AS public-static$/m);
    // ONE instruction and no COPY: a COPY layer under a RUN that chowns and touches every file stores each file twice
    // (a layer cannot record a metadata-only change), doubling what cache-static holds and a cache miss pulls.
    expect(body).toHaveLength(1);
    const [run] = body;
    expect(run).toMatch(/^RUN /);
    for (const mount of [
      '--mount=type=bind,source=public,target=/src/public',
      '--mount=type=bind,from=image-variants,source=/app/public/images/_variants,target=/src/variants',
      '--mount=type=bind,source=scripts/docker/static-layer.mjs,target=/opt/static-layer.mjs',
    ])
      expect(run, mount).toContain(mount);
    // public/ first, then the variants over it, as vite-builder layers them; then stage, then owner and mtimes.
    const order = [
      'cp -a /src/public/. /layers/static/app/.output/public/',
      'cp -a /src/variants/. /layers/static/app/.output/public/images/_variants/',
      'static-layer.mjs stage /layers/static/app/.output/public /static.sha256',
      'chown -R 1001:1001 /layers/static/app',
      'find /layers/static -exec touch -h -d @0 {} +',
    ].map((step) => run.indexOf(step));
    expect(order.every((at) => at > -1), JSON.stringify(order)).toBe(true);
    expect([...order].sort((a, b) => a - b)).toEqual(order);
    // Its sums ride in a stage of their own, so the check below reads them without pulling the 310 MB layer.
    expect(stage('public-static-sums')).toEqual(['COPY --from=public-static /static.sha256 /static.sha256']);
  });
});

describe('vite-builder inputs', () => {
  const vite = stage('vite-builder');
  const copies = vite.filter((l) => l.startsWith('COPY'));
  const run = vite.find((l) => l.startsWith('RUN'))!;

  it('copies with --link, so the copies overlap the node_modules download instead of waiting for it', () => {
    expect(copies).toHaveLength(4);
    for (const c of copies) expect(c, c).toMatch(/^COPY --link /);
    // A linked layer is not diffed against the one below: the context copy must not carry public/ a second time.
    expect(copies[1]).toMatch(/^COPY --link --exclude=public --exclude=go-services /);
  });

  it('copies the regenerated variant manifest AFTER the context, so it wins over the committed one', () => {
    expect(copies[0]).toBe('COPY --link public ./public/');
    expect(copies[1]).toMatch(/ \. \.$/);
    expect(copies.slice(2)).toEqual([
      'COPY --link --from=image-variants /app/public/images/_variants ./public/images/_variants',
      'COPY --link --from=image-variants /app/lib/images/variants.gen.ts ./lib/images/variants.gen.ts',
    ]);
  });

  it('generates only the pre-paint bundle (vite build writes the route tree itself), beside the islands', () => {
    expect(run).not.toContain('gen:code');
    expect(run).not.toContain('gen:routes');
    expect(run).not.toContain('gen-route-tree');
    // Side by side, through the helper that fails the RUN if either fails; both finish before the site build.
    expect(run).toContain(
      "node scripts/docker/parallel.mjs 'pnpm exec tsx scripts/build-prepaint.ts' 'pnpm exec vite build -c vite.islands.config.ts' &&",
    );
    expect(run.indexOf('scripts/docker/parallel.mjs')).toBeLessThan(run.indexOf('CLIENT_SOURCEMAP=hidden'));
  });

  it('gives V8 a larger young generation for the build', () => {
    expect(run).toContain("NODE_OPTIONS='--max-old-space-size=8192 --max-semi-space-size=64' pnpm exec vite build");
  });
});

describe('Dockerfile bundle gates', () => {
  const run = stage('vite-builder').find((l) => l.includes('vite build'))!;
  const gates = stage('build-gates').join('\n');

  it('builds with HIDDEN client sourcemaps only (no sourceMappingURL comment ships, no server maps nobody reads)', () => {
    expect(run).toContain('CLIENT_SOURCEMAP=hidden');
    expect(run).not.toContain('--sourcemap');
    expect(readFileSync(join(ROOT, 'vite.config.ts'), 'utf8')).toContain("process.env.CLIENT_SOURCEMAP === 'hidden'");
  });

  it("checks that the server render links the client build's entry sheets, right after the build", () => {
    expect(run.indexOf('node scripts/check-ssr-css-hash.mjs')).toBeGreaterThan(run.lastIndexOf('pnpm exec vite build'));
  });

  it('runs both gates and the static-layer check in build-gates, on the raw output set aside with its maps', () => {
    expect(dockerfile).toMatch(/^FROM vite-builder AS build-gates$/m);
    expect(gates).toContain('--mount=type=bind,from=public-static-sums,source=/static.sha256,target=/tmp/static.sha256');
    // Side by side, so the RUN takes as long as the slowest check; the helper fails the RUN if any of them fails.
    expect(gates).toContain(
      "node scripts/docker/parallel.mjs 'BUNDLE_BUDGET_ROOT=/gates/app pnpm run check:bundle-budget' " +
        "'BUNDLE_BUDGET_ROOT=/gates/app pnpm exec tsx scripts/check-entry-composition.ts --strict' " +
        "'node scripts/docker/static-layer.mjs verify /tmp/static.sha256 /static-built' && mkdir -p /layers/gates",
    );
    // Hard links (no bytes copied), made after the build and before the maps go.
    const aside = run.indexOf('cp -al /app/.output /app/dist-islands /gates/app/');
    expect(aside).toBeGreaterThan(run.lastIndexOf('pnpm exec vite build'));
    expect(aside).toBeLessThan(run.indexOf("-name '*.map' -o -name '*.map.gz'"));
  });

  it('the image cannot be produced unless build-gates passed (an edge from the runner)', () => {
    expect(stage('runner')).toContain('COPY --link --from=build-gates /layers/gates/ /');
  });

  it('deletes every map, and its precompressed copies, before anything stages .output', () => {
    const del = run.indexOf("-name '*.map' -o -name '*.map.gz'");
    expect(del).toBeGreaterThan(-1);
    expect(del).toBeLessThan(run.indexOf('split-static-output.mjs'));
    expect(run).toContain('-delete');
    expect(run).toMatch(/sourcemaps left in \.output/);
  });
});

describe('web image cache', () => {
  it("caches the runner's layers inline and reads them back from the last release", () => {
    const web = /target "web" \{[\s\S]*?\n\}/.exec(bake)![0];
    expect(web).toContain('cache-to = ["type=inline"]');
    expect(web).toContain('cache-from = concat(reusable_caches(), ["type=registry,ref=${IMAGE_WEB}:latest"])');
  });

  it("publishes the static layer's stage cache, and every image build reads it", () => {
    expect(bake).toMatch(/target "cache-static" \{[\s\S]*?target = "public-static-sums"[\s\S]*?mode=max[\s\S]*?\n\}/);
    expect(bake).toContain('"type=registry,ref=${IMAGE_WEB}:cache-static"');
    const workflow = readFileSync(join(ROOT, '.github/workflows/build-cache.yml'), 'utf8');
    expect(workflow).toMatch(/docker buildx bake -f docker-bake\.hcl [^\n]*\bcache-static\b/);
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
    for (const t of ['web', 'cache-media', 'cache-static', 'variants-export'])
      expect(bake, t).toMatch(new RegExp(`target "${t}" \\{[^}]*contexts\\s*=\\s*variants_seed_context\\(\\)`));
    for (const [t, image] of [['web', 'IMAGE_WEB'], ['full', 'IMAGE_FULL'], ['exchange', 'IMAGE_EXCHANGE']])
      expect(bake, t).toMatch(new RegExp(`target "${t}" \\{[^}]*tags\\s*=\\s*image_tags\\(${image}\\)`));
  });
});
