/**
 * What the viewer of `/v/$slug` is told: React's loader (app/routes/v.$slug.tsx) and the endpoint the Rust page asks
 * (api/vibe.view.$slug.server.ts) both read it here.
 */
import { canEditVibe } from '@/lib/rmhvibe/ownership';
import { getVibePage, getVibeTweaks } from '@/lib/rmhvibe/vibe.server';
import { VIBE_REMOVED_STATUS } from '@/lib/rmhvibe/vibe-status';

/** None when there is no such page. */
export async function getVibeView(slug: string, userId: string | null) {
  const page = await getVibePage(slug);
  if (!page) return null;
  const { tweakSpec, tweakValues } = await getVibeTweaks(slug);
  // Removed by site moderation: none of the page is served, only the notice.
  const removed = page.status === VIBE_REMOVED_STATUS;
  return {
    id: page.id,
    canEdit: canEditVibe(page.ownerId, userId),
    owner: page.owner ? { name: page.owner.name, handle: page.owner.handle } : null,
    parent: page.parent,
    slug: page.slug,
    html: removed ? '' : page.html,
    title: removed ? 'Removed vibe' : page.title || page.prompt,
    description: removed
      ? 'This vibe was removed by site moderation.'
      : page.description || `A vibe page about "${page.prompt}".`,
    // "generating" | "ready" | "error" — drives the still-building overlay.
    status: page.status,
    kind: page.kind === 'widget' ? ('widget' as const) : ('page' as const),
    thumbnailUrl: removed ? null : page.thumbnailUrl,
    tweakSpec,
    tweakValues,
  };
}
