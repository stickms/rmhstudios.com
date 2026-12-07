import { createFileRoute } from '@tanstack/react-router';
import fontsCss from '@/app/fonts/deeplink-bibliography.css?url';
import stixLatin from '@/app/fonts/vendor/@fontsource-variable/stix-two-text/files/stix-two-text-latin-wght-normal.woff2?url';
import { BibliographyPage } from '@/components/deeplink/pages/BibliographyPage';
import bibliographyCss from '@/components/deeplink/styles/bibliography.css?url';
import { PAGE_HEADS, deeplinkTitle } from '@/lib/deeplink/site';
import { preloadFont } from '@/lib/fonts/self-hosted';
import { buildCanonical, buildMeta, ogCardPath } from '@/lib/seo';

const PATH = '/deeplink/bibliography';

// A journal reference list in STIX Two Text, linked here so no other page loads it.
export const Route = createFileRoute('/deeplink/bibliography')({
  head: () => ({
    meta: buildMeta({
      title: deeplinkTitle(PAGE_HEADS.bibliography.title),
      description: PAGE_HEADS.bibliography.description,
      path: PATH,
      image: ogCardPath('section', 'deeplink'),
    }),
    links: [buildCanonical(PATH), { rel: 'stylesheet', href: fontsCss }, preloadFont(stixLatin), { rel: 'stylesheet', href: bibliographyCss }],
  }),
  component: BibliographyPage,
});
