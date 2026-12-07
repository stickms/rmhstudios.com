import { createFileRoute } from '@tanstack/react-router';
import { EthicsPage } from '@/components/deeplink/pages/EthicsPage';
import ethicsCss from '@/components/deeplink/styles/ethics.css?url';
import refsCss from '@/components/deeplink/styles/refs.css?url';
import { PAGE_HEADS, deeplinkTitle } from '@/lib/deeplink/site';
import { buildCanonical, buildMeta, ogCardPath } from '@/lib/seo';

const PATH = '/deeplink/ethics';

// Lapis scheme: the shared faces, no page-only font.
export const Route = createFileRoute('/deeplink/ethics')({
  head: () => ({
    meta: buildMeta({
      title: deeplinkTitle(PAGE_HEADS.ethics.title),
      description: PAGE_HEADS.ethics.description,
      path: PATH,
      image: ogCardPath('section', 'deeplink'),
    }),
    links: [buildCanonical(PATH), { rel: 'stylesheet', href: refsCss }, { rel: 'stylesheet', href: ethicsCss }],
  }),
  component: EthicsPage,
});
