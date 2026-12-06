/**
 * RMH Ladder — the front page.
 *
 * The public landing of the ladder's own site (components/rmhladder/front/LandingPage.tsx): the Carceri hero, the
 * live ledger (the counts and the two quick lists the old Overview showed, from the same queries), the three
 * figures the pipeline stands on, the desk's tools and the close.
 */

import { createFileRoute } from '@tanstack/react-router';
import { createServerFn } from '@tanstack/react-start';
import { getRequest } from '@tanstack/react-start/server';
import { auth } from '@/lib/auth';
import { prisma } from '@/lib/prisma.server';
import { getOverview, listJobs, type QueriesPrisma } from '@/lib/rmhladder/server/queries';
import { LandingPage } from '@/components/rmhladder/front/LandingPage';
import { buildCanonical, buildMeta } from '@/lib/seo';

const queriesPrisma = prisma as unknown as QueriesPrisma;

// The front is a public page: its hero, method and tools are printed copy, so a database that cannot answer costs the
// ledger plate, not the page. (The working app pages still treat a failed lookup as an error.)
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
    links: [buildCanonical('/rmhladder')],
  }),
  loader: () => fetchOverview(),
  component: FrontPage,
});

function FrontPage() {
  const data = Route.useLoaderData();
  return <LandingPage data={data} />;
}
