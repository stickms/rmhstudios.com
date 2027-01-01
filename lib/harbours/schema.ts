/** What the harbours endpoints take in (docs/harbours.md). */
import { z } from 'zod';
import { oneLine, worldGame } from '@/lib/worlds/schema';

/** Harbours of one person in one game, and those a hosted world may have had, one after the other. */
export const MAX_HARBOURS = 200;
/** Of those, the ones of one hosted world. Whoever hosts it makes them, and must not use up what its owner has. */
export const MAX_IN_WORLD = 40;
export const MAX_FRIENDS = 16;
/** Ships one harbour may have out, and ships that may wait for one harbour. */
export const MAX_OUT = 12;
export const MAX_IN = 40;
export const MAX_KINDS = 8;
/** An offer goes to and fro at most so often. */
export const MAX_WORDS = 20;
/** `about` as JSON text. */
const MAX_ABOUT = 4000;

/** Drawn by the game: 128 random bits, so that nobody can take the id of another's harbour or ship before them. */
export const drawnId = z.string().regex(/^[0-9a-f]{32}$/);
/** Of a harbour in a hosted world: the number its host holds it under. */
const epoch = z.number().int().min(1).max(2_000_000_000).optional();
const goods = z
  .record(z.string().regex(/^[a-z][a-z0-9_]{0,23}$/), z.number().int().min(1).max(1_000_000))
  .refine((g) => Object.keys(g).length <= MAX_KINDS, 'Too many kinds of goods');
const some = goods.refine((g) => Object.keys(g).length > 0, 'Name at least one of the goods');

export const openHarbourBody = z
  .object({
    game: worldGame,
    name: oneLine(60),
    world: z.string().min(1).max(64).optional(),
    epoch,
    /** The harbour of the garden before this one, whose friends come along. Counts only when this one is new. */
    after: drawnId.optional(),
    about: z.record(z.string().max(40), z.unknown()).default({}),
  })
  .refine((body) => (body.world === undefined) === (body.epoch === undefined), 'A hosted world needs its epoch')
  .refine((body) => JSON.stringify(body.about).length <= MAX_ABOUT, 'That is too much to say');
export const friendHarbourBody = z.object({ epoch, code: z.string().max(40) });
export const partHarbourBody = z.object({ epoch, friend: drawnId });
export const sendVoyageBody = z.object({
  epoch,
  id: drawnId,
  to: drawnId,
  cargo: some,
  pay: goods,
});
export const answerVoyageBody = z
  .object({
    epoch,
    id: drawnId,
    /** The word this answers. */
    rev: z.number().int().min(1).max(1000),
    say: z.enum(['agree', 'offer', 'end']),
    take: some.optional(),
    pay: goods.optional(),
  })
  .refine((b) => (b.say === 'offer') === (b.take !== undefined && b.pay !== undefined), 'Only an offer has terms');
export const landedBody = z.object({
  epoch,
  ids: z
    .array(drawnId)
    .min(1)
    .max(MAX_IN + MAX_OUT),
});
