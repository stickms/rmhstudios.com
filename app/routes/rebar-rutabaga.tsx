import { createFileRoute } from '@tanstack/react-router';
import RebarLayout from '@/components/rebar-rutabaga/Layout';
import { RebarErrorPage, RebarNotFoundPage } from '@/components/rebar-rutabaga/StatusPage';
import vfxCss from '@/components/venture-fx/venture-fx.css?url';
import rebarCss from '@/components/rebar-rutabaga/rebar-rutabaga.css?url';
// Alegreya and UnifrakturMaguntia are self-hosted (app/fonts/rebar-rutabaga.css); Alegreya's Latin file is preloaded.
import fontsCss from '@/app/fonts/rebar-rutabaga.css?url';
import alegreyaLatin from '@/app/fonts/vendor/@fontsource-variable/alegreya/files/alegreya-latin-wght-normal.woff2?url';
import { preloadFont } from '@/lib/fonts/self-hosted';

// The banquet site: its own shell, stylesheet and faces, dark only (it ignores
// the main site's Day and Night editions and writes no `theme-color`). One
// stylesheet carries every page, so in-site navigation never waits for a sheet.
export const Route = createFileRoute('/rebar-rutabaga')({
  head: () => ({
    // Every page sets its own; this is what the error and not-found pages show.
    meta: [{ title: 'Rebar & Rutabaga' }],
    links: [{ rel: 'stylesheet', href: fontsCss }, preloadFont(alegreyaLatin), { rel: 'stylesheet', href: vfxCss }, { rel: 'stylesheet', href: rebarCss }],
  }),
  component: RebarLayout,
  // A failed load or an unknown address stays inside the restaurant.
  errorComponent: ({ error, reset }) => (
    <RebarLayout>
      <RebarErrorPage error={error} reset={reset} />
    </RebarLayout>
  ),
  notFoundComponent: () => (
    <RebarLayout>
      <RebarNotFoundPage />
    </RebarLayout>
  ),
});
