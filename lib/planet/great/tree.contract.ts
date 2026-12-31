/** Contract for what lies under each place on the great globe (docs/design/navigation.md). Client-safe: types only. */
import { endpoint } from '@/lib/contract/endpoint';

/** A small name on the tree: where it goes and its word, in the reader's language. */
export interface Leaf {
  href: string;
  word: string;
}
export interface GreatTree {
  /** By the place's id in `SIDEBAR_NAV`, the ones that matter most first: the tree has room for the first few. */
  places: Record<string, Leaf[]>;
  /** The toolbox, which has a limb of its own though no name in the column. */
  toolbox: Leaf;
  /** At the tree's foot: search, the account, settings, help. */
  roots: Leaf[];
}

/** `lang` is the page's own: an address can name another language than the reader's cookie does. */
export const getGreatTreeApi = endpoint<{
  query: { lang?: string };
  res: GreatTree;
}>()({
  method: 'GET',
  path: '/api/planet/tree',
});
