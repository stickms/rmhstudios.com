/**
 * The /deadlock route modules' loaders, search parsers and the stack card's alt text, written once. Every route module
 * sits in the entry every page of the site downloads (check-bundle-budget), and each `import()` there carries its own
 * preload list, so the routes share these instead of repeating them. The loaders' code is fetched on demand (`./load`).
 */
import type { QueryClient } from '@tanstack/react-query';

type LoaderArgs = { context: { queryClient: QueryClient } };

/** The stack pages (`/deadlock`, `/deadlock/stack`): the overview and the picture list. */
export async function stackLoader({ context }: LoaderArgs): Promise<undefined> {
  const { loadStack } = await import('./load');
  await loadStack(context.queryClient);
  return undefined;
}

/** A player or match page: the picture list only. */
export async function assetsLoader({ context }: LoaderArgs): Promise<undefined> {
  const { loadAssets } = await import('./load');
  await loadAssets(context.queryClient);
  return undefined;
}

/**
 * The global pages' search (rank bracket, window, hero, sort, name, region, language, and on the builds tab whose
 * builds), kept as strings; each page reads its own.
 */
export type MetaSearch = Partial<
  Record<'rank' | 'window' | 'hero' | 'sort' | 'q' | 'region' | 'lang' | 'source', string>
>;

export function metaSearch(raw: Record<string, unknown>): MetaSearch {
  const out: MetaSearch = {};
  for (const k of ['rank', 'window', 'hero', 'sort', 'q', 'region', 'lang', 'source'] as const) {
    const v = raw[k];
    if ((typeof v === 'string' && v) || typeof v === 'number') out[k] = String(v).slice(0, 60);
  }
  return out;
}

/** A global page (heroes, items, builds, leaderboard, patches): the picture list, and its figures when quick. */
export async function metaLoader({ context, location }: LoaderArgs & { location: { pathname: string } }) {
  const { loadMeta } = await import('./load');
  await loadMeta(context.queryClient, location.pathname);
  return undefined;
}

/** A hero's page: also its name, for the title. */
export async function heroLoader({ context, params }: LoaderArgs & { params: { heroId: string } }) {
  const { loadHero } = await import('./load');
  return loadHero(context.queryClient, params.heroId);
}

/** A member build's page: the build's name and hero, for its title. */
export async function memberBuildLoader({ context, params }: LoaderArgs & { params: { slug: string } }) {
  const { loadMemberBuild } = await import('./load');
  return loadMemberBuild(context.queryClient, params.slug);
}

/** The build editor's search: the build being edited, or `draft=1` for a build handed over by the advisor. */
export interface EditorSearch {
  build?: string;
  draft?: string;
}

export function editorSearch(raw: Record<string, unknown>): EditorSearch {
  const out: EditorSearch = {};
  if (typeof raw.build === 'string' && /^[a-z0-9]{6,16}$/.test(raw.build)) out.build = raw.build;
  if (raw.draft === '1' || raw.draft === 1) out.draft = '1';
  return out;
}

/** The stack card (`/api/og/section/deadlock`), shared by every tracker page without a card of its own. */
export const STACK_CARD_ALT = 'The RMH Stack card: the day’s or week’s leader and the stack’s win rate, KDA and souls.';
