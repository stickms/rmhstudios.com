import { createFileRoute } from '@tanstack/react-router';
import { createServerFn } from '@tanstack/react-start';
import { ElectionsLayout } from '@/components/elections/site/Layout';
import { ElectionsErrorPage, ElectionsNotFoundPage } from '@/components/elections/site/StatusPage';
import electionsCss from '@/components/elections/elections.css?url';
import chromeCss from '@/components/elections/chrome.css?url';
import statusCss from '@/components/elections/pages/status.css?url';
// The returns edition's three faces (Libre Franklin headline and UI, PT Serif reading text, Space Mono data), self-hosted
// with `font-display: optional` (app/fonts/elections.css). The Libre Franklin Latin file is preloaded because the bar
// and every headline are set in it.
import fontsCss from '@/app/fonts/elections.css?url';
import libreFranklinLatin from '@/app/fonts/vendor/@fontsource-variable/libre-franklin/files/libre-franklin-latin-wght-normal.woff2?url';
import { preloadFont } from '@/lib/fonts/self-hosted';
import { currentCycle, cycleOptions, parseDay, phaseOf } from '@/lib/elections/calendar';
import { getElectionSnapshot } from '@/lib/elections/source.server';
import { buildFacts, headline } from '@/lib/elections/summary';
import { validateElectionsSearch } from '@/lib/elections/site';

/**
 * /elections — RMH Elections, a returns board: its own microsite (own
 * nav, footer, stylesheet, fonts, 404 and error page), light only, outside the
 * site shell. This layout owns the ONE live-results store (components/elections/
 * site/context.tsx): the snapshot poll and the event stream run here, above the
 * `<Outlet/>`, so moving between the overview and the sub-pages never doubles them.
 *
 * The loader is deliberately LIGHT — a headline and two counts for the document
 * head and first paint — because the full snapshot (the House alone is ~400 races)
 * is fetched by the client from /api/elections and polled.
 */

/** Never let a slow upstream hold the document: past this, render without the headline. */
const HEAD_BUDGET_MS = 1500;

const getLite = createServerFn({ method: 'GET' })
  .validator((input: unknown) => {
    const i = (input ?? {}) as { cycle?: unknown };
    return { cycle: typeof i.cycle === 'string' ? i.cycle : undefined };
  })
  .handler(async ({ data }) => {
    const now = new Date();
    const cycle = (data.cycle ? parseDay(data.cycle) : null) ?? currentCycle(now);
    let line: string | null = null;
    let called = 0;
    let total = 0;
    try {
      const snap = await Promise.race([
        getElectionSnapshot(cycle, now),
        new Promise<null>((resolve) => setTimeout(() => resolve(null), HEAD_BUDGET_MS)),
      ]);
      if (snap && snap.races.length) {
        const f = buildFacts(snap);
        line = headline(snap);
        called = f.racesCalled;
        total = f.racesTotal;
      }
    } catch {
      /* the head just falls back to the static description */
    }
    return {
      cycle,
      year: cycle.year,
      title: cycle.title,
      phase: phaseOf(cycle.date, now),
      options: cycleOptions(now),
      headline: line,
      called,
      total,
    };
  });

export const Route = createFileRoute('/elections')({
  validateSearch: validateElectionsSearch,
  loaderDeps: ({ search }) => ({ cycle: search.cycle }),
  loader: ({ deps }) => getLite({ data: deps }),
  head: () => ({
    // Every page sets its own title and card; this is what the error and not-found pages show.
    meta: [{ title: 'RMH Elections' }, { name: 'theme-color', content: '#ebebe6' }],
    links: [
      { rel: 'stylesheet', href: fontsCss },
      preloadFont(libreFranklinLatin),
      { rel: 'stylesheet', href: electionsCss },
      { rel: 'stylesheet', href: chromeCss },
      { rel: 'stylesheet', href: statusCss },
    ],
  }),
  component: ElectionsLayout,
  // A failed load or an unknown address stays inside the microsite.
  errorComponent: ({ error, reset }) => (
    <ElectionsLayout bare>
      <ElectionsErrorPage error={error} reset={reset} />
    </ElectionsLayout>
  ),
  notFoundComponent: () => (
    <ElectionsLayout bare>
      <ElectionsNotFoundPage />
    </ElectionsLayout>
  ),
});
