/**
 * RmhTube — Shared Utility Functions
 */

import { customAlphabet } from '@/lib/toolbox/ids';
import { formatClockSeconds } from '../core/format';
import { ROOM_CODE_LENGTH, ROOM_CODE_ALPHABET } from './constants';

const generateCode = customAlphabet(ROOM_CODE_ALPHABET, ROOM_CODE_LENGTH);

/**
 * Sanitize a raw string input by trimming, stripping HTML chars,
 * and truncating to maxLength.
 */
export function sanitizeString(raw: unknown, maxLength: number): string {
  if (typeof raw !== 'string') return '';
  return raw
    .trim()
    .replace(/[<>&"']/g, '')
    .slice(0, maxLength);
}

/**
 * Generate a 6-character room code.
 */
export function generateRoomCode(): string {
  return generateCode();
}

/**
 * Format seconds into mm:ss or h:mm:ss.
 */
export function formatDuration(seconds: number | null): string {
  if (seconds == null || seconds < 0) return '--:--';
  return formatClockSeconds(seconds, {
    hours: true,
  });
}

/**
 * Format a timestamp as a relative time string.
 */
export function formatRelativeTime(timestamp: number): string {
  const now = Date.now();
  const diff = now - timestamp;
  const seconds = Math.floor(diff / 1000);

  if (seconds < 10) return 'just now';
  if (seconds < 60) return `${seconds}s`;
  const minutes = Math.floor(seconds / 60);
  if (minutes < 60) return `${minutes}m`;
  const hours = Math.floor(minutes / 60);
  if (hours < 24) return `${hours}h`;
  const date = new Date(timestamp);
  return date.toLocaleDateString(undefined, {
    month: 'short',
    day: 'numeric',
  });
}

/**
 * Format seconds into a human-readable total duration string.
 */
export function formatTotalDuration(totalSeconds: number): string {
  if (totalSeconds <= 0) return '< 1m';
  const h = Math.floor(totalSeconds / 3600);
  const m = Math.floor((totalSeconds % 3600) / 60);
  if (h > 0) return `${h}h ${m}m`;
  return `${m}m`;
}

/**
 * s14-20: the message the composer is replying to, or null once it is no longer in the room (a moderator removed it).
 * The composer sends `replyToId` only for a target this returns, so a reply never names a message that is gone.
 */
export function liveReplyTarget<T extends { id: string }>(
  target: T | null,
  chat: readonly { id: string }[] | undefined,
): T | null {
  if (!target || !chat) return null;
  return chat.some((m) => m.id === target.id) ? target : null;
}
