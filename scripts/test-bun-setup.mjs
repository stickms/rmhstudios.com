/**
 * What the unit suite needs from Bun before a test file loads (`scripts/test-bun.mjs` passes it as `--preload`): the
 * imports Vitest answers with an alias, and a pipe number TypeScript reads that only Node has.
 */
import childProcess from 'node:child_process';
import nodeModule from 'node:module';
import { plugin, spawn as bunSpawn } from 'bun';
import { FRAMER_MOTION_INTERNALS } from '../framer-motion-internals.mjs';
import { I18N_RUNTIME_ALIASES } from '../i18n-runtime-aliases.mjs';

if (process.env.CI === 'snapshots') delete process.env.CI;

plugin({
  name: 'site aliases',
  setup(build) {
    for (const [name, path] of Object.entries({ ...FRAMER_MOTION_INTERNALS, ...I18N_RUNTIME_ALIASES })) {
      build.onResolve({ filter: new RegExp(`^${name.replace(/[/-]/g, '\\$&')}$`) }, () => ({ path }));
    }
  },
});

/**
 * TypeScript's synchronous API reads and writes its helper's pipes by number, from `child.stdout._handle.fd`, which
 * only Node has. Bun gives the numbers of pipes past the third, so the helper gets its two there.
 */
const spawn = childProcess.spawn;
childProcess.spawn = function (command, args, ...rest) {
  if (!/[\\/]@typescript[\\/]/.test(command)) return spawn.call(this, command, args, ...rest);
  const child = bunSpawn(['/bin/sh', '-c', 'exec "$0" "$@" <&3 >&4 3>&- 4>&-', command, ...args], {
    stdio: ['ignore', 'ignore', 'inherit', 'pipe', 'pipe'],
  });
  const pipe = (fd) => ({ _handle: { fd }, pause() {}, unref() {}, destroy() {} });
  return {
    stdin: pipe(child.stdio[3]),
    stdout: pipe(child.stdio[4]),
    kill: () => child.kill(),
    unref: () => child.unref(),
  };
};
nodeModule.syncBuiltinESMExports();
