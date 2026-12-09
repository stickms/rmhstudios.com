/**
 * /create/builds — User Builds, the community-published half of the catalog.
 *
 * Was `/create?tab=user-builds`. The official catalogs live at `/games` and
 * `/apps`; this is what people published themselves.
 */

import { createFileRoute } from '@tanstack/react-router';
import { heldBodyPending } from '@/components/ui/held-pending-route';
import { buildCanonical, buildMeta } from '@/lib/seo';
import { UserBuildsTab } from '@/components/create/BuildsTab';

export const Route = createFileRoute('/_site/create/builds')({
  head: () => ({
    meta: buildMeta({
      title: 'User Builds | RMH Studios',
      description: 'Games and apps published by the RMH Studios community.',
      path: '/create/builds',
    }),
    links: [buildCanonical('/create/builds')],
  }),
  component: CreateBuildsTab,
  // Rows only, under the layout's title and strip, which stay on screen through the load.
  pendingComponent: heldBodyPending,
});

function CreateBuildsTab() {
  return (
    <div className="cstudio-body">
      <UserBuildsTab />
    </div>
  );
}
