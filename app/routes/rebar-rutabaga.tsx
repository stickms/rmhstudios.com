import { createFileRoute } from '@tanstack/react-router';
import RebarLayout from '@/components/rebar-rutabaga/Layout';
import { RebarErrorPage, RebarNotFoundPage } from '@/components/rebar-rutabaga/StatusPage';
import vfxCss from '@/components/venture-fx/venture-fx.css?url';
import rebarCss from '@/components/rebar-rutabaga/rebar-rutabaga.css?url';
import chromeCss from '@/components/rebar-rutabaga/rr-chrome.css?url';
// The error and not-found pages render inside this route, so their sheet is linked here (about 9 KB compressed).
import statusCss from '@/components/rebar-rutabaga/pages/rr-status.css?url';
// The shell's faces are self-hosted (app/fonts/rebar-rutabaga.css): Alegreya for reading, Besley, UnifrakturMaguntia
// for the ampersand, Bagel Fat One for the chrome's shouting lines (preloaded: the nav is on every first screen), and
// the status page's Bungee Spice, Rubik Puddles and Rubik Maze (not preloaded: only a lost guest needs them).
import fontsCss from '@/app/fonts/rebar-rutabaga.css?url';
import besleyLatin from '@/app/fonts/vendor/@fontsource-variable/besley/files/besley-latin-wght-normal.woff2?url';
import alegreyaLatin from '@/app/fonts/vendor/@fontsource-variable/alegreya/files/alegreya-latin-wght-normal.woff2?url';
import bagelLatin from '@/app/fonts/vendor/@fontsource/bagel-fat-one/files/bagel-fat-one-latin-400-normal.woff2?url';
import { preloadFont } from '@/lib/fonts/self-hosted';

// The banquet site: its own shell and faces (it ignores the main site's Day and Night editions and writes no
// `theme-color`). The shell carries the site tokens, the chrome sheet, the status sheet and the shell faces; a page
// links only its own sheet and faces.
export const Route = createFileRoute('/rebar-rutabaga')({
  head: () => ({
    // Every page sets its own; this is what the error and not-found pages show.
    meta: [{ title: 'Rebar & Rutabaga' }],
    links: [
      { rel: 'stylesheet', href: fontsCss },
      preloadFont(alegreyaLatin),
      preloadFont(besleyLatin),
      preloadFont(bagelLatin),
      { rel: 'stylesheet', href: vfxCss },
      { rel: 'stylesheet', href: rebarCss },
      { rel: 'stylesheet', href: chromeCss },
      { rel: 'stylesheet', href: statusCss },
    ],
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
