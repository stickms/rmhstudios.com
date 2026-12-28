import { refusalBody } from '@/lib/errors/codes';
import { createFileRoute } from '@tanstack/react-router';
/**
 * Build View API
 * POST /api/user-builds/[id]/view - Record a view
 */

import { auth } from '@/lib/auth';
import { db } from '@/lib/db.server';
import { rateLimit, getClientIp } from '@/lib/rate-limit';
import { hashIp } from '@/lib/hash-ip.server';

type RouteParams = { params: Promise<{ id: string }> };

export const Route = createFileRoute('/api/user-builds/$id/view')({
  server: {
    handlers: {
  POST: async ({ request, params }) => {
  const ip = getClientIp(request);
  const { allowed } = rateLimit(ip, { limit: 30, windowMs: 60_000, prefix: "build-view" });
  if (!allowed) return new Response(JSON.stringify({ error: "Rate limited" }), { status: 429 });

  try {
    const { id } = params;

    // Get current user session (optional)
    let userId: string | null = null;
    try {
      const session = await auth.api.getSession({ headers: request.headers });
      userId = session?.user?.id ?? null;
    } catch {
      // Not logged in
    }

    // Find build
    const build = await db.userBuild.findUnique({
      where: { id },
      select: { id: true, visibility: true, userId: true, isCurated: true },
    });

    if (!build) {
      return Response.json({ ...refusalBody('BUILD_NOT_FOUND') }, { status: 404 });
    }

    // Check if build is accessible
    if (build.visibility === 'PRIVATE') {
      return Response.json({ ...refusalBody('BUILD_NOT_FOUND') }, { status: 404 });
    }

    // For curated builds, increment every time without creating a BuildView record
    if (build.isCurated) {
      const updatedBuild = await db.userBuild.update({
        where: { id },
        data: { viewCount: { increment: 1 } },
        select: { viewCount: true },
      });
      return Response.json({
        success: true,
        viewCount: updatedBuild.viewCount,
      });
    }

    // Don't count views from the owner (for non-curated builds)
    if (userId === build.userId) {
      return Response.json({ success: true, viewCount: -1 });
    }

    // Get IP hash for anonymous users
    const ip = getClientIp(request);
    const ipHash = userId ? null : hashIp(ip).slice(0, 32);

    // Check for existing view
    let existingView = null;
    if (userId) {
      existingView = await db.buildView.findUnique({
        where: { buildId_userId: { buildId: id, userId } },
      });
    } else if (ipHash) {
      existingView = await db.buildView.findUnique({
        where: { buildId_ipHash: { buildId: id, ipHash } },
      });
    }

    // Only count new views
    if (!existingView) {
      await db.$transaction([
        db.buildView.create({
          data: {
            buildId: id,
            userId: userId || null,
            ipHash: userId ? null : ipHash,
          },
        }),
        db.userBuild.update({
          where: { id },
          data: { viewCount: { increment: 1 } },
        }),
      ]);
    }

    // Get updated count
    const updatedBuild = await db.userBuild.findUnique({
      where: { id },
      select: { viewCount: true },
    });

    return Response.json({
      success: true,
      viewCount: updatedBuild?.viewCount ?? 0,
    });
  } catch (error) {
    console.error('Build view error:', error);
    return Response.json({ error: 'Internal Server Error' }, { status: 500 });
  }
},
    },
  },
});
