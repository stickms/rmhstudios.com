/**
 * Web Push sending. Best-effort by design: push must never break the action
 * that produced a notification, and the whole feature degrades to a no-op
 * when VAPID keys are not configured (see .env.example).
 *
 * Generate keys once with: npx web-push generate-vapid-keys
 */

// Named imports: web-push 4 is ESM-only with no default export.
import { sendNotification, setVapidDetails } from 'web-push';
import { prisma } from '@/lib/prisma.server';
import type { NotificationType } from '@/lib/db/schema/tables';
import { isAllowedPushEndpoint } from '@/lib/push/push-endpoint';

/** web-push's socket idle timeout for one send. */
const PUSH_SOCKET_TIMEOUT_MS = 10_000;
/**
 * Hard ceiling on one send, however the push service behaves. web-push takes no AbortSignal and its idle timeout
 * resets on every chunk, so this is what stops one slow subscription from holding up the caller (the held-notification
 * flush and the streak sweep await these sends).
 */
const PUSH_SEND_DEADLINE_MS = 15_000;

class PushDeadlineError extends Error {
  constructor() {
    super('Push send deadline exceeded');
    this.name = 'PushDeadlineError';
  }
}

function withDeadline<T>(work: Promise<T>, ms: number): Promise<T> {
  let timer: ReturnType<typeof setTimeout> | undefined;
  const deadline = new Promise<never>((_, reject) => {
    timer = setTimeout(() => reject(new PushDeadlineError()), ms);
  });
  return Promise.race([work, deadline]).finally(() => clearTimeout(timer));
}

let configured: boolean | null = null;

/** Configure web-push from env exactly once. Returns whether push is usable. */
export function pushConfigured(): boolean {
  if (configured !== null) return configured;
  const publicKey = process.env.VAPID_PUBLIC_KEY;
  const privateKey = process.env.VAPID_PRIVATE_KEY;
  if (!publicKey || !privateKey) {
    configured = false;
    return configured;
  }
  try {
    setVapidDetails(
      process.env.VAPID_SUBJECT || 'mailto:admin@rmhstudios.com',
      publicKey,
      privateKey
    );
    configured = true;
  } catch (err) {
    console.error('[push] invalid VAPID configuration:', err);
    configured = false;
  }
  return configured;
}

export interface PushPayload {
  title: string;
  body?: string;
  url?: string;
  /** Coalesces notifications with the same tag on the device. */
  tag?: string;
  /**
   * The `Notification` row this push mirrors. Present only when there IS a
   * row — it is what an action button acts on (`/api/push/action`).
   */
  nid?: string;
  /** Up to two buttons (every browser caps visible actions at two). */
  actions?: PushAction[];
}

/**
 * What a notification button does (plan U6). The server never trusts the
 * worker for a target: the route re-reads the notification row and derives
 * the post / user from it, so the only thing the device chooses is the verb.
 */
export type PushActionId = 'like' | 'follow-back' | 'mark-read';

export interface PushAction {
  action: PushActionId;
  title: string;
}

const ACTION_TITLES: Record<PushActionId, string> = {
  like: 'Like',
  'follow-back': 'Follow back',
  'mark-read': 'Mark as read',
};

/**
 * The buttons a notification offers. Only verbs that are safe to do blind
 * (idempotent, reversible, scoped to the recipient) — never a reply, which
 * needs the page, and never anything destructive.
 */
export function pushActionsFor(type: NotificationType, entityType?: string | null): PushAction[] {
  const verbs: PushActionId[] = [];
  // Only a mention points at someone ELSE's post. COMMENT / LIKE / REPOST rows
  // carry the recipient's own post id, and liking your own post is not a reply.
  if (type === 'MENTION' && entityType === 'rmhark') verbs.push('like');
  if (type === 'FOLLOW' && entityType === 'user') verbs.push('follow-back');
  verbs.push('mark-read');
  return verbs.slice(0, 2).map((action) => ({ action, title: ACTION_TITLES[action] }));
}

/**
 * Send a push message to every subscription a user has. Dead subscriptions
 * (push service answered 404/410) are deleted as we go.
 */
export async function sendPushToUser(userId: string, payload: PushPayload): Promise<void> {
  if (!pushConfigured()) return;
  try {
    const subs = await prisma.pushSubscription.findMany({
      where: { userId },
      select: { id: true, endpoint: true, p256dh: true, auth: true },
    });
    if (subs.length === 0) return;

    const body = JSON.stringify(payload);
    await Promise.all(
      subs.map(async (sub) => {
        // A row stored before the endpoint check (or written around it) is never sent to: web-push would connect to
        // whatever host it names. Skipped rather than deleted, so a push service added to the list later still works.
        if (!isAllowedPushEndpoint(sub.endpoint)) return;
        try {
          await withDeadline(
            sendNotification(
              { endpoint: sub.endpoint, keys: { p256dh: sub.p256dh, auth: sub.auth } },
              body,
              { TTL: 60 * 60 * 24, timeout: PUSH_SOCKET_TIMEOUT_MS }
            ),
            PUSH_SEND_DEADLINE_MS
          );
        } catch (err) {
          const status = (err as { statusCode?: number }).statusCode;
          if (status === 404 || status === 410) {
            await prisma.pushSubscription.delete({ where: { id: sub.id } }).catch(() => {});
          } else {
            console.error('[push] send failed:', status ?? err);
          }
        }
      })
    );
  } catch (err) {
    console.error('[push] sendPushToUser failed:', err);
  }
}

const TYPE_TITLES: Record<NotificationType, string> = {
  LIKE: 'New like',
  COMMENT: 'New comment',
  REPLY: 'New reply',
  FOLLOW: 'New follower',
  MENTION: 'You were mentioned',
  REPOST: 'New repost',
  SYSTEM: 'RMH Studios',
};

/** Title line for a push mirroring an in-app notification. */
export function pushTitleFor(type: NotificationType): string {
  return TYPE_TITLES[type] ?? 'RMH Studios';
}
