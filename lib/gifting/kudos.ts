/** Kudos (G4) — free, non-coin thank-you notes. Pure and client-safe. */
import { z } from 'zod';

export const KUDOS_REASON_MAX = 200;
export const KUDOS_PAGE = 20;

export const giveKudosSchema = z.object({
  reason: z.string().trim().min(3).max(KUDOS_REASON_MAX),
});

interface KudosView {
  id: string;
  reason: string;
  createdAt: string;
  from: {
    id: string;
    handle: string | null;
    name: string | null;
    image: string | null;
  };
}

export interface KudosPage {
  kudos: KudosView[];
  nextCursor: string | null;
  total: number;
  /** Whether the viewer may leave one now (signed in, not self, not already today). */
  canGive: boolean;
}
