/** Unknown inputs always take the full path; only proven non-runtime inputs skip builds. */
import { execFileSync } from 'node:child_process';
import { appendFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { pathToFileURL } from 'node:url';
export function classifyFiles(files) {
  if (!files.length) return { checks: true, frontend: true, candidate: true, deps: true, rust: true };
  const docsOnly = (file) =>
    (file.startsWith('docs/') && !file.endsWith('/package.json')) ||
    /(^|\/)(AGENTS|CLAUDE)\.md$/.test(file);
  // Documents a test reads as data (lib/__tests__/design-sources.test.ts): a change to one is still tested, but it
  // cannot change an image, so it builds nothing.
  const gateInput = (file) =>
    [
      'docs/design-sources.md',
      'docs/game-art-credits.md',
      'docs/void-breaker/ASSET_SOURCES.md',
    ].includes(file);
  const noFrontend = (file) =>
    docsOnly(file) ||
    /(^|\/)(__tests__|__mocks__)\//.test(file) ||
    /\.(test|spec)\.[cm]?[jt]sx?$/.test(file) ||
    file.startsWith('go-services/') ||
    file.startsWith('deploy/') ||
    file.startsWith('.github/') ||
    file === 'deploy.sh';
  const testOnly = (file) =>
    /(^|\/)(__tests__|__mocks__)\//.test(file) || /\.(test|spec)\.[cm]?[jt]sx?$/.test(file);
  // The candidate image compiles and exercises runtime changes. The standalone Rust checks are needed for Rust source,
  // its CI wiring, and unknown paths; proven non-Rust areas can skip that several-minute workspace job on a PR.
  const noRust = (file) =>
    docsOnly(file) ||
    file.startsWith('docs/') ||
    file === 'deploy.sh' ||
    /^(app|components|deploy|features|go-services|hooks|lib|locales|public|server|stores|testing)\//.test(file);
  // Inputs the Rust workspace checks copy from outside web-rs. Keep this in step with its sparse checkout.
  const rustInput = (file) =>
    file.startsWith('web-rs/') ||
    file.startsWith('.github/workflows/') ||
    [
      'app/globals/base-interaction.css',
      'app/globals/page-motion.css',
      'app/palettes/pdf.css',
      'components/explore/explore-index.css',
      'components/explore/explore-modal.css',
      'components/explore/nebula/nebula.css',
      'components/library/library/reader.css',
      'components/reading/reading.css',
      'components/rmhvibe/VibeFrame.tsx',
      'components/shell/orbit-stand.css',
      'data/medschools/crests.json',
      'data/medschools/schools.json',
      'features/rmexchange/engine/instruments.ts',
      'features/balatro/engine/game-pack.json',
      'features/balatro/engine/engine.json',
      'features/balatro/engine/mp/bridge-schema.gen.ts',
      'lib/auth/oauth-clients.ts',
      'lib/device-data/registry.ts',
      'lib/emoji/shortcodes.json',
      'lib/internal-affairs/landing.html',
      'lib/internal-affairs/department.html',
      'lib/internal-affairs/success.html',
      'lib/internal-affairs/appeal.html',
      'lib/planet/space/views.json',
      'lib/shared/realtime/protocol.ts',
      'lib/themes/tokens.ts',
      'lib/toolbox/password-words.ts',
      'locales/en/c-ui.json',
      'server/socket-server/config.ts',
    ].includes(file) ||
    file.startsWith('app/routes/strategies/') ||
    file.startsWith('data/rmhbox/') ||
    file.startsWith('features/balatro/engine/lua/mp_test/') ||
    file.startsWith('features/balatro/engine/mp/__fixtures__/') ||
    file.startsWith('public/kowloon/fighter/') ||
    file.startsWith('public/tf2-hud/base/');
  // What the production dependency audit reads: manifests, the lockfile and what decides the install.
  const depsInput = (file) =>
    /(^|\/)package\.json$/.test(file) ||
    ['pnpm-lock.yaml', 'pnpm-workspace.yaml', '.npmrc'].includes(file) ||
    file.startsWith('patches/');
  return {
    checks: !files.every(docsOnly) || files.some(gateInput),
    frontend: !files.every(noFrontend),
    candidate: !files.every((file) => docsOnly(file) || testOnly(file)),
    deps: files.some(depsInput),
    rust: files.some(rustInput) || !files.every(noRust),
  };
}
if (process.argv[1] && pathToFileURL(resolve(process.argv[1])).href === import.meta.url) {
  let result = { checks: true, frontend: true, candidate: true, deps: true, rust: true };
  if (process.env.BASE_SHA && /^[a-f0-9]{40}$/.test(process.env.BASE_SHA)) {
    try {
      const files = execFileSync(
        'git',
        ['diff', '--name-only', '-z', process.env.BASE_SHA, 'HEAD'],
        { encoding: 'utf8' },
      )
        .split('\0')
        .filter(Boolean);
      result = classifyFiles(files);
    } catch {
      /* Missing history is a full check, never a skip. */
    }
  }
  if (!process.env.GITHUB_OUTPUT) throw new Error('GITHUB_OUTPUT is required');
  for (const [key, value] of Object.entries(result))
    appendFileSync(process.env.GITHUB_OUTPUT, `${key}=${value}\n`);
}
