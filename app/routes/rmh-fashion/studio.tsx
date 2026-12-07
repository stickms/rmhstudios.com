import { createFileRoute } from '@tanstack/react-router';
import StudioPage from '@/components/rmhfashion/site/StudioPage';
import studioCss from '@/components/rmhfashion/site/fashion-studio.css?url';
// Lustria (the look names and the hanger rail) loads on this route only; its Latin file is preloaded.
import fontsCss from '@/app/fonts/rmh-fashion-studio.css?url';
import lustriaLatin from '@/app/fonts/vendor/@fontsource/lustria/files/lustria-latin-400-normal.woff2?url';
import { preloadFont } from '@/lib/fonts/self-hosted';
import { buildCanonical, buildMeta } from '@/lib/seo';

const PATH = '/rmh-fashion/studio';

export const Route = createFileRoute('/rmh-fashion/studio')({
  // `?look=<id>` opens the studio in a collection look; the page ignores an unknown id.
  validateSearch: (search: Record<string, unknown>): { look?: string } =>
    typeof search.look === 'string' && /^[a-z0-9-]{1,40}$/.test(search.look) ? { look: search.look } : {},
  head: () => ({
    meta: buildMeta({
      title: 'Studio — RMH Fashion',
      description:
        'The fitting room: a 3D figure you design, the whole wardrobe and every dye. Turn it, dress it, poke it.',
      path: PATH,
    }),
    links: [
      buildCanonical(PATH),
      { rel: 'stylesheet', href: fontsCss },
      preloadFont(lustriaLatin),
      { rel: 'stylesheet', href: studioCss },
    ],
  }),
  component: Studio,
});

function Studio() {
  const { look } = Route.useSearch();
  return <StudioPage look={look} />;
}
