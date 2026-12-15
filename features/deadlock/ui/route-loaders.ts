/**
 * The four /deadlock route modules' loaders and the stack card's alt text, written once. Every route module sits in the
 * entry every page of the site downloads (check-bundle-budget), and each `import()` there carries its own preload list,
 * so the routes share these instead of repeating them. The loaders' code is fetched on demand (`./load`).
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

/** The stack card (`/api/og/section/deadlock`), shared by both stack pages. */
export const STACK_CARD_ALT = 'The RMH Stack card: the day’s or week’s leader and the stack’s win rate, KDA and souls.';
