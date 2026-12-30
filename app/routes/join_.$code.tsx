/**
 * /join/$code: an invite to a world that players host in turn (docs/hosted-worlds.md). Whoever has the link sees whose
 * world it is. Signed in, and with its password where it has one, they add it to their worlds and find it in the game.
 * No address is on this page or in anything it asks for: only the game gets one, when it joins.
 */
import { createFileRoute } from '@tanstack/react-router';
import { createServerFn } from '@tanstack/react-start';
import { getRequest } from '@tanstack/react-start/server';
import { WorldInvitePage } from '@/components/worlds/WorldInvitePage';
import { getRequestSession } from '@/lib/auth-session.server';
import { stringParams } from '@/lib/route/server-fn-input';
import { noindexHead } from '@/lib/seo';
import { previewWorldForRequest, type WorldPreview } from '@/lib/worlds/preview.server';

const fetchWorld = createServerFn({ method: 'GET' })
  .validator(stringParams('code'))
  .handler(async ({ data }): Promise<WorldPreview> => {
    const session = await getRequestSession();
    return previewWorldForRequest(getRequest(), data.code, session?.user?.id ?? null);
  });

export const Route = createFileRoute('/join_/$code')({
  loader: ({ params }) => fetchWorld({ data: { code: params.code } }),
  head: ({ loaderData }) => {
    const world = loaderData?.world;
    const { meta } = world
      ? noindexHead(
          `Join ${world.name}`,
          `${world.owner.name} invites you to the world ${world.name} in Industrial Messiah. Add it to your worlds, then play.`,
        )
      : noindexHead('World invite', 'An invite to a world in Industrial Messiah that is no longer there.');
    // The link is the key to the world, so it goes to no other site.
    return { meta: [...meta, { name: 'referrer', content: 'no-referrer' }] };
  },
  component: InviteRoute,
});

function InviteRoute() {
  return <WorldInvitePage code={Route.useParams().code} preview={Route.useLoaderData()} />;
}
