/** Helpers the tracker's endpoints share. Server-only. */
import { refusalBody } from '@/lib/errors/codes';
import { isAccountId } from '@features/deadlock/engine/ids';
import { UpstreamError } from '@features/deadlock/engine/upstream.server';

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
