import { createFileRoute } from '@tanstack/react-router';
import { ClinicPage } from '@/components/deeplink/clinic/ClinicPage';
import clinicCss from '@/components/deeplink/styles/clinic.css?url';
// The clinic walk sets Geist (every word) and Geist Mono (eyebrows, readout, rail), self-hosted (app/fonts/deeplink-clinic.css)
// with `font-display: swap` over metric-matched local fallbacks; both Latin files are preloaded.
import clinicFontsCss from '@/app/fonts/deeplink-clinic.css?url';
import geistLatin from '@/app/fonts/vendor/@fontsource-variable/geist/files/geist-latin-wght-normal.woff2?url';
import geistMonoLatin from '@/app/fonts/vendor/@fontsource-variable/geist-mono/files/geist-mono-latin-wght-normal.woff2?url';
import { preloadFont } from '@/lib/fonts/self-hosted';
import { buildCanonical, buildMeta, ogCardPath } from '@/lib/seo';

const PATH = '/deeplink/clinic';

// A preview: not linked from anywhere, not in the sitemap (lib/verticals.ts), and noindex.
export const Route = createFileRoute('/deeplink/clinic')({
  head: () => ({
    meta: [
      ...buildMeta({
        title: 'The clinic walk — RMH Deeplink',
        description: 'Walk through a bright clinic, room by room, from the lobby to recovery, and read how RMH Deeplink works.',
        path: PATH,
        image: ogCardPath('section', 'deeplink'),
      }),
      { name: 'robots', content: 'noindex, follow' },
    ],
    links: [
      buildCanonical(PATH),
      { rel: 'stylesheet', href: clinicFontsCss },
      preloadFont(geistLatin),
      preloadFont(geistMonoLatin),
      { rel: 'stylesheet', href: clinicCss },
    ],
  }),
  component: ClinicPage,
});
