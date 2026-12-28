import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import * as C from '@/lib/user-builds.contract';
/**
 * Build Like API
 * POST /api/user-builds/[id]/like - Toggle like
 */

import { auth } from '@/lib/auth';
import { refuseIfBanned } from '@/lib/api/handler.server';
import { db } from '@/lib/db.server';
import { rateLimit, getClientIp } from '@/lib/rate-limit';

export const route = apiRoute('/api/user-builds/$id/like', {
  POST: implement(C.likeUserBuildApi, { auth: 'none' }, async ({ request, params }) => {
    const { id } = params;

    // Check auth
    const session = await auth.api.getSession({ headers: request.headers });
    if (!session) {
      return Response.json({ error: 'Unauthorized' }, { status: 401 });
    }
    const suspended = refuseIfBanned(request, session.user);
    if (suspended) return suspended;

    // Rate limit: 100 likes per minute
    const ip = getClientIp(request);
    const { allowed, retryAfter } = rateLimit(ip, {
      limit: 100,
      windowMs: 60 * 1000,
      prefix: 'build-like',
    });
    if (!allowed) {
      return Response.json(
        { error: 'Too many requests' },
        { status: 429, headers: { 'Retry-After': String(retryAfter) } },
      );
    }

    // Find build
    const build = await db.userBuild.findUnique({
      where: { id },
      select: { id: true, visibility: true },
    });

    if (!build) {
      return Response.json({ error: 'Build not found' }, { status: 404 });
    }

    // Check if build is accessible
    if (build.visibility === 'PRIVATE') {
      return Response.json({ error: 'Build not found' }, { status: 404 });
    }

    // Check existing like
    const existingLike = await db.buildLike.findUnique({
      where: { buildId_userId: { buildId: id, userId: session.user.id } },
    });

    let liked: boolean;

    if (existingLike) {
      // Unlike
      await db.$transaction([
        db.buildLike.delete({ where: { id: existingLike.id } }),
        db.userBuild.update({
          where: { id },
          data: { likeCount: { decrement: 1 } },
        }),
      ]);
      liked = false;
    } else {
      // Like
      await db.$transaction([
        db.buildLike.create({
          data: { buildId: id, userId: session.user.id },
        }),
        db.userBuild.update({
          where: { id },
          data: { likeCount: { increment: 1 } },
        }),
      ]);
      liked = true;
    }

    // Get updated count
    const updatedBuild = await db.userBuild.findUnique({
      where: { id },
      select: { likeCount: true },
    });

    return Response.json({
      liked,
      likeCount: updatedBuild?.likeCount ?? 0,
    });
  }),
});
