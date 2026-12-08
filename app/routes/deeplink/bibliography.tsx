import { createFileRoute } from '@tanstack/react-router';
import { BibliographyPage } from '@/components/deeplink/pages/BibliographyPage';
import bibliographyCss from '@/components/deeplink/styles/bibliography.css?url';
import { PAGE_HEADS, deeplinkTitle } from '@/lib/deeplink/site';
import { buildCanonical, buildMeta, ogCardPath } from '@/lib/seo';

const PATH = '/deeplink/bibliography';

// A shelf list printed on the lapis, in the thread's faces.
export const Route = createFileRoute('/deeplink/bibliography')({
  head: () => ({
    meta: buildMeta({
      title: deeplinkTitle(PAGE_HEADS.bibliography.title),
      description: PAGE_HEADS.bibliography.description,
      path: PATH,
      image: ogCardPath('section', 'deeplink'),
    }),
    links: [buildCanonical(PATH), { rel: 'stylesheet', href: bibliographyCss }],
  }),
  component: BibliographyPage,
});
