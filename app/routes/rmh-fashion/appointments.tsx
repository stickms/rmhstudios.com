import { createFileRoute } from '@tanstack/react-router';
import AppointmentsPage from '@/components/rmhfashion/site/AppointmentsPage';
import appointmentsCss from '@/components/rmhfashion/site/fashion-appointments.css?url';
// Urbanist (the salon cards, the hours table and the form) loads on this route only; its Latin file is preloaded.
import fontsCss from '@/app/fonts/rmh-fashion-appointments.css?url';
import urbanistLatin from '@/app/fonts/vendor/@fontsource-variable/urbanist/files/urbanist-latin-wght-normal.woff2?url';
import { isSalonId, type SalonId } from '@/lib/fashion/salons';
import { preloadFont } from '@/lib/fonts/self-hosted';
import { buildCanonical, buildMeta } from '@/lib/seo';

const PATH = '/rmh-fashion/appointments';

export const Route = createFileRoute('/rmh-fashion/appointments')({
  validateSearch: (search: Record<string, unknown>): { salon?: SalonId } =>
    isSalonId(search.salon) ? { salon: search.salon } : {},
  head: () => ({
    meta: buildMeta({
      title: 'Salons and appointments — RMH Fashion',
      description:
        'Three salons and the fitting book: a fitting, a made-to-measure consultation or a studio walkthrough.',
      path: PATH,
    }),
    links: [
      buildCanonical(PATH),
      { rel: 'stylesheet', href: fontsCss },
      preloadFont(urbanistLatin),
      { rel: 'stylesheet', href: appointmentsCss },
    ],
  }),
  component: Appointments,
});

function Appointments() {
  const { salon } = Route.useSearch();
  return <AppointmentsPage salon={salon} />;
}
