import { createFileRoute } from '@tanstack/react-router';
import glossaryCss from '@/components/deeplink/styles/glossary.css?url';
import { GlossaryPage } from '@/components/deeplink/pages/GlossaryPage';
import { PAGE_HEADS, deeplinkTitle } from '@/lib/deeplink/site';
import { buildCanonical, buildMeta, ogCardPath } from '@/lib/seo';

const PATH = '/deeplink/glossary';

// A thumb-tabbed lexicon on the lapis thread; its sheet is linked here so no other page loads it.
export const Route = createFileRoute('/deeplink/glossary')({
  head: () => ({
    meta: buildMeta({
      title: deeplinkTitle(PAGE_HEADS.glossary.title),
      description: PAGE_HEADS.glossary.description,
      path: PATH,
      image: ogCardPath('section', 'deeplink'),
    }),
    links: [buildCanonical(PATH), { rel: 'stylesheet', href: glossaryCss }],
  }),
  component: GlossaryPage,
});
