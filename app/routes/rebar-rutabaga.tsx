import { createFileRoute } from '@tanstack/react-router';
import RebarLayout from '@/components/rebar-rutabaga/Layout';
import { RebarErrorPage, RebarNotFoundPage } from '@/components/rebar-rutabaga/StatusPage';
import vfxCss from '@/components/venture-fx/venture-fx.css?url';
import rebarCss from '@/components/rebar-rutabaga/rebar-rutabaga.css?url';
import chromeCss from '@/components/rebar-rutabaga/rr-chrome.css?url';
// Alegreya, Besley and UnifrakturMaguntia are self-hosted (app/fonts/rebar-rutabaga.css); the Latin files of Alegreya and
// Besley (the display face of every page, a weight per page) are preloaded.
import fontsCss from '@/app/fonts/rebar-rutabaga.css?url';
import besleyLatin from '@/app/fonts/vendor/@fontsource-variable/besley/files/besley-latin-wght-normal.woff2?url';
import alegreyaLatin from '@/app/fonts/vendor/@fontsource-variable/alegreya/files/alegreya-latin-wght-normal.woff2?url';
import { preloadFont } from '@/lib/fonts/self-hosted';

// The banquet site: its own shell and faces (it ignores the main site's Day and Night editions and writes no
// `theme-color`). The shell carries the site tokens, the chrome sheet and both site faces; a page links only its own sheet.
export const Route = createFileRoute('/rebar-rutabaga')({
  head: () => ({
    // Every page sets its own; this is what the error and not-found pages show.
    meta: [{ title: 'Rebar & Rutabaga' }],
    links: [{ rel: 'stylesheet', href: fontsCss }, preloadFont(alegreyaLatin), preloadFont(besleyLatin), { rel: 'stylesheet', href: vfxCss }, { rel: 'stylesheet', href: rebarCss }, { rel: 'stylesheet', href: chromeCss }],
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
