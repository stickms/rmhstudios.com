/**
 * RMH Ladder — the front page.
 *
 * The public landing of the ladder's own site (components/rmhladder/front/LandingPage.tsx): the board, the live
 * ledger (the counts and the two quick lists the old Overview showed, from the same queries), the method, the three
 * figures the pipeline stands on and the desk's tools.
 */

import { createFileRoute } from '@tanstack/react-router';
import { createServerFn } from '@tanstack/react-start';
import { getRequest } from '@tanstack/react-start/server';
import { auth } from '@/lib/auth';
import { prisma } from '@/lib/prisma.server';
import { getOverview, listJobs, type QueriesPrisma } from '@/lib/rmhladder/server/queries';
import { LandingPage } from '@/components/rmhladder/front/LandingPage';
import { buildCanonical, buildMeta } from '@/lib/seo';
import { preloadFont } from '@/lib/fonts/self-hosted';
import boardCss from '@/components/rmhladder/front/index.css?url';
// Fjalla One sets the headline and the flap numerals, DM Mono the board: this route only.
import indexFonts from '@/app/fonts/rmhladder-index.css?url';
import fjallaLatin from '@/app/fonts/vendor/@fontsource/fjalla-one/files/fjalla-one-latin-400-normal.woff2?url';
import dmMonoLatin from '@/app/fonts/vendor/@fontsource/dm-mono/files/dm-mono-latin-500-normal.woff2?url';

const queriesPrisma = prisma as unknown as QueriesPrisma;

// The front is a public page: its headline, method and tools are printed copy, so a database that cannot answer costs
// the board's rows, not the page. (The working app pages still treat a failed lookup as an error.)
const fetchOverview = createServerFn({ method: 'GET' }).handler(async () => {
  try {
    return await readLedger();
  } catch {
    return null;
  }
});

async function readLedger() {
  const request = getRequest();
  const session = await auth.api.getSession({ headers: request.headers });
  const userId = session?.user?.id ?? null;
  const adminRow = userId
    ? await prisma.user.findUnique({ where: { id: userId }, select: { isAdmin: true } })
    : null;
  const isAdmin = adminRow?.isAdmin === true;
  const [overview, top, expiring] = await Promise.all([
    getOverview(queriesPrisma, userId, { includeAdminStats: isAdmin }),
    listJobs(queriesPrisma, userId, { sort: 'relevance', take: 8 }),
    listJobs(queriesPrisma, userId, { preset: 'expiring', sort: 'deadline', take: 8 }),
  ]);
  return {
    overview,
    topRows: top.rows,
    expiringRows: expiring.rows,
    isAdmin,
    isAuthenticated: Boolean(userId),
  };
}

export const Route = createFileRoute('/rmhladder/')({
  head: () => ({
    meta: buildMeta({
      title: 'RMH Ladder | Verified Early-Career Jobs',
      description:
        'Internships, new-grad and early-career roles read from company hiring systems twice a day, verified against the live posting, and ranked for you.',
      path: '/rmhladder',
    }),
    links: [
      buildCanonical('/rmhladder'),
      { rel: 'stylesheet', href: indexFonts },
      preloadFont(fjallaLatin),
      preloadFont(dmMonoLatin),
      { rel: 'stylesheet', href: boardCss },
    ],
  }),
  loader: () => fetchOverview(),
  component: FrontPage,
});

function FrontPage() {
  const data = Route.useLoaderData();
  return <LandingPage data={data} />;
}
