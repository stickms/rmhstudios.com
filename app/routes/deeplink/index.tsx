import { createFileRoute } from '@tanstack/react-router';
import fontsCss from '@/app/fonts/deeplink-index.css?url';
import dmSerifItalic from '@/app/fonts/vendor/@fontsource/dm-serif-display/files/dm-serif-display-latin-400-italic.woff2?url';
import dmSerifLatin from '@/app/fonts/vendor/@fontsource/dm-serif-display/files/dm-serif-display-latin-400-normal.woff2?url';
import HomePage from '@/components/deeplink/pages/HomePage';
import indexCss from '@/components/deeplink/styles/index.css?url';
import { HOME_HEAD } from '@/lib/deeplink/site';
import { preloadFont } from '@/lib/fonts/self-hosted';
import { buildCanonical, buildMeta } from '@/lib/seo';

const PATH = '/deeplink';

// The poster headline is DM Serif Display, roman and italic, linked (and the first screen's files preloaded) here so no
// other page loads it.
export const Route = createFileRoute('/deeplink/')({
  head: () => ({
    meta: buildMeta({ title: HOME_HEAD.title, description: HOME_HEAD.description, path: PATH }),
    links: [
      buildCanonical(PATH),
      { rel: 'stylesheet', href: fontsCss },
      preloadFont(dmSerifLatin),
      preloadFont(dmSerifItalic),
      { rel: 'stylesheet', href: indexCss },
    ],
  }),
  component: HomePage,
});
