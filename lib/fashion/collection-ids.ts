/**
 * The four collection slugs: the allow-list for `/rmh-fashion/collections/$id` and the list the sitemap reads.
 *
 * Kept apart from `collections.ts` on purpose. A route's `beforeLoad` and `head()` sit in the entry bundle every page
 * of the site loads (`app/routeTree.gen.ts` imports every route module statically, and only route COMPONENTS are
 * split out), and `collections.ts` reaches the whole wardrobe (garments, figure). The route reads only these slugs.
 */
export type CollectionId = 'galerie-des-glaces' | 'petit-trianon' | 'fetes-de-nuit' | 'orangerie';

export const COLLECTION_IDS: readonly CollectionId[] = [
  'galerie-des-glaces',
  'petit-trianon',
  'fetes-de-nuit',
  'orangerie',
];

export function isCollectionId(value: string): value is CollectionId {
  return (COLLECTION_IDS as readonly string[]).includes(value);
}
