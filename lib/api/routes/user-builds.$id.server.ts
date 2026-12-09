import { isTrackableTitle } from '@/lib/games/route-match';
import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import * as C from '@/lib/user-builds.contract';
/**
 * Single Build API
 * GET /api/user-builds/[id] - Get a build by ID or slug
 * PATCH /api/user-builds/[id] - Update a build
 * DELETE /api/user-builds/[id] - Delete a build
 *
 * Supports both session auth and CLI token auth via X-RMHCode-Token header
 */

import { auth } from '@/lib/auth';
import { prisma } from '@/lib/prisma.server';
import { rateLimit, getClientIp } from '@/lib/rate-limit';
import { updateBuildSchema, adminUpdateBuildSchema } from '@/lib/user-builds-schema';
import { userDisplaySelect, resolveUser } from '@/lib/user-display';
import { findBuild, projectBuildDetail } from '@/lib/user-builds-detail.server';
import { getAuthenticatedUser } from '@/lib/rmhcode-auth';
import { getActiveBan, logAdminAction } from '@/lib/admin-audit.server';
import { refusalBody } from '@/lib/errors/codes';
import { buildImageUrls, claimCoverUpload, releaseUploadedImage } from '@/lib/builds/screenshots.server';

export const route = apiRoute('/api/user-builds/$id', {
  GET: implement(C.getUserBuildApi, { auth: 'none' }, async ({ request, params }) => {
    const { id } = params;

    let currentUserId: string | null = null;
    let isAdmin = false;
    try {
      const session = await auth.api.getSession({ headers: request.headers });
      currentUserId = session?.user?.id ?? null;
      isAdmin = !!(session?.user as any)?.isAdmin;
    } catch {
      // Not logged in
    }

    const build = await findBuild(id);

    if (!build) {
      return Response.json({ error: 'Build not found' }, { status: 404 });
    }

    // Check visibility
    const isOwner = currentUserId === build.userId || isAdmin;
    if (!isOwner) {
      if (build.visibility === 'PRIVATE') {
        return Response.json({ error: 'Build not found' }, { status: 404 });
      }
    }

    // Check if user liked this build
    let liked = false;
    if (currentUserId) {
      const like = await prisma.buildLike.findUnique({
        where: { buildId_userId: { buildId: build.id, userId: currentUserId } },
      });
      liked = !!like;
    }

    // Marketplace gating: paid builds hide readme/repo/demo until unlocked.
    const price = build.price ?? 0;
    let unlocked = isOwner || price <= 0;
    if (!unlocked && currentUserId) {
      const u = await prisma.buildUnlock.findUnique({
        where: { userId_buildId: { userId: currentUserId, buildId: build.id } },
        select: { id: true },
      });
      unlocked = !!u;
    }
    // Shared with the `/builds/$slug` loader, which
    // reads in-process rather than looping back through this endpoint — one
    // projection so the two paths cannot drift apart.
    return Response.json(projectBuildDetail(build, { isOwner, liked, unlocked }));
  }),
  PATCH: implement(C.updateUserBuildApi, { auth: 'none' }, async ({ request, params }) => {
    const { id } = params;

    // Check auth - support both session and CLI token
    let userId: string | null = null;

    const session = await auth.api.getSession({ headers: request.headers }).catch(() => null);
    if (session) {
      userId = session.user.id;
    } else {
      const user = await getAuthenticatedUser(request, null);
      if (user) {
        userId = user.id;
      }
    }

    if (!userId) {
      return Response.json({ error: 'Unauthorized' }, { status: 401 });
    }
    // `auth: 'none'` (the CLI token path) means the wrapper's site-ban gate never sees
    // this caller, so a banned account is refused here before it can edit what is public.
    if (await getActiveBan(userId)) {
      return Response.json(refusalBody('ACCOUNT_SUSPENDED'), { status: 403 });
    }

    // Rate limit: 20 updates per hour
    const ip = getClientIp(request);
    const { allowed, retryAfter } = rateLimit(ip, {
      limit: 20,
      windowMs: 60 * 60 * 1000,
      prefix: 'build-update',
    });
    if (!allowed) {
      return Response.json(
        { error: 'Too many updates. Please try again later.' },
        { status: 429, headers: { 'Retry-After': String(retryAfter) } },
      );
    }

    // Find build
    const build = await findBuild(id);
    if (!build) {
      return Response.json({ error: 'Build not found' }, { status: 404 });
    }

    // Check ownership
    if (build.userId !== userId && !(session?.user as any)?.isAdmin) {
      return Response.json({ error: 'Unauthorized' }, { status: 403 });
    }

    // Parse and validate - use admin schema if admin
    const isAdmin = !!(session?.user as any)?.isAdmin;
    const body = await request.json();
    const schema = isAdmin ? adminUpdateBuildSchema : updateBuildSchema;
    const parsed = schema.safeParse(body);
    if (!parsed.success) {
      return Response.json(
        { error: parsed.error.issues[0]?.message ?? 'Invalid input' },
        { status: 400 },
      );
    }
    const { tags, ...updateData } = parsed.data;
    // Prepare update data
    const data: Record<string, unknown> = { ...updateData };

    // Handle admin-only fields
    if (isAdmin) {
      const adminData = parsed.data as any;
      if (adminData.isCurated !== undefined) data.isCurated = adminData.isCurated;
      if (adminData.featured !== undefined) data.featured = adminData.featured;
      if (adminData.userId !== undefined) data.userId = adminData.userId;
      if (adminData.position !== undefined) data.position = adminData.position;
    }

    // A build made for a title must name one the catalog has; '' clears it.
    if (typeof data.gameId === 'string' && data.gameId !== '' && !isTrackableTitle(data.gameId)) {
      return Response.json({ error: 'Unknown game' }, { status: 400 });
    }
    if (data.gameId === '') data.gameId = null;

    // Clean up empty URLs
    if (data.repoUrl === '') data.repoUrl = null;
    if (data.demoUrl === '') data.demoUrl = null;
    if (data.thumbnailUrl === '') data.thumbnailUrl = null;
    if (data.thumbnailAlt !== undefined) data.thumbnailAlt = String(data.thumbnailAlt).trim() || null;
    // Normalize marketplace price: 0/undefined → free (null).
    if (data.price !== undefined) data.price = (data.price as number) > 0 ? data.price : null;

    // Update build and tags
    const updated = await prisma.$transaction(async (tx) => {
      const result = await tx.userBuild.update({
        where: { id: build.id },
        data,
        include: {
          user: { select: userDisplaySelect },
          category: {
            select: { id: true, name: true, slug: true, color: true, iconName: true },
          },
        },
      });

      // Update tags if provided
      if (tags !== undefined) {
        await tx.buildTag.deleteMany({ where: { buildId: build.id } });
        if (tags.length > 0) {
          await tx.buildTag.createMany({
            data: tags.map((name: string) => ({
              buildId: build.id,
              name: name.toLowerCase(),
            })),
          });
        }
      }

      return result;
    });

    // Record admin moderation (editing a build the admin doesn't own).
    if (isAdmin && build.userId !== userId) {
      await logAdminAction(userId, 'user-build.edit', {
        targetType: 'UserBuild',
        targetId: build.id,
        detail: `author:${build.userId}`,
      });
    }

    // s07-17: an uploaded cover is kept by the media sweep once saved, and the one it replaces is deleted.
    if (data.thumbnailUrl !== undefined && data.thumbnailUrl !== build.thumbnailUrl) {
      await claimCoverUpload(updated.thumbnailUrl, build.userId).catch(() => {});
      await releaseUploadedImage(build.thumbnailUrl, build.userId).catch(() => {});
    }

    // Fetch updated tags
    const buildTags = await prisma.buildTag.findMany({
      where: { buildId: build.id },
      select: { name: true },
    });

    return Response.json({
      id: updated.id,
      slug: updated.slug,
      title: updated.title,
      description: updated.description,
      thumbnailUrl: updated.thumbnailUrl,
      thumbnailAlt: updated.thumbnailAlt,
      repoUrl: updated.repoUrl,
      demoUrl: updated.demoUrl,
      visibility: updated.visibility,
      technologies: updated.technologies,
      gameId: updated.gameId,
      createdAt: updated.createdAt.toISOString(),
      publishedAt: updated.publishedAt?.toISOString() ?? null,
      user: resolveUser(updated.user),
      category: updated.category,
      tags: buildTags.map((t) => t.name),
    });
  }),
  DELETE: implement(C.deleteUserBuildApi, { auth: 'none' }, async ({ request, params }) => {
    const { id } = params;

    // Check auth - support both session and CLI token
    let userId: string | null = null;

    const session = await auth.api.getSession({ headers: request.headers }).catch(() => null);
    if (session) {
      userId = session.user.id;
    } else {
      const user = await getAuthenticatedUser(request, null);
      if (user) {
        userId = user.id;
      }
    }

    if (!userId) {
      return Response.json({ error: 'Unauthorized' }, { status: 401 });
    }

    // Find build
    const build = await findBuild(id);
    if (!build) {
      return Response.json({ error: 'Build not found' }, { status: 404 });
    }

    // Check ownership
    const isAdmin = !!(session?.user as any)?.isAdmin;
    if (build.userId !== userId && !isAdmin) {
      return Response.json({ error: 'Unauthorized' }, { status: 403 });
    }

    // s07-17: the cover and screenshots are uploads of the owner's; their objects go with the build.
    const imageUrls = await buildImageUrls(build.id).catch(() => [] as string[]);

    // Delete build (cascade deletes tags, likes, comments, views, screenshots)
    await prisma.userBuild.delete({ where: { id: build.id } });
    await Promise.all(imageUrls.map((url) => releaseUploadedImage(url, build.userId).catch(() => {})));

    // Record admin moderation (deleting a build the admin doesn't own).
    if (isAdmin && build.userId !== userId) {
      await logAdminAction(userId, 'user-build.delete', {
        targetType: 'UserBuild',
        targetId: build.id,
        detail: `author:${build.userId}`,
      });
    }

    return Response.json({ success: true });
  }),
});
