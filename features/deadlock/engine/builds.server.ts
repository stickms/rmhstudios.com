/**
 * Members' own Deadlock builds: the store behind `/deadlock/b/<slug>`, the member's build list and the community list.
 * The shape, the cleanup and the share code are in `build.ts`.
 *
 * Who reads what. A PRIVATE build reaches only its owner. An UNLISTED one reaches anyone with its link, and a PUBLIC
 * one is also listed. A build a moderator removed (`moderatedAt`, reported through the shared workshop flow in
 * `lib/moderation/workshop-moderation.ts`) reaches only its owner, marked, who cannot republish, rename or copy it. The
 * community list also leaves out authors the reader blocked or muted (either way) and banned authors.
 *
 * Imports. An in-game build id is read from the community API (`/v1/builds?build_id=`, cached 10 minutes); a share
 * code is decoded here; a link to another member's build is a copy. Every import lands PRIVATE, so nothing a
 * member pastes is shown to anyone until they choose to.
 */
import { randomBytes } from 'node:crypto';
import { orFallback } from '@/lib/errors/settle';
import type { Prisma } from '@prisma/client';
import { prisma } from '@/lib/prisma.server';
import { cached } from '@/lib/cached.server';
import { resolveUser, userDisplaySelect } from '@/lib/user-display';
import { getHiddenAuthorIds } from '@/lib/moderation.server';
import { notBannedWhere } from '@/lib/moderation/workshop-moderation';
import { screenNewContent } from '@/lib/moderation/auto-moderate.server';
import { steam64ToAccountId } from '@/lib/steam/ids';
import { getAssets } from './assets.server';
import { getJson, UpstreamError } from './upstream.server';
import { rowsOf, toBuild, type BuildPhase, type HeroBuild } from './meta';
import {
  buildItemIds,
  decodeShareCode,
  gameBuildToDraft,
  normalizeBuild,
  SLUG_PATTERN,
  type BuildDraft,
  type BuildProblem,
  type BuildSource,
  type BuildVisibility,
  type ImportInput,
  type MemberBuild,
  type MemberBuildPage,
  type MemberBuildSummary,
} from './build';

/** Builds one member may keep; a script cannot fill the table. */
export const MAX_BUILDS_PER_MEMBER = 200;
export const BUILD_LIST_PAGE = 24;

export type BuildErrorCode = 'NOT_FOUND' | 'NOT_OWNER' | 'REMOVED' | 'LIMIT' | 'UPSTREAM' | BuildProblem;

export class BuildError extends Error {
  constructor(
    readonly code: BuildErrorCode,
    readonly status: number,
  ) {
    super(code);
    this.name = 'BuildError';
  }
}

const include = {
  owner: { select: userDisplaySelect },
  forkOf: { select: { slug: true, name: true, visibility: true, moderatedAt: true, ownerId: true } },
} satisfies Prisma.DeadlockBuildInclude;
type Row = Prisma.DeadlockBuildGetPayload<{ include: typeof include }>;

function canRead(
  row: { ownerId: string; visibility: string; moderatedAt: Date | null },
  userId: string | null,
): boolean {
  if (userId && row.ownerId === userId) return true;
  return row.visibility !== 'PRIVATE' && !row.moderatedAt;
}

const phasesOf = (v: Prisma.JsonValue): BuildPhase[] => (Array.isArray(v) ? (v as unknown as BuildPhase[]) : []);

/** Seconds since 1970, as the tracker's other times are (`useDlFormat().relative`). */
const unixSec = (d: Date) => Math.floor(d.getTime() / 1000);

function toMember(row: Row, userId: string | null, saved: boolean): MemberBuild {
  const owner = resolveUser(row.owner);
  const origin = row.forkOf && canRead(row.forkOf, userId) ? { slug: row.forkOf.slug, name: row.forkOf.name } : null;
  return {
    id: row.id,
    slug: row.slug,
    heroId: row.heroId,
    name: row.name,
    description: row.description,
    phases: phasesOf(row.phases),
    abilityOrder: row.abilityOrder.map(Number),
    visibility: row.visibility as BuildVisibility,
    source: row.source as BuildSource,
    gameBuildId: row.gameBuildId,
    gameVersion: row.gameVersion,
    saveCount: row.saveCount,
    forkCount: row.forkCount,
    forkOf: origin,
    owner: { id: owner.id, name: owner.name ?? 'Member', handle: owner.handle, image: owner.image ?? null },
    mine: userId === row.ownerId,
    saved,
    removed: row.moderatedAt !== null,
    createdAt: unixSec(row.createdAt),
    updatedAt: unixSec(row.updatedAt),
  };
}

function toSummary(row: Row): MemberBuildSummary {
  const owner = resolveUser(row.owner);
  return {
    slug: row.slug,
    heroId: row.heroId,
    name: row.name,
    visibility: row.visibility as BuildVisibility,
    source: row.source as BuildSource,
    items: row.itemIds.slice(0, 8).map(Number),
    saveCount: row.saveCount,
    ownerName: owner.name ?? 'Member',
    ownerHandle: owner.handle,
    removed: row.moderatedAt !== null,
    updatedAt: unixSec(row.updatedAt),
  };
}

async function savedSet(userId: string | null, ids: readonly string[]): Promise<Set<string>> {
  if (!userId || ids.length === 0) return new Set();
  // bounded: one row at most per id in `ids`, which is one page of builds
  const rows = await prisma.deadlockBuildSave.findMany({
    where: { userId, buildId: { in: [...ids] } },
    select: { buildId: true },
  });
  return new Set(rows.map((r) => r.buildId));
}

/** The whole row for a path that then asks `canRead` (or is the owner's own), whatever its state. */
function findRow(slug: string): Promise<Row | null> {
  if (!SLUG_PATTERN.test(slug)) return Promise.resolve(null);
  return prisma.deadlockBuild.findUnique({ where: { slug }, include });
}

async function readableRow(slug: string, userId: string | null): Promise<Row> {
  const row = await findRow(slug);
  // A private build reads as a missing one.
  if (!row || !canRead(row, userId)) throw new BuildError('NOT_FOUND', 404);
  return row;
}

async function ownedRow(slug: string, userId: string): Promise<Row> {
  const row = await findRow(slug);
  if (!row || !canRead(row, userId)) throw new BuildError('NOT_FOUND', 404);
  if (row.ownerId !== userId) throw new BuildError('NOT_OWNER', 403);
  return row;
}

async function knownItems(): Promise<Set<number> | undefined> {
  const assets = await orFallback(getAssets(), null, { source: 'deadlock:build-assets' });
  const ids = assets ? Object.keys(assets.items).map(Number) : [];
  // Without the item list (the API down), keep what the member chose rather than refuse every save.
  return ids.length ? new Set(ids) : undefined;
}

async function checked(raw: unknown): Promise<BuildDraft> {
  const items = await knownItems();
  const n = normalizeBuild(raw, items ? { knownItems: items } : {});
  if (!n.ok) throw new BuildError(n.problem, 400);
  return n.draft;
}

function newSlug(): string {
  const alphabet = 'abcdefghijklmnopqrstuvwxyz0123456789';
  return Array.from(randomBytes(10), (b) => alphabet[b % alphabet.length]).join('');
}

async function uniqueSlug(): Promise<string> {
  for (let i = 0; i < 5; i++) {
    const slug = newSlug();
    // The owner-blind slug check reads one id, which it never shows.
    if (!(await prisma.deadlockBuild.findUnique({ where: { slug }, select: { id: true } }))) return slug;
  }
  throw new Error('could not find a free build slug');
}

/** Everything a member wrote in a build, for the automatic screen when it becomes visible to others. */
function memberText(draft: Pick<BuildDraft, 'name' | 'description' | 'phases'>): string {
  return [
    draft.name,
    draft.description,
    ...draft.phases.flatMap((p) => [p.name, p.note ?? '', ...p.items.map((i) => i.note ?? '')]),
  ]
    .filter(Boolean)
    .join('\n');
}

function screen(row: { id: string; ownerId: string; visibility: string }, draft: Parameters<typeof memberText>[0]) {
  if (row.visibility === 'PRIVATE') return;
  void screenNewContent({
    entityType: 'deadlock-build',
    entityId: row.id,
    authorId: row.ownerId,
    text: memberText(draft),
  });
}

/* ------------------------------------------------------------------ */
/*  Reads                                                              */
/* ------------------------------------------------------------------ */

export interface CommunityQuery {
  userId: string | null;
  heroId: number | null;
  sort: 'top' | 'new';
  /** Words in the name or description, or an item's name. */
  q: string | null;
  /** One member's public builds (their user id). */
  authorId: string | null;
  start: number;
}

/** The listed builds: public, not removed, by authors the reader has not blocked and who are not banned. */
export async function listCommunityBuilds(query: CommunityQuery): Promise<MemberBuildPage> {
  const hidden = await getHiddenAuthorIds(query.userId);
  const where: Prisma.DeadlockBuildWhereInput = {
    visibility: 'PUBLIC',
    moderatedAt: null,
    ownerId: query.authorId ? { equals: query.authorId, notIn: hidden } : { notIn: hidden },
    owner: notBannedWhere(new Date()),
    ...(query.heroId ? { heroId: query.heroId } : {}),
  };
  if (query.q) {
    const needle = query.q.toLowerCase();
    const assets = await orFallback(getAssets(), null, { source: 'deadlock:build-assets' });
    const itemIds = assets
      ? Object.values(assets.items)
          .filter((i) => i.name.toLowerCase().includes(needle))
          .slice(0, 40)
          .map((i) => i.id)
      : [];
    where.OR = [
      { name: { contains: query.q, mode: 'insensitive' } },
      { description: { contains: query.q, mode: 'insensitive' } },
      ...(itemIds.length ? [{ itemIds: { hasSome: itemIds.map(BigInt) } }] : []),
    ];
  }
  const rows = await prisma.deadlockBuild.findMany({
    where: { ...where, moderatedAt: null },
    orderBy:
      query.sort === 'new'
        ? [{ updatedAt: 'desc' }, { id: 'desc' }]
        : [{ saveCount: 'desc' }, { updatedAt: 'desc' }, { id: 'desc' }],
    skip: query.start,
    take: BUILD_LIST_PAGE + 1,
    include,
  });
  return {
    builds: rows.slice(0, BUILD_LIST_PAGE).map(toSummary),
    next: rows.length > BUILD_LIST_PAGE ? query.start + BUILD_LIST_PAGE : null,
  };
}

/** The member's own builds, newest change first, removed ones included (marked). */
export async function listMyBuilds(userId: string): Promise<MemberBuildSummary[]> {
  const rows = await prisma.deadlockBuild.findMany({
    where: { ownerId: userId },
    orderBy: [{ updatedAt: 'desc' }, { id: 'desc' }],
    take: MAX_BUILDS_PER_MEMBER,
    include,
  });
  return rows.map(toSummary);
}

/** Builds the member saved that they can still open: not private, not removed, author not blocked or banned. */
export async function listSavedBuilds(userId: string): Promise<MemberBuildSummary[]> {
  const hidden = await getHiddenAuthorIds(userId);
  const saves = await prisma.deadlockBuildSave.findMany({
    where: {
      userId,
      build: {
        moderatedAt: null,
        visibility: { not: 'PRIVATE' },
        ownerId: { notIn: hidden },
        owner: notBannedWhere(new Date()),
      },
    },
    orderBy: { createdAt: 'desc' },
    take: 200,
    include: { build: { include } },
  });
  return saves.map((s) => toSummary(s.build));
}

export async function getBuild(slug: string, userId: string | null): Promise<MemberBuild> {
  const row = await readableRow(slug, userId);
  const saved = await savedSet(userId, [row.id]);
  return toMember(row, userId, saved.has(row.id));
}

/* ------------------------------------------------------------------ */
/*  Writes                                                             */
/* ------------------------------------------------------------------ */

export interface CreateOptions {
  source: BuildSource;
  visibility?: BuildVisibility;
  gameBuildId?: number | null;
  gameVersion?: number | null;
  forkOfId?: string | null;
}

export async function createBuild(userId: string, raw: unknown, opts: CreateOptions): Promise<MemberBuild> {
  const draft = await checked(raw);
  const owned = await prisma.deadlockBuild.count({ where: { ownerId: userId } });
  if (owned >= MAX_BUILDS_PER_MEMBER) throw new BuildError('LIMIT', 409);
  const slug = await uniqueSlug();
  const row = await prisma.$transaction(async (tx) => {
    if (opts.forkOfId) {
      await tx.deadlockBuild.update({ where: { id: opts.forkOfId }, data: { forkCount: { increment: 1 } } });
    }
    return tx.deadlockBuild.create({
      data: {
        ownerId: userId,
        slug,
        heroId: draft.heroId,
        name: draft.name,
        description: draft.description,
        phases: draft.phases as unknown as Prisma.InputJsonValue,
        abilityOrder: draft.abilityOrder.map(BigInt),
        itemIds: buildItemIds(draft).map(BigInt),
        visibility: opts.visibility ?? 'PRIVATE',
        source: opts.source,
        gameBuildId: opts.gameBuildId ?? null,
        gameVersion: opts.gameVersion ?? null,
        forkOfId: opts.forkOfId ?? null,
      },
      include,
    });
  });
  screen(row, draft);
  return toMember(row, userId, false);
}

export interface BuildUpdate {
  draft?: unknown;
  visibility?: BuildVisibility;
}

export async function updateBuild(userId: string, slug: string, change: BuildUpdate): Promise<MemberBuild> {
  const row = await ownedRow(slug, userId);
  const draft = change.draft !== undefined ? await checked(change.draft) : null;
  // A removed build stays private and keeps its name and text; its owner may still change its items.
  if (
    row.moderatedAt &&
    ((change.visibility !== undefined && change.visibility !== 'PRIVATE') ||
      (draft &&
        (draft.name !== row.name ||
          draft.description !== row.description ||
          memberText(draft) !==
            memberText({ name: row.name, description: row.description, phases: phasesOf(row.phases) }))))
  ) {
    throw new BuildError('REMOVED', 403);
  }
  const updated = await prisma.deadlockBuild.update({
    where: { id: row.id },
    data: {
      ...(draft
        ? {
            heroId: draft.heroId,
            name: draft.name,
            description: draft.description,
            phases: draft.phases as unknown as Prisma.InputJsonValue,
            abilityOrder: draft.abilityOrder.map(BigInt),
            itemIds: buildItemIds(draft).map(BigInt),
          }
        : {}),
      ...(change.visibility !== undefined ? { visibility: change.visibility } : {}),
    },
    include,
  });
  const wasHidden = row.visibility === 'PRIVATE';
  if (draft || (wasHidden && updated.visibility !== 'PRIVATE')) {
    screen(
      updated,
      draft ?? { name: updated.name, description: updated.description, phases: phasesOf(updated.phases) },
    );
  }
  const saved = await savedSet(userId, [updated.id]);
  return toMember(updated, userId, saved.has(updated.id));
}

export async function deleteBuild(userId: string, slug: string): Promise<void> {
  const row = await ownedRow(slug, userId);
  await prisma.$transaction(async (tx) => {
    if (row.forkOfId) {
      await tx.deadlockBuild.updateMany({
        where: { id: row.forkOfId, forkCount: { gt: 0 } },
        data: { forkCount: { decrement: 1 } },
      });
    }
    await tx.deadlockBuild.delete({ where: { id: row.id } });
  });
}

/** A private copy of a build the member can read, counted on the original. Nobody copies a removed build. */
export async function forkBuild(userId: string, slug: string): Promise<MemberBuild> {
  const src = await readableRow(slug, userId);
  if (src.moderatedAt) throw new BuildError('REMOVED', 403);
  return createBuild(
    userId,
    {
      heroId: src.heroId,
      name: src.name,
      description: src.description,
      phases: phasesOf(src.phases),
      abilityOrder: src.abilityOrder.map(Number),
    },
    {
      source: src.source as BuildSource,
      gameBuildId: src.gameBuildId,
      gameVersion: src.gameVersion,
      forkOfId: src.ownerId === userId ? null : src.id,
    },
  );
}

/** Save or unsave someone's build; returns the new state and count. */
export async function toggleSave(userId: string, slug: string): Promise<{ saved: boolean; saveCount: number }> {
  const row = await readableRow(slug, userId);
  if (row.moderatedAt) throw new BuildError('REMOVED', 403);
  return prisma.$transaction(async (tx) => {
    const key = { userId_buildId: { userId, buildId: row.id } };
    if (await tx.deadlockBuildSave.findUnique({ where: key })) {
      await tx.deadlockBuildSave.delete({ where: key });
      const u = await tx.deadlockBuild.update({
        where: { id: row.id },
        data: { saveCount: { decrement: 1 } },
        select: { saveCount: true },
      });
      return { saved: false, saveCount: Math.max(0, u.saveCount) };
    }
    await tx.deadlockBuildSave.create({ data: { userId, buildId: row.id } });
    const u = await tx.deadlockBuild.update({
      where: { id: row.id },
      data: { saveCount: { increment: 1 } },
      select: { saveCount: true },
    });
    return { saved: true, saveCount: u.saveCount };
  });
}

/* ------------------------------------------------------------------ */
/*  Imports                                                            */
/* ------------------------------------------------------------------ */

/** An in-game build's latest version, from the community API's store of builds. */
function fetchGameBuild(buildId: number): Promise<unknown | null> {
  return cached(
    `deadlock:game-build:v1:${buildId}`,
    10 * 60_000,
    async () => {
      const rows = rowsOf(await getJson<unknown>(`/v1/builds?build_id=${buildId}&only_latest=true&limit=1`, 15_000));
      return rows[0] ?? null;
    },
    { shouldCache: (v) => v != null },
  );
}

/** Import a share code, an in-game build id or a link to a build here, as a private build of the member's. */
export async function importBuild(userId: string, input: ImportInput): Promise<MemberBuild> {
  if (input.kind === 'site') return forkBuild(userId, input.slug);
  if (input.kind === 'code') {
    const raw = decodeShareCode(input.code);
    if (!raw) throw new BuildError('NOT_FOUND', 404);
    return createBuild(userId, raw, { source: 'code' });
  }
  let entry: unknown;
  try {
    entry = await fetchGameBuild(input.buildId);
  } catch (err) {
    if (err instanceof UpstreamError && err.status === 404) throw new BuildError('NOT_FOUND', 404);
    throw new BuildError('UPSTREAM', 502);
  }
  const game = entry ? gameBuildToDraft(entry) : null;
  if (!game) throw new BuildError('NOT_FOUND', 404);
  return createBuild(userId, game.draft, {
    source: 'game',
    gameBuildId: game.gameBuildId,
    gameVersion: game.gameVersion,
  });
}

/** The member's Deadlock account, from a Steam sign-in linked to their RMH account, or null. */
export async function linkedAccountId(userId: string): Promise<number | null> {
  // The provider id the Steam sign-in stores (`STEAM_PROVIDER_ID` in lib/auth/steam.server.ts, which pulls in the
  // auth stack, so it is written out here).
  const account = await prisma.account.findFirst({
    where: { userId, providerId: 'steam' },
    select: { accountId: true },
  });
  return account ? steam64ToAccountId(account.accountId) : null;
}

/** The builds the member published in the game, when their Steam account is linked; one click imports each. */
export async function listGameBuildsOf(userId: string): Promise<{ accountId: number | null; builds: HeroBuild[] }> {
  const accountId = await linkedAccountId(userId);
  if (!accountId) return { accountId: null, builds: [] };
  const builds = await cached(`deadlock:author-builds:v1:${accountId}`, 10 * 60_000, async () =>
    rowsOf(await getJson<unknown>(`/v1/builds?author_id=${accountId}&only_latest=true&limit=50`, 15_000))
      .map(toBuild)
      .filter((b): b is HeroBuild => b !== null),
  );
  return { accountId, builds };
}
