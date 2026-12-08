import { createFileRoute } from '@tanstack/react-router';
import RmhCapitalLayout from '@/components/rmh-capital/Layout';
import { CapitalErrorPage, CapitalNotFoundPage } from '@/components/rmh-capital/StatusPage';
import rmhCapitalCss from '@/components/rmh-capital/rmh-capital.css?url';
// Mona Sans (variable, weight and width axes) sets the whole microsite in one family at three widths. It is
// self-hosted (app/fonts/rmh-capital.css) with `font-display: swap` over a metric-matched local fallback ('Mona Sans
// Fallback'), so a late arrival changes the letterforms and nothing else, and its Latin file is preloaded.
// See lib/fonts/self-hosted.ts.
import fontsCss from '@/app/fonts/rmh-capital.css?url';
import monaLatin from '@/app/fonts/vendor/@fontsource-variable/mona-sans/files/mona-sans-latin-wdth-normal.woff2?url';
import { preloadFont } from '@/lib/fonts/self-hosted';

// RMH Capital is its own site: its own tokens and type, top bar, axis rail, footer, error and not-found pages.
// Every page reads sideways. It ignores the main site's Day and Night editions and writes no `theme-color`.
// One linked stylesheet carries every page (it @imports its parts), so in-site navigation never waits for a sheet.
export const Route = createFileRoute('/rmh-capital')({
  head: async ({ matches }) => {
    const links = [
      { rel: 'stylesheet', href: fontsCss },
      preloadFont(monaLatin),
      { rel: 'stylesheet', href: rmhCapitalCss },
    ];
    // An unknown address (or an id no page owns) is a 404: it gets its own title and description and stays out of the
    // index, in a lazy chunk like the other head copy (lib/rmh-capital/meta.ts).
    if (matches.some((m) => m.status === 'notFound' || m._notFound)) {
      const { capitalNotFoundHead } = await import('@/lib/rmh-capital/meta');
      return { ...capitalNotFoundHead(), links };
    }
    // Every page sets its own; this is what the error page shows.
    return { meta: [{ title: 'RMH Capital' }], links };
  },
  component: RmhCapitalLayout,
  // A failed load or an unknown address stays inside the microsite.
  errorComponent: ({ error, reset }) => (
    <RmhCapitalLayout>
      <CapitalErrorPage error={error} reset={reset} />
    </RmhCapitalLayout>
  ),
  notFoundComponent: () => (
    <RmhCapitalLayout>
      <CapitalNotFoundPage />
    </RmhCapitalLayout>
  ),
});
