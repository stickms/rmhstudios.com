/** A player's name as the rest of the site shows it: the one they chose to display, else the account's. */
import { resolveUserDisplay, userChipSelect } from '@/lib/user-display';

export const PERSON = { ...userChipSelect, profile: { select: { displayName: true } } } as const;

export function nameOf(user: Parameters<typeof resolveUserDisplay>[0] | null | undefined): string {
  return (user && resolveUserDisplay(user).name) || 'Somebody';
}
