import type { LucideIcon } from 'lucide-react';
import { UserAvatar } from '@/components/ui/UserAvatar';
import { useFreshUser } from '@/stores/userDisplayStore';

/** The picture at the start of an inbox row (a conversation, a notification): 40px, a circle (K11). */
const SIZE = 40;

interface InboxPerson {
  id: string;
  name?: string | null;
  handle?: string | null;
  username?: string | null;
  image?: string | null;
}

/**
 * The picture at the start of an inbox row: the person's avatar beside each conversation in Messages and each
 * notification in Notifications (owner, 2026-11-14: "In private messages show user avatars in both notifications and in
 * the dm list"). It reads the freshest picture the client knows (userDisplayStore), so a changed avatar shows without a
 * refetch.
 *
 * A row with no person (Saved Messages, a system notification) passes `icon` instead and gets a placeholder face on the
 * pool (`.lq-initials`) holding that icon, so every row's text starts at the same place.
 *
 * The name beside it is the row's accessible name, so the picture is decorative (empty alt).
 */
export function InboxAvatar({
  person,
  icon: Icon,
  glyph: Glyph,
}: {
  person?: InboxPerson | null;
  icon?: LucideIcon;
  /** A notification's kind as a 20px badge on the face's foot (decoration: the row's words carry the kind too). */
  glyph?: LucideIcon;
}) {
  const fresh = useFreshUser(person) ?? person;
  if (!fresh) {
    return (
      <span
        aria-hidden
        data-slot="inbox-avatar"
        className="lq-initials size-10 text-site-text-muted"
      >
        {Icon && <Icon className="size-4" />}
      </span>
    );
  }
  const name = fresh.name || fresh.handle || fresh.username || undefined;
  const face = <UserAvatar src={fresh.image} alt="" size={SIZE} fallbackName={name} fallback="initials" />;
  if (!Glyph) return face;
  return (
    <span className="lq-inbox-face">
      {face}
      <span className="lq-inbox-face__glyph" aria-hidden>
        <Glyph />
      </span>
    </span>
  );
}
