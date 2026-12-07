import { createFileRoute } from '@tanstack/react-router';
import fontsCss from '@/app/fonts/deeplink-charter.css?url';
import bellefairLatin from '@/app/fonts/vendor/@fontsource/bellefair/files/bellefair-latin-400-normal.woff2?url';
import { CharterPage } from '@/components/deeplink/pages/CharterPage';
import charterCss from '@/components/deeplink/styles/charter.css?url';
import { PAGE_HEADS, deeplinkTitle } from '@/lib/deeplink/site';
import { preloadFont } from '@/lib/fonts/self-hosted';
import { buildCanonical, buildMeta, ogCardPath } from '@/lib/seo';

const PATH = '/deeplink/charter';

// An oxblood broadside in Bellefair capitals, linked here so no other page loads it.
export const Route = createFileRoute('/deeplink/charter')({
  head: () => ({
    meta: buildMeta({
      title: deeplinkTitle(PAGE_HEADS.charter.title),
      description: PAGE_HEADS.charter.description,
      path: PATH,
      image: ogCardPath('section', 'deeplink'),
    }),
    links: [buildCanonical(PATH), { rel: 'stylesheet', href: fontsCss }, preloadFont(bellefairLatin), { rel: 'stylesheet', href: charterCss }],
  }),
  component: CharterPage,
});
