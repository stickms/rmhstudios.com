import { createFileRoute } from '@tanstack/react-router';
import { ClinicPage } from '@/components/deeplink/clinic/ClinicPage';
import clinicCss from '@/components/deeplink/styles/clinic.css?url';
import { HOME_HEAD } from '@/lib/deeplink/site';
import { buildCanonical, buildMeta, ogCardPath } from '@/lib/seo';

const PATH = '/deeplink';

// The front page is the clinic walk: eight rooms, one screen of scroll each, every room linking to the pages of the site.
// Its faces (Geist, Geist Mono) come with the microsite layout (app/routes/deeplink.tsx).
export const Route = createFileRoute('/deeplink/')({
  head: () => ({
    meta: buildMeta({ title: HOME_HEAD.title, description: HOME_HEAD.description, path: PATH, image: ogCardPath('section', 'deeplink') }),
    links: [buildCanonical(PATH), { rel: 'stylesheet', href: clinicCss }],
  }),
  component: ClinicPage,
});
