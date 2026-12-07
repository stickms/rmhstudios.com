import { createFileRoute, notFound, redirect, useRouter } from '@tanstack/react-router';
import { createServerFn } from '@tanstack/react-start';
import { getRequest } from '@tanstack/react-start/server';
import {
  jobActionSchema,
  jobIdSchema,
} from '@/lib/rmhladder/server-fn-schemas.server';
import { JobDocument } from '@/components/rmhladder/jobs/JobDocument';
import { preloadFont } from '@/lib/fonts/self-hosted';
import documentCss from '@/components/rmhladder/jobs/document.css?url';
import documentFonts from '@/app/fonts/rmhladder-job.css?url';
import sansLatin from '@/app/fonts/vendor/@fontsource-variable/source-sans-3/files/source-sans-3-latin-wght-normal.woff2?url';

const documentLinks = [{ rel: 'stylesheet', href: documentFonts }, preloadFont(sansLatin), { rel: 'stylesheet', href: documentCss }];
import { auth } from '@/lib/auth';
import { getRequestSession } from '@/lib/auth-session.server';
import { prisma } from '@/lib/prisma.server';
import { getJobDetail, type QueriesPrisma } from '@/lib/rmhladder/server/queries';
import { setJobAction, type ActionsPrisma } from '@/lib/rmhladder/server/actions';
import { buildCanonical, buildMeta, ogCardPath } from '@/lib/seo';
import { jobPostingSchema, jsonLdScript } from '@/lib/schema';
import { safeExternalUrl } from '@/components/rmhladder/url';

const queriesPrisma = prisma as unknown as QueriesPrisma;
const actionsPrisma = prisma as unknown as ActionsPrisma;

const fetchJob = createServerFn({ method: 'GET' })
  .validator((input: unknown) => jobIdSchema.parse(input))
  .handler(async ({ data }) => {
    const session = await getRequestSession();
    const job = await getJobDetail(queriesPrisma, session?.user?.id ?? null, data.jobId);
    if (!job) throw notFound();
    return { job, isAuthenticated: Boolean(session?.user) };
  });

const updateTracking = createServerFn({ method: 'POST' })
  .validator((input: unknown) => jobActionSchema.parse(input))
  .handler(async ({ data }) => {
    const session = await auth.api.getSession({ headers: getRequest().headers });
    if (!session?.user) {
      throw redirect({ to: '/login', search: { callbackURL: `/rmhladder/jobs/${data.jobId}` } });
    }
    return setJobAction(actionsPrisma, session.user.id, data.jobId, data.action);
  });

export const Route = createFileRoute('/rmhladder/jobs/$jobId')({
  loader: ({ params }) => fetchJob({ data: params }),
  head: ({ loaderData, params }) => {
    const job = loaderData?.job;
    if (!job) {
      return {
        meta: [
          { title: 'Job unavailable | RMH Ladder' },
          { name: 'robots', content: 'noindex, nofollow' },
        ],
        links: documentLinks,
      };
    }
    // A member's own job is private to them: no canonical, no job-posting data, no link-preview card, no indexing.
    if (job.ownerId) {
      return {
        meta: [
          { title: `${job.title as string} | RMH Ladder` },
          { name: 'robots', content: 'noindex, nofollow' },
        ],
        links: documentLinks,
      };
    }
    const path = `/rmhladder/jobs/${params.jobId}`;
    const companyName = ((job.company as { name?: string } | null)?.name) ?? 'Company';
    const description = (job.descriptionSummary as string | null) ||
      `${job.title as string} at ${companyName}, verified by RMH Ladder.`;
    return {
      meta: buildMeta({
        title: `${job.title as string} | RMH Ladder`,
        description,
        path,
        // The role, the company, where it is and what it pays — the things a
        // recipient needs before deciding to open a shared job link.
        image: ogCardPath('job', params.jobId),
        imageAlt: `${job.title as string} at ${companyName}, on RMH Ladder.`,
      }),
      links: [buildCanonical(path), ...documentLinks],
      scripts: [jsonLdScript(jobPostingSchema({
        id: job.id as string,
        title: job.title as string,
        description,
        companyName,
        path,
        sourceUrl: safeExternalUrl(job.originalPostingUrl) ?? undefined,
        datePosted: job.postingDate ? new Date(job.postingDate as Date).toISOString() : undefined,
        validThrough: job.applicationDeadline ? new Date(job.applicationDeadline as Date).toISOString() : undefined,
        employmentType: job.employmentType ? String(job.employmentType).toUpperCase() : undefined,
        city: job.city as string | undefined,
        region: job.state as string | undefined,
        remote: job.remoteStatus === 'remote_us',
      }))],
    };
  },
  component: JobDetailPage,
});

function JobDetailPage() {
  const { job, isAuthenticated } = Route.useLoaderData();
  const router = useRouter();
  return (
    <JobDocument
      job={job}
      isAuthenticated={isAuthenticated}
      onOwnJobChanged={() => void router.invalidate()}
      onOwnJobDeleted={() => void router.navigate({ to: '/rmhladder/pipeline' })}
      onAction={async (action) => {
        await updateTracking({ data: { jobId: job.id as string, action } });
        await router.invalidate();
      }}
    />
  );
}
