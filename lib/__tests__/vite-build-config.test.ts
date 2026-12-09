/**
 * The production build settings in vite.config.ts whose failure is silent: the build still succeeds, and what breaks
 * shows up only on the live site.
 *
 * - The server render links the two entry sheets (app/site-tier.css, app/app-tier.css) by URL. Tailwind compiles them
 *   in the client build only, and the server builds take that URL from the client build (tierSheetUrlsFromClient).
 *   If the URL were wrong, every page would render unstyled.
 * - Every other `*.css?url` sheet is compiled by each server build on its own, and linked by the hash of that output.
 *   Fonts stay out of stylesheets in every environment (root `build.assetsInlineLimit`): with the rule on the client
 *   only, the ssr build inlined small font subsets and linked sheets the client never wrote.
 * - console.log/debug are stripped from the browser bundle only (docs/opti/plan.md 1.4). This used to be
 *   `esbuild: { pure }`, which Vite 8 ignores. In the server bundles, console.log lines are the container's logs.
 * - Maps are written for the client only when the image build asks (CLIENT_SOURCEMAP=hidden).
 *
 * The image build checks the first point against the real output too (scripts/check-ssr-css-hash.mjs,
 * lib/__tests__/check-ssr-css-hash.test.ts).
 */
import { describe, expect, it } from 'vitest';
import type { Plugin, UserConfig } from 'vite';

async function loadConfig(): Promise<UserConfig> {
  return (await import('../../vite.config')).default as UserConfig;
}

function flatPlugins(config: UserConfig): Plugin[] {
  const out: Plugin[] = [];
  const walk = (p: unknown) => {
    if (Array.isArray(p)) p.forEach(walk);
    else if (p && typeof p === 'object' && 'name' in p) out.push(p as Plugin);
  };
  walk(config.plugins);
  return out;
}

type Hook = (...args: unknown[]) => unknown;
function hook(plugin: Plugin, name: 'generateBundle' | 'load' | 'configResolved'): Hook {
  const h = plugin[name] as unknown;
  return (typeof h === 'function' ? h : (h as { handler: Hook }).handler) as Hook;
}

/** A plugin context for one environment; `error` throws as Rollup's does. */
function ctx(environment: string) {
  return {
    environment: { name: environment },
    error(message: string): never {
      throw new Error(message);
    },
  };
}

describe('vite.config.ts production build', () => {
  it('has no esbuild options (Vite 8 ignores them) and strips console.log/debug from the client only', async () => {
    const config = await loadConfig();
    expect(config).not.toHaveProperty('esbuild');
    const client = config.environments?.client?.build?.rolldownOptions as { treeshake?: unknown } | undefined;
    expect(client?.treeshake).toEqual({ manualPureFunctions: ['console.log', 'console.debug'] });
    for (const name of ['ssr', 'nitro']) {
      const env = config.environments?.[name]?.build?.rolldownOptions as { treeshake?: unknown } | undefined;
      expect(env?.treeshake, `${name} must keep console.log: it is the server's log output`).toBeUndefined();
    }
    expect((config.build?.rolldownOptions as { treeshake?: unknown } | undefined)?.treeshake).toBeUndefined();
  });

  it('runs Tailwind in the client build only, and everywhere in dev', async () => {
    const tailwind = flatPlugins(await loadConfig()).filter((p) => p.name.startsWith('@tailwindcss/vite'));
    expect(tailwind.length).toBeGreaterThan(0);
    const env = (name: string, command: 'build' | 'serve') => ({ name, config: { command } });
    for (const plugin of tailwind) {
      const applies = plugin.applyToEnvironment as (e: unknown) => boolean;
      expect(applies(env('client', 'build'))).toBe(true);
      expect(applies(env('ssr', 'build'))).toBe(false);
      expect(applies(env('nitro', 'build'))).toBe(false);
      expect(applies(env('ssr', 'serve'))).toBe(true);
    }
  });

  it('keeps fonts out of stylesheets in every environment, so a `?url` sheet gets the same name on client and server', async () => {
    // The server render links a `*.css?url` sheet by the name the ssr build hashes from the CSS it compiles. With the
    // font rule on the client only, the ssr build inlined subsets under 4 KB and linked files the client never wrote.
    const config = await loadConfig();
    const limit = config.build?.assetsInlineLimit as
      ((file: string, content: Buffer) => boolean | undefined) | undefined;
    expect(typeof limit).toBe('function');
    expect(limit!('/repo/node_modules/@fontsource/x/latin.woff2', Buffer.alloc(10))).toBe(false);
    expect(limit!('/repo/public/fonts/x.woff', Buffer.alloc(10))).toBe(false);
    expect(limit!('/repo/app/icon.svg', Buffer.alloc(10))).toBeUndefined();
    // No environment overrides it (an override on one side is how the names drifted apart).
    for (const [name, env] of Object.entries(config.environments ?? {}))
      expect(env?.build, name).not.toHaveProperty('assetsInlineLimit');
  });

  describe('tier sheet URLs from the client build', () => {
    async function plugin() {
      // A fresh instance each time (the one in the plugin list keeps the URLs it has seen), checked to be the one the
      // build uses.
      const mod = await import('../../vite.config');
      const used = flatPlugins(mod.default as UserConfig).find((x) => x.name === 'rmh:tier-sheet-urls-from-client');
      if (!used) throw new Error('rmh:tier-sheet-urls-from-client is not in the plugin list');
      const p = mod.tierSheetUrlsFromClient();
      expect(p.name).toBe(used.name);
      return p;
    }
    const bundle = (...files: string[]) => Object.fromEntries(files.map((f) => [f, {}]));
    const siteId = '/repo/app/site-tier.css?url';
    const appId = '/repo/app/app-tier.css?url';

    it('gives the server builds the exact files the client build wrote', async () => {
      const p = await plugin();
      expect(p.apply).toBe('build');
      expect(p.enforce).toBe('pre');
      hook(p, 'configResolved').call(ctx('client'), { base: '/' });
      hook(p, 'generateBundle').call(
        ctx('client'),
        {},
        bundle('assets/site-tier-AbC_12.css', 'assets/app-tier-Zz9-x.css', 'assets/other-1.css', 'assets/x.js'),
      );
      expect(hook(p, 'load').call(ctx('ssr'), siteId)).toBe('export default "/assets/site-tier-AbC_12.css";');
      expect(hook(p, 'load').call(ctx('nitro'), appId)).toBe('export default "/assets/app-tier-Zz9-x.css";');
    });

    it('leaves the client build and every other module alone', async () => {
      const p = await plugin();
      expect(hook(p, 'load').call(ctx('client'), siteId)).toBeNull();
      expect(hook(p, 'load').call(ctx('ssr'), '/repo/app/site-tier.css')).toBeNull();
      expect(hook(p, 'load').call(ctx('ssr'), '/repo/app/globals.css?url')).toBeNull();
      expect(hook(p, 'load').call(ctx('ssr'), '/repo/components/site-tier.css?url')).toBeNull();
      // A server environment's generateBundle records nothing.
      hook(p, 'generateBundle').call(ctx('ssr'), {}, bundle());
    });

    it('fails the build when the client build did not write exactly one of each sheet', async () => {
      const p = await plugin();
      expect(() => hook(p, 'generateBundle').call(ctx('client'), {}, bundle('assets/app-tier-1.css'))).toThrow(
        /expected one site-tier stylesheet in the client build, found 0/,
      );
      expect(() =>
        hook(p, 'generateBundle').call(
          ctx('client'),
          {},
          bundle('assets/site-tier-1.css', 'assets/site-tier-2.css', 'assets/app-tier-1.css'),
        ),
      ).toThrow(/found 2/);
    });

    it('fails a server build that asks before the client build wrote the sheets', async () => {
      const p = await plugin();
      expect(() => hook(p, 'load').call(ctx('ssr'), siteId)).toThrow(/before the client build emitted it/);
    });
  });
});
