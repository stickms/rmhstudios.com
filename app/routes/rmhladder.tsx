import { createFileRoute } from '@tanstack/react-router';
import { createServerFn } from '@tanstack/react-start';
import { LadderLayout } from '@/components/rmhladder/site/Layout';
import { LadderErrorPage, LadderNotFoundPage } from '@/components/rmhladder/site/StatusPage';
import rmhladderCss from '@/components/rmhladder/rmhladder.css?url';
// IBM Plex Sans, IBM Plex Sans Condensed, Source Serif 4 and Cinzel (for the app pages not yet redesigned) are
// self-hosted (app/fonts/rmhladder.css); the two Latin files the chrome is set in are preloaded. Each front page links
// its own display face from its route. See lib/fonts/self-hosted.ts.
import fontsCss from '@/app/fonts/rmhladder.css?url';
import plexLatin from '@/app/fonts/vendor/@fontsource-variable/ibm-plex-sans/files/ibm-plex-sans-latin-wght-normal.woff2?url';
import condensedLatin from '@/app/fonts/vendor/@fontsource/ibm-plex-sans-condensed/files/ibm-plex-sans-condensed-latin-700-normal.woff2?url';
import { preloadFont } from '@/lib/fonts/self-hosted';
import { getRequestSession } from '@/lib/auth-session.server';

const getLadderViewer = createServerFn({ method: 'GET' }).handler(async () => {
  const session = await getRequestSession();
  return {
    isAuthenticated: Boolean(session?.user),
    isAdmin: Boolean((session?.user as { isAdmin?: boolean } | undefined)?.isAdmin),
  };
});

const SIGNED_OUT = { isAuthenticated: false, isAdmin: false };

// RMH Ladder is its own site: a top-level layout with its own stylesheet, fonts, bar, footer and status pages (the
// rail mark and the dark bar). It ignores the main site's Day and Night editions and writes no theme-color. This
// sheet carries the chrome, the controls and the app pages; each redesigned page links its own sheet and face.
export const Route = createFileRoute('/rmhladder')({
  loader: () => getLadderViewer(),
  head: () => ({
    // Every page sets its own; this is what the error and not-found pages show.
    meta: [{ title: 'RMH Ladder' }],
    links: [
      { rel: 'stylesheet', href: fontsCss },
      preloadFont(plexLatin),
      preloadFont(condensedLatin),
      { rel: 'stylesheet', href: rmhladderCss },
    ],
  }),
  component: LadderRoute,
  // A failed load or an unknown address stays inside the ladder.
  errorComponent: ({ error, reset }) => (
    <LadderLayout viewer={SIGNED_OUT}>
      <LadderErrorPage error={error} reset={reset} />
    </LadderLayout>
  ),
  notFoundComponent: () => (
    <LadderLayout viewer={SIGNED_OUT}>
      <LadderNotFoundPage />
    </LadderLayout>
  ),
});

function LadderRoute() {
  const viewer = Route.useLoaderData();
  return <LadderLayout viewer={viewer} />;
}
