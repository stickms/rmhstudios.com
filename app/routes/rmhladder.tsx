import { createFileRoute } from '@tanstack/react-router';
import { createServerFn } from '@tanstack/react-start';
import { LadderLayout } from '@/components/rmhladder/site/Layout';
import { LadderErrorPage, LadderNotFoundPage } from '@/components/rmhladder/site/StatusPage';
// The shared effects kit's own layout sheet (components/venture-fx/README.md); the ladder styles what it draws.
import vfxCss from '@/components/venture-fx/venture-fx.css?url';
import rmhladderCss from '@/components/rmhladder/rmhladder.css?url';
// Cinzel, Source Serif 4 and IBM Plex Sans are self-hosted (app/fonts/rmhladder.css); the two Latin files the
// first screen is set in are preloaded. See lib/fonts/self-hosted.ts.
import fontsCss from '@/app/fonts/rmhladder.css?url';
import cinzelLatin from '@/app/fonts/vendor/@fontsource-variable/cinzel/files/cinzel-latin-wght-normal.woff2?url';
import serifLatin from '@/app/fonts/vendor/@fontsource-variable/source-serif-4/files/source-serif-4-latin-wght-normal.woff2?url';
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

// RMH Ladder is its own site: a top-level layout with its own stylesheet, fonts, header, footer and status pages
// (the Carceri / Scala Regia scheme). It ignores the main site's Day and Night editions and writes no theme-color.
// One stylesheet carries every page, so in-site navigation never waits for a sheet.
export const Route = createFileRoute('/rmhladder')({
  loader: () => getLadderViewer(),
  head: () => ({
    // Every page sets its own; this is what the error and not-found pages show.
    meta: [{ title: 'RMH Ladder' }],
    links: [
      { rel: 'stylesheet', href: fontsCss },
      preloadFont(cinzelLatin),
      preloadFont(serifLatin),
      { rel: 'stylesheet', href: vfxCss },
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
