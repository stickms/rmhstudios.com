/** Helpers the tracker's endpoints share. Server-only. */
import { refusalBody } from '@/lib/errors/codes';
import { isAccountId } from '@/lib/steam/ids';
import { UpstreamError } from '@features/deadlock/engine/upstream.server';
import { BuildError, MAX_BUILDS_PER_MEMBER } from '@features/deadlock/engine/builds.server';

export function accountParam(raw: string | undefined): number | null {
  if (!raw || !/^\d{1,10}$/.test(raw)) return null;
  const n = Number(raw);
  return isAccountId(n) ? n : null;
}

export const notFound = () => Response.json(refusalBody('NOT_FOUND'), { status: 404 });
export const badAccount = () => Response.json(refusalBody('DEADLOCK_ACCOUNT_UNREADABLE'), { status: 400 });

/** Run a read that may reach the community API; an upstream failure becomes a 503 the page can explain. */
export async function upstream<T>(fn: () => Promise<T>): Promise<T | Response> {
  try {
    return await fn();
  } catch (err) {
    if (err instanceof UpstreamError) {
      return Response.json(refusalBody('DEADLOCK_UPSTREAM_UNAVAILABLE'), { status: 503 });
    }
    throw err;
  }
}

/** A build store refusal as the response the pages explain. */
export function buildRefusal(code: string): Response {
  switch (code) {
    case 'hero':
      return Response.json(refusalBody('DEADLOCK_BUILD_NO_HERO'), { status: 400 });
    case 'name':
      return Response.json(refusalBody('DEADLOCK_BUILD_NO_NAME'), { status: 400 });
    case 'items':
      return Response.json(refusalBody('DEADLOCK_BUILD_NO_ITEMS'), { status: 400 });
    case 'LIMIT':
      return Response.json(refusalBody('DEADLOCK_BUILD_LIMIT', { max: MAX_BUILDS_PER_MEMBER }), { status: 409 });
    case 'NOT_OWNER':
      return Response.json(refusalBody('FORBIDDEN'), { status: 403 });
    case 'REMOVED':
      return Response.json(refusalBody('GAME_CONTENT_REMOVED_BY_MODERATOR'), { status: 403 });
    case 'UPSTREAM':
      return Response.json(refusalBody('DEADLOCK_UPSTREAM_UNAVAILABLE'), { status: 503 });
    default:
      return Response.json(refusalBody('DEADLOCK_BUILD_NOT_FOUND'), { status: 404 });
  }
}

/** Run a build store call; a `BuildError` becomes its refusal. */
export async function buildCall<T>(fn: () => Promise<T>): Promise<T | Response> {
  try {
    return await fn();
  } catch (err) {
    if (err instanceof BuildError) return buildRefusal(err.code);
    throw err;
  }
}
