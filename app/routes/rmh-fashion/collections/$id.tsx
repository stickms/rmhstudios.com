import { createFileRoute, notFound } from '@tanstack/react-router';
import CollectionPage from '@/components/rmhfashion/site/CollectionPage';
import { isCollectionId } from '@/lib/fashion/collection-ids';
import albumCss from '@/components/rmhfashion/site/fashion-album.css?url';
import { buildCanonical, buildMeta, ogCardPath } from '@/lib/seo';

// The head reads its English names from here, not from components/rmhfashion/site/copy.ts: what a route touches
// outside its component lands in the entry bundle every page loads. The page itself is translated.
const NAMES = {
  'galerie-des-glaces': 'Galerie des Glaces',
  'petit-trianon': 'Petit Trianon',
  'fetes-de-nuit': 'Fêtes de nuit',
  orangerie: 'Orangerie',
} as const;

export const Route = createFileRoute('/rmh-fashion/collections/$id')({
  beforeLoad: ({ params }) => {
    if (!isCollectionId(params.id)) throw notFound();
  },
  head: ({ params }) => {
    if (!isCollectionId(params.id)) return {};
    const path = `/rmh-fashion/collections/${params.id}`;
    return {
      meta: buildMeta({
        title: `${NAMES[params.id]} — RMH Fashion`,
        description: `${NAMES[params.id]}: four looks from RMH Fashion, each dressable on a 3D figure.`,
        path,
        image: ogCardPath('section', 'fashion'),
      }),
      links: [buildCanonical(path), { rel: 'stylesheet', href: albumCss }],
    };
  },
  component: Collection,
});

function Collection() {
  const { id } = Route.useParams();
  return isCollectionId(id) ? <CollectionPage key={id} id={id} /> : null;
}
