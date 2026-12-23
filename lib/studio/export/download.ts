/** Client-side file helpers for the exports. Nothing here uploads. */

export { downloadBlob, safeFileName } from '@/lib/shared/download';

/** `m:ss` for a length in seconds. */
export function formatClock(seconds: number): string {
  const total = Math.max(0, Math.round(seconds));
  const m = Math.floor(total / 60);
  const s = total % 60;
  return `${m}:${String(s).padStart(2, '0')}`;
}
