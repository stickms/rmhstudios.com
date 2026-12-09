/**
 * The hand-off from the /create Pages prompt dock to /v/new.
 *
 * /v/new starts a paid build that publishes a page under the signed-in user's name, so it must
 * not start from URL parameters alone: a cross-site link or `window.open` to
 * `/v/new?prompt=...` would otherwise spend the victim's vibe budget and publish attacker text
 * as theirs. The dock passes the same prompt, model and kind in router history state, which
 * only this origin's own script can set, and /v/new builds only when the two agree.
 * Client-safe.
 */

import type { VibeModel } from '@/lib/rmhvibe/vibe-types';

export type VibeKind = 'page' | 'widget';

/** What the dock hands to /v/new alongside the (shareable, untrusted) search params. */
export type VibeHandoff = {
  prompt: string;
  model: VibeModel;
  kind: VibeKind;
};

/**
 * True when `state` is a hand-off for exactly this build. `search` is /v/new's parsed search; the
 * prompt is compared trimmed, as the build sends it.
 */
export function isVibeHandoffFor(
  state: unknown,
  search: { prompt: string; model: VibeModel; kind: VibeKind },
): boolean {
  if (!state || typeof state !== 'object') return false;
  const h = state as Partial<Record<keyof VibeHandoff, unknown>>;
  const prompt = search.prompt.trim();
  return (
    typeof h.prompt === 'string' &&
    prompt !== '' &&
    h.prompt.trim() === prompt &&
    h.model === search.model &&
    h.kind === search.kind
  );
}
