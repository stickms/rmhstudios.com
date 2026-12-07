/**
 * RMH Ladder — Jobs layout: the ledger (`jobs/index.tsx`) and one job's travel document (`jobs/$jobId.tsx`) are its
 * children, each with its own sheet and face, so neither loads the other's and the list's query does not run on a
 * job's page.
 */
import { createFileRoute, Outlet } from '@tanstack/react-router';

export const Route = createFileRoute('/rmhladder/jobs')({
  head: () => ({ meta: [{ title: 'Browse Jobs | RMH Ladder' }] }),
  component: JobsLayout,
});

function JobsLayout() {
  return <Outlet />;
}
