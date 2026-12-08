import { createFileRoute } from '@tanstack/react-router';
import heroFontsCss from '@/app/fonts/deeplink-hero.css?url';
import canonItalic from '@/app/fonts/vendor/@fontsource/im-fell-french-canon/files/im-fell-french-canon-latin-400-italic.woff2?url';
import canonRoman from '@/app/fonts/vendor/@fontsource/im-fell-french-canon/files/im-fell-french-canon-latin-400-normal.woff2?url';
import HomePage from '@/components/deeplink/pages/HomePage';
import indexCss from '@/components/deeplink/styles/index.css?url';
import { HOME_HEAD } from '@/lib/deeplink/site';
import { preloadFont } from '@/lib/fonts/self-hosted';
import { buildCanonical, buildMeta } from '@/lib/seo';

const PATH = '/deeplink';

// The hero is IM Fell French Canon in foil, roman and italic, linked (with the gold-leaf picture) here so no other page
// loads it.
export const Route = createFileRoute('/deeplink/')({
  head: () => ({
    meta: buildMeta({ title: HOME_HEAD.title, description: HOME_HEAD.description, path: PATH }),
    links: [
      buildCanonical(PATH),
      { rel: 'stylesheet', href: heroFontsCss },
      preloadFont(canonRoman),
      preloadFont(canonItalic),
      { rel: 'preload', as: 'image', href: '/deeplink/gilt-foil.webp', type: 'image/webp' },
      { rel: 'stylesheet', href: indexCss },
    ],
  }),
  component: HomePage,
});
