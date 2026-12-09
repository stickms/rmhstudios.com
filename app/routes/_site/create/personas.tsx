/**
 * /create/personas — AI Personas.
 *
 * Was `/create?tab=personas`. The legacy top-level `/personas` route redirects
 * here.
 */

import { createFileRoute } from '@tanstack/react-router';
import { heldBodyPending } from '@/components/ui/held-pending-route';
import { buildCanonical, buildMeta } from '@/lib/seo';
import { PersonasTab } from '@/components/create/PersonasTab';

export const Route = createFileRoute('/_site/create/personas')({
  head: () => ({
    meta: buildMeta({
      title: 'AI Personas | RMH Studios',
      description: 'Create and customize AI personas to talk with across RMH Studios.',
      path: '/create/personas',
    }),
    links: [buildCanonical('/create/personas')],
  }),
  component: CreatePersonasTab,
  // Rows only, under the layout's title and strip, which stay on screen through the load.
  pendingComponent: heldBodyPending,
});

function CreatePersonasTab() {
  return (
    <div className="cstudio-body">
      <PersonasTab />
    </div>
  );
}
