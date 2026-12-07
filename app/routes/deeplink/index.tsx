import { createFileRoute } from '@tanstack/react-router';
import HomePage from '@/components/deeplink/pages/HomePage';
import { HOME_HEAD } from '@/lib/deeplink/site';
import { buildCanonical, buildMeta } from '@/lib/seo';

const PATH = '/deeplink';

export const Route = createFileRoute('/deeplink/')({
  head: () => ({
    meta: buildMeta({ title: HOME_HEAD.title, description: HOME_HEAD.description, path: PATH }),
    links: [buildCanonical(PATH)],
  }),
  component: HomePage,
});
