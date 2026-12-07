import { createFileRoute } from '@tanstack/react-router';
import ContactPage from '@/components/rmhtech/pages/ContactPage';
import { buildCanonical, buildMeta } from '@/lib/seo';
import { preloadFont } from '@/lib/fonts/self-hosted';
import fontsCss from '@/app/fonts/ai-contact.css?url';
import font0 from '@/app/fonts/vendor/@fontsource/xanh-mono/files/xanh-mono-latin-400-normal.woff2?url';
import font1 from '@/app/fonts/vendor/@fontsource/xanh-mono/files/xanh-mono-latin-400-italic.woff2?url';

const PATH = '/adaptive-intelligence/contact';
const TITLE = 'Request access — Adaptive Intelligence';
const DESC = 'Request early access to the Emulator, or write to the team.';

export const Route = createFileRoute('/adaptive-intelligence/contact')({
  head: () => ({
    meta: buildMeta({ title: TITLE, description: DESC, path: PATH, image: '/brand/adaptive-intelligence-og.png' }),
    links: [buildCanonical(PATH), { rel: 'stylesheet', href: fontsCss }, preloadFont(font0), preloadFont(font1)],
  }),
  component: ContactPage,
});
