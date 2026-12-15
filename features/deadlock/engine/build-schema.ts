/**
 * The request shapes of the build endpoints. Loose on purpose: the limits are generous and `normalizeBuild` (in
 * `build.ts`) does the real cleanup, so a field over a limit is cut, not refused. Client-safe.
 */
import { z } from 'zod';
import { BUILD_LIMITS, BUILD_VISIBILITIES, SHARE_CODE_MAX } from './build';

const id = z.number().int().min(1).max(0xffffffff);
const text = (max: number) => z.string().max(max * 2);

export const buildDraftSchema = z.object({
  heroId: id,
  name: text(BUILD_LIMITS.name),
  description: text(BUILD_LIMITS.description),
  phases: z
    .array(
      z.object({
        name: text(BUILD_LIMITS.phaseName),
        note: text(BUILD_LIMITS.phaseNote).nullable(),
        items: z
          .array(z.object({ itemId: id, note: text(BUILD_LIMITS.itemNote).nullable() }))
          .max(BUILD_LIMITS.itemsPerPhase * 2),
      }),
    )
    .max(BUILD_LIMITS.phases * 2),
  abilityOrder: z.array(id).max(BUILD_LIMITS.abilityOrder * 2),
});

export const visibilitySchema = z.enum(BUILD_VISIBILITIES);

export const importSchema = z.object({ input: z.string().trim().min(1).max(SHARE_CODE_MAX) });
