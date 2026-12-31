/**
 * /join/$code: an invite to a world that players host in turn (docs/hosted-worlds.md), whichever game it is of. Whoever
 * has the link sees whose world it is. Signed in, and with its password where it has one, they add it to their worlds and find it in the game.
 * No address is on this page or in anything it asks for.
 */
import { createFileRoute } from '@tanstack/react-router';
import { createServerFn } from '@tanstack/react-start';
import { getRequest } from '@tanstack/react-start/server';
import { WorldInvitePage } from '@/components/worlds/WorldInvitePage';
import { getRequestSession } from '@/lib/auth-session.server';
import { stringParams } from '@/lib/route/server-fn-input';
import { buildMeta, noindexHead, ogCardPath } from '@/lib/seo';
import { WORLD_GAMES } from '@/lib/worlds/games';
import { previewWorldForRequest, type WorldPreview } from '@/lib/worlds/preview.server';

const fetchWorld = createServerFn({ method: 'GET' })
  .validator(stringParams('code'))
  .handler(async ({ data }): Promise<WorldPreview> => {
    const session = await getRequestSession();
    return previewWorldForRequest(getRequest(), data.code, session?.user?.id ?? null);
  });

export const Route = createFileRoute('/join_/$code')({
  loader: ({ params }) => fetchWorld({ data: { code: params.code } }),
  head: ({ params, loaderData }) => {
    const world = loaderData?.world;
    const game = world && WORLD_GAMES[world.game].name;
    const meta = game
      ? [
          ...buildMeta({
            title: `Join ${world.name} in ${game} | RMH Studios`,
            description: `${world.owner.name} invites you to play ${game}. Add ${world.name} to your worlds, then find it in the game.`,
            path: `/join/${params.code}`,
            image: ogCardPath('world', params.code),
            imageAlt: `${game}: an invite to ${world.name}, the world of ${world.owner.name}.`,
          }),
          { name: 'robots', content: 'noindex, follow' },
        ]
      : noindexHead('World invite', 'An invite to a world in a game, but that world is no longer there.').meta;
    // The link is the key to the world, so it goes to no other site.
    return { meta: [...meta, { name: 'referrer', content: 'no-referrer' }] };
  },
  component: InviteRoute,
});

function InviteRoute() {
  return <WorldInvitePage code={Route.useParams().code} preview={Route.useLoaderData()} />;
}
