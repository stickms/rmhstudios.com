import { createFileRoute } from '@tanstack/react-router';
import { definePage } from '@/lib/route/define-page';
import { STACK_CARD_ALT, memberBuildLoader } from '@features/deadlock/ui/route-loaders';
import { BuildView } from '@features/deadlock/ui/BuildView';

type BuildData = { name: string; hero: string; ownerName: string; shared: boolean } | undefined;
type BuildParams = { slug: string };

const page = definePage<BuildData, BuildParams>({
  path: ({ params }) => `/deadlock/b/${params.slug}`,
  imageAlt: STACK_CARD_ALT,
  title: ({ loaderData }) => `${loaderData ? `${loaderData.name}, ${loaderData.hero}` : 'Member build'} | RMH Deadlock`,
  description: ({ loaderData }) =>
    loaderData
      ? `A ${loaderData.hero} build by ${loaderData.ownerName}: items phase by phase and the ability order.`
      : 'A Deadlock build made by a member: items phase by phase and the ability order.',
});

export const Route = createFileRoute('/deadlock/b/$slug')({
  loader: memberBuildLoader,
  // Only a public build is for search engines; an unlisted one is shared by link.
  head: (ctx) => {
    const head = page(ctx);
    if (ctx.loaderData?.shared) return head;
    return { ...head, meta: [...(head.meta ?? []), { name: 'robots', content: 'noindex' }] };
  },
  component: function BuildRoute() {
    const { slug } = Route.useParams();
    return <BuildView key={slug} slug={slug} />;
  },
});
