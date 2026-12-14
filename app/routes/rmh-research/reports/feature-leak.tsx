import { createFileRoute } from '@tanstack/react-router';
import { CovidPage } from '@/components/covid/CovidPage';
import leakCss from '@/components/rmh-research/pages/leak.css?url';
import { buildMeta, buildCanonical } from '@/lib/seo';
import legacyCss from '@/components/rmh-research/legacy.css?url';
// The folio sheet keeps its own faces, Fraunces and JetBrains Mono (app/fonts/rmh-research-legacy.css), now that the
// microsite sets everything else in Literata; the upright Fraunces Latin file is preloaded on these three routes only.
import legacyFontsCss from '@/app/fonts/rmh-research-legacy.css?url';
import frauncesLatin from '@/app/fonts/vendor/@fontsource-variable/fraunces/files/fraunces-latin-opsz-normal.woff2?url';
import { preloadFont } from '@/lib/fonts/self-hosted';

/**
 * /rmh-research/reports/feature-leak — "Feature Leak: The True Origins of X",
 * an RMH Research report. It was the standalone /covid page, which now
 * redirects here; the archive lists it as a report and links here
 * (`lib/rmh-research/data/reports.ts`). It sits inside the RMH Research layout
 * (the bar, the footer, the folio's vellum and faces) like every other leaf;
 * only its sheet is its own, linked here so none of it enters the main bundle.
 * The page is fiction, in the same in-universe register as /rmh-capital and
 * /rmh-pmc — see the note in CovidPage.tsx.
 */
const PATH = '/rmh-research/reports/feature-leak';
const TITLE = 'Feature Leak: The True Origins of X | RMH Studios';
const DESC =
  'A finding from the RMH Studios Office of Platform Integrity: five facts, a ship-date ledger, and nine departing engineers.';

export const Route = createFileRoute('/rmh-research/reports/feature-leak')({
  head: () => ({
    meta: buildMeta({
      title: TITLE,
      description: DESC,
      path: PATH,
    }),
    links: [
      buildCanonical(PATH),
      { rel: 'stylesheet', href: legacyFontsCss },
      preloadFont(frauncesLatin),
      { rel: 'stylesheet', href: legacyCss },
      { rel: 'stylesheet', href: leakCss },
    ],
  }),
  component: CovidPage,
});
