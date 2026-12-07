import { createFileRoute } from '@tanstack/react-router';
import fontsCss from '@/app/fonts/deeplink-ethics.css?url';
import publicSansLatin from '@/app/fonts/vendor/@fontsource-variable/public-sans/files/public-sans-latin-wght-normal.woff2?url';
import { EthicsPage } from '@/components/deeplink/pages/EthicsPage';
import ethicsCss from '@/components/deeplink/styles/ethics.css?url';
import refsCss from '@/components/deeplink/styles/refs.css?url';
import { PAGE_HEADS, deeplinkTitle } from '@/lib/deeplink/site';
import { preloadFont } from '@/lib/fonts/self-hosted';
import { buildCanonical, buildMeta, ogCardPath } from '@/lib/seo';

const PATH = '/deeplink/ethics';

// A government form in Public Sans, linked here so no other page loads it.
export const Route = createFileRoute('/deeplink/ethics')({
  head: () => ({
    meta: buildMeta({
      title: deeplinkTitle(PAGE_HEADS.ethics.title),
      description: PAGE_HEADS.ethics.description,
      path: PATH,
      image: ogCardPath('section', 'deeplink'),
    }),
    links: [buildCanonical(PATH), { rel: 'stylesheet', href: fontsCss }, preloadFont(publicSansLatin), { rel: 'stylesheet', href: refsCss }, { rel: 'stylesheet', href: ethicsCss }],
  }),
  component: EthicsPage,
});
