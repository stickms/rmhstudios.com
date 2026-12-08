import { createFileRoute } from '@tanstack/react-router';
import { CharterPage } from '@/components/deeplink/pages/CharterPage';
import charterCss from '@/components/deeplink/styles/charter.css?url';
import { PAGE_HEADS, deeplinkTitle } from '@/lib/deeplink/site';
import { buildCanonical, buildMeta, ogCardPath } from '@/lib/seo';

const PATH = '/deeplink/charter';

// An illuminated leaf on the lapis: vellum, a found vine, foil numerals.
export const Route = createFileRoute('/deeplink/charter')({
  head: () => ({
    meta: buildMeta({
      title: deeplinkTitle(PAGE_HEADS.charter.title),
      description: PAGE_HEADS.charter.description,
      path: PATH,
      image: ogCardPath('section', 'deeplink'),
    }),
    links: [buildCanonical(PATH), { rel: 'stylesheet', href: charterCss }],
  }),
  component: CharterPage,
});
