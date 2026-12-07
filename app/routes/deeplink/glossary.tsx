import { createFileRoute } from '@tanstack/react-router';
import glossaryCss from '@/components/deeplink/styles/glossary.css?url';
import { GlossaryPage } from '@/components/deeplink/pages/GlossaryPage';
import fontsCss from '@/app/fonts/deeplink-glossary.css?url';
import brygadaLatin from '@/app/fonts/vendor/@fontsource-variable/brygada-1918/files/brygada-1918-latin-wght-normal.woff2?url';
import { preloadFont } from '@/lib/fonts/self-hosted';
import { PAGE_HEADS, deeplinkTitle } from '@/lib/deeplink/site';
import { buildCanonical, buildMeta, ogCardPath } from '@/lib/seo';

const PATH = '/deeplink/glossary';

// A printed dictionary: Brygada 1918 for the headwords, linked here so no other page loads it.
export const Route = createFileRoute('/deeplink/glossary')({
  head: () => ({
    meta: buildMeta({
      title: deeplinkTitle(PAGE_HEADS.glossary.title),
      description: PAGE_HEADS.glossary.description,
      path: PATH,
      image: ogCardPath('section', 'deeplink'),
    }),
    links: [buildCanonical(PATH), { rel: 'stylesheet', href: fontsCss }, preloadFont(brygadaLatin), { rel: 'stylesheet', href: glossaryCss }],
  }),
  component: GlossaryPage,
});
