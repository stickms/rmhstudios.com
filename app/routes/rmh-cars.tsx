import { createFileRoute } from '@tanstack/react-router';
import RmhCarsLayout from '@/components/rmh-cars/Layout';
import { CarsErrorPage, CarsNotFoundPage } from '@/components/rmh-cars/StatusPage';
import vfxCss from '@/components/venture-fx/venture-fx.css?url';
import rmhCarsCss from '@/components/rmh-cars/rmh-cars.css?url';
// Marcellus (+SC) and Lora are self-hosted (app/fonts/rmh-cars.css); the display and text Latin files are preloaded.
import fontsCss from '@/app/fonts/rmh-cars.css?url';
import marcellusScLatin from '@/app/fonts/vendor/@fontsource/marcellus-sc/files/marcellus-sc-latin-400-normal.woff2?url';
import loraLatin from '@/app/fonts/vendor/@fontsource-variable/lora/files/lora-latin-wght-normal.woff2?url';
import { preloadFont } from '@/lib/fonts/self-hosted';

// RMH Cars, the Royal Mews: its own site, dark coach lacquer only, ignoring the
// site's Day and Night editions. One stylesheet carries every page, so in-site
// navigation never waits for a sheet.
export const Route = createFileRoute('/rmh-cars')({
  head: () => ({
    // Every page sets its own; this is what the error and not-found pages show. The browser bar takes the chrome black.
    meta: [{ title: 'RMH Cars' }, { name: 'theme-color', content: '#0b0809' }],
    links: [
      { rel: 'stylesheet', href: fontsCss },
      preloadFont(marcellusScLatin),
      preloadFont(loraLatin),
      { rel: 'stylesheet', href: vfxCss },
      { rel: 'stylesheet', href: rmhCarsCss },
    ],
  }),
  component: RmhCarsLayout,
  errorComponent: ({ error, reset }) => (
    <RmhCarsLayout>
      <CarsErrorPage error={error} reset={reset} />
    </RmhCarsLayout>
  ),
  notFoundComponent: () => (
    <RmhCarsLayout>
      <CarsNotFoundPage />
    </RmhCarsLayout>
  ),
});
