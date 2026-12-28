/**
 * Writes `.output/server/web-rs.json`: what the Rust web server (web-rs/, docs/web-rs.md) needs from the Vite build. The
 * two draw pages side by side until the last React page is gone, so the stylesheets' hashed names, the pre-paint
 * script, the security headers and the translations have one source, here.
 *
 * Usage, after `vite build`: pnpm exec tsx scripts/web-rs/bridge.ts [<.output dir>]
 */
import { createHash } from 'node:crypto';
import { existsSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';
import { DEFAULT_FONTS, FONT_CATALOGUE } from '@/lib/appearance/fonts';
import { buildCspPolicy, FRAME_ANCESTORS, REPORTING_ENDPOINTS } from '@/lib/csp/policy.server';
import { LOCALES } from '@/lib/i18n/config';
import { OG_CARD_VERSION } from '@/lib/og/static-card-index';
import { buildPrepaintConfig, PREPAINT_BODY_SCRIPT, serializePrepaintConfig } from '@/lib/prepaint/config';
import { PREPAINT_CODE } from '@/lib/prepaint/generated';
import { jsonLdScript, organizationSchema, websiteSchema } from '@/lib/schema';
import { STATIC_DOCUMENT_SPECULATION_RULES, STATIC_DOCUMENT_VIEW_TRANSITION_CSS } from '@/lib/static-document';
import namespaces from '@/web-rs/crates/ui/namespaces.json';

const output = resolve(process.argv[2] ?? '.output');
const assets = readdirSync(join(output, 'public/assets'));

/** The URL of the one built file called `<name>-<hash>.<extension>`, among those that begin with `start`. */
function asset(name: string, extension: string, start = ''): string {
  const pattern = new RegExp(`^${name}-[\\w-]{8}\\.${extension}$`);
  const found = assets.filter(
    (file) => pattern.test(file) && readFileSync(join(output, 'public/assets', file), 'utf8').startsWith(start),
  );
  if (found.length !== 1)
    throw new Error(`expected one built ${name}.${extension}, found: ${found.join(', ') || 'none'}`);
  return `/assets/${found[0]}`;
}

/** Each site route's stylesheets, in the order React links them: the site's, then each layout's, then its own. */
async function stylesheets(): Promise<Record<string, string[]>> {
  const server = join(output, 'server');
  const file = readdirSync(server).find((name) => name.startsWith('_tanstack-start-manifest_v-'));
  if (!file) throw new Error(`no route manifest in ${server}`);
  const module = (await import(pathToFileURL(join(server, file)).href)) as Record<string, unknown>;
  const read = Object.values(module).find((value) => typeof value === 'function') as () => {
    routes: Record<string, { css?: string[]; children?: string[] }>;
  };
  const { routes } = read();
  const out: Record<string, string[]> = {};
  const visit = (id: string, above: string[]) => {
    const css = [...above, ...(routes[id]?.css ?? [])];
    if (id.startsWith('/_site/')) out[id] = [...new Set(css)];
    for (const child of routes[id]?.children ?? []) visit(child, css);
  };
  visit('__root__', [asset('site-tier', 'css')]);
  return out;
}

/** The namespaces the Rust pages read, in every language with an address. A missing one is drawn in English. */
function catalogs() {
  const out: Record<string, Record<string, Record<string, string>>> = {};
  for (const locale of LOCALES) {
    if (locale === 'en') continue;
    out[locale] = {};
    for (const namespace of namespaces) {
      const file = join('locales', locale, `${namespace}.json`);
      if (!existsSync(file)) continue;
      const strings = JSON.parse(readFileSync(file, 'utf8')) as Record<string, unknown>;
      out[locale][namespace] = Object.fromEntries(
        Object.entries(strings).filter((entry): entry is [string, string] => typeof entry[1] === 'string'),
      );
    }
  }
  return out;
}

const sheets = (mono: boolean) =>
  Object.fromEntries(
    FONT_CATALOGUE.filter((font) => (font.kind === 'mono') === mono).map((font) => [
      font.id,
      // A page's own sheet may share a font's name (`charter`); only the font's is a list of faces.
      font.id === DEFAULT_FONTS[mono ? 'mono' : 'main'] ? '' : asset(font.id, 'css', '@font-face'),
    ]),
  );

const rulesHash = createHash('sha256').update(STATIC_DOCUMENT_SPECULATION_RULES).digest('base64');

const bridge = {
  siteSheet: asset('site-tier', 'css'),
  latinFont: asset(`${DEFAULT_FONTS.main}-latin-400-normal`, 'woff2'),
  css: await stylesheets(),
  prepaint: {
    config: serializePrepaintConfig(buildPrepaintConfig({ fonts: { t: sheets(false), m: sheets(true) } })),
    head: PREPAINT_CODE,
    body: PREPAINT_BODY_SCRIPT,
  },
  jsonLd: jsonLdScript([organizationSchema(), websiteSchema()]).children,
  speculationRules: STATIC_DOCUMENT_SPECULATION_RULES,
  viewTransitionCss: STATIC_DOCUMENT_VIEW_TRANSITION_CSS,
  cardVersion: OG_CARD_VERSION,
  csp: {
    enforced: FRAME_ANCESTORS,
    // These pages run three inline scripts, the same bytes on every request, so each is named by its hash. With no
    // nonce the whole document is the same on every request too, and is drawn once.
    reportOnly: buildCspPolicy({ hashes: [rulesHash] }),
    reportingEndpoints: REPORTING_ENDPOINTS,
  },
  catalogs: catalogs(),
};

const file = join(output, 'server/web-rs.json');
writeFileSync(file, JSON.stringify(bridge));
console.log(`[web-rs] wrote ${file}: ${Object.keys(bridge.css).length} routes`);
