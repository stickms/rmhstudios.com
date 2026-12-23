/** Bingo sets saved to an account (`BingoSet`). Every write is scoped to the owner. */

import { z } from 'zod';
import type { Prisma } from '@prisma/client';
import { prisma } from '@/lib/prisma.server';
import {
  BINGO_GOALS,
  BINGO_ID_ALPHABET,
  BINGO_ID_LENGTH,
  BINGO_KINDS,
  BINGO_LIMITS,
  parseSetup,
  storedSetup,
  type BingoSetup,
} from '@/lib/toolbox/bingo';
import { customAlphabet } from '@/lib/toolbox/ids';

/** Sets one account may hold. */
const MAX_SETS = 100;

const newId = customAlphabet(BINGO_ID_ALPHABET, BINGO_ID_LENGTH);

export const bingoSetBody = z.object({
  setup: z.object({
    kind: z.enum(BINGO_KINDS),
    title: z.string().max(BINGO_LIMITS.title),
    header: z.string().max(BINGO_LIMITS.header),
    text: z.string().max(BINGO_LIMITS.text),
    size: z.union([z.literal(3), z.literal(4), z.literal(5)]),
    free: z.boolean(),
    freeText: z.string().max(BINGO_LIMITS.freeText),
    cards: z.number().int().min(1).max(BINGO_LIMITS.cards),
    accent: z.string().regex(/^#[0-9a-f]{6}$/i),
    goal: z.enum(BINGO_GOALS),
    seed: z.string().regex(/^[a-z0-9]{1,16}$/),
  }),
  public: z.boolean(),
});

interface SetInput {
  setup: BingoSetup;
  public: boolean;
}

const columns = (input: SetInput) => ({
  title: input.setup.title.trim(),
  public: input.public,
  setup: storedSetup(input.setup) as Prisma.InputJsonObject,
});

export const listBingoSets = (userId: string) =>
  prisma.bingoSet.findMany({
    where: { userId },
    orderBy: { updatedAt: 'desc' },
    take: MAX_SETS,
    select: { id: true, title: true, public: true },
  });

/** The new set's id, or null when the account is full. */
export async function createBingoSet(userId: string, input: SetInput): Promise<string | null> {
  if ((await prisma.bingoSet.count({ where: { userId } })) >= MAX_SETS) return null;
  const { id } = await prisma.bingoSet.create({
    data: { id: newId(), userId, ...columns(input) },
    select: { id: true },
  });
  return id;
}

/** A set as `viewerId` may see it: their own, or a public one. */
export async function readBingoSet(id: string, viewerId: string | null) {
  const row = await prisma.bingoSet.findUnique({ where: { id } });
  if (!row) return null;
  const own = row.userId === viewerId;
  if (!own && !row.public) return null;
  return { setup: parseSetup({ ...(row.setup as Prisma.JsonObject), title: row.title }), public: row.public, own };
}

export async function updateBingoSet(id: string, userId: string, input: SetInput): Promise<boolean> {
  return (await prisma.bingoSet.updateMany({ where: { id, userId }, data: columns(input) })).count > 0;
}

export async function deleteBingoSet(id: string, userId: string): Promise<void> {
  await prisma.bingoSet.deleteMany({ where: { id, userId } });
}

/** The member's sets for the data export. */
export const exportBingoSets = (userId: string) =>
  prisma.bingoSet.findMany({
    where: { userId },
    orderBy: { updatedAt: 'desc' },
    take: MAX_SETS,
    omit: { userId: true },
  });
