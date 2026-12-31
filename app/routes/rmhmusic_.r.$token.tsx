/**
 * A shared RMH Music result — `/rmhmusic/r/$token` (Phase 6, plan 1.4).
 *
 * PUBLIC: the trailing underscore un-nests it from the auth-gated `/rmhmusic` layout
 * (`rmhmusic.tsx` redirects a signed-out visitor to sign in), as `c.$slug_.invite.$code.tsx` does,
 * so a signed-out viewer and an unfurl bot get the page. It carries the app's theme and paper
 * itself (no animated backdrop). A capability link: `noindex, nofollow`, never in the sitemap,
 * but not disallowed in robots.txt, so Twitterbot and LinkedInBot can read it and its card. Its
 * head is `lib/rmhmusic/social/share-head.ts`, which the Rust server's page has too.
 * `lib/rmhmusic/learn/social/share-route.test.ts` holds all of that.
 */
import { createFileRoute } from '@tanstack/react-router';
import { sharedResultHead } from '@/lib/rmhmusic/social/share-head';
import { prefetchRouteQuery } from '@/lib/route/route-query';
import { preloadFont } from '@/lib/fonts/self-hosted';
import { musicSharedResultQuery } from '@/lib/rmhmusic/social/social.queries';
import type { SharedResultView } from '@/lib/rmhmusic/social/share.contract';
import { RmhMusicStyles } from '@/components/rmhmusic/RmhMusicStyles';
import { useRmhMusicModeRoot } from '@/components/rmhmusic/useRmhMusicMode';
import { GameErrorBoundary } from '@/components/shared/GameErrorBoundary';
import { SharedResultPage } from '@/components/rmhmusic/learn/social/SharedResultPage';
// The headings' face (rmhmusic.css), preloaded as the app's layout does.
import fellFont from '@/components/shared/game-fonts/IMFellEnglish/IMFellEnglish-Regular.woff2?url';

export const Route = createFileRoute('/rmhmusic_/r/$token')({
  loader: async ({ context, params }) => {
    const query = musicSharedResultQuery(params.token);
    await prefetchRouteQuery(context.queryClient, query);
    // The head needs the result on the server; the page reads the same cached query.
    const view: SharedResultView | null = context.queryClient.getQueryData(query.queryKey) ?? null;
    return {
      view,
    };
  },
  head: ({ params, loaderData }) => ({
    meta: sharedResultHead(params.token, loaderData?.view),
    links: [preloadFont(fellFont)],
  }),
  component: SharedResultRoute,
});

function SharedResultRoute() {
  const { token } = Route.useParams();
  useRmhMusicModeRoot();
  return (
    <div className="app-theme rmhmusic-theme">
      <RmhMusicStyles />
      <GameErrorBoundary gameName="RMH Music">
        <SharedResultPage token={token} />
      </GameErrorBoundary>
    </div>
  );
}
