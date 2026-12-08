import { Link, useNavigate } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { CalendarCheck } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { MenuItem } from '@/components/ui/menu';

/**
 * "Find a time" — starts an availability poll attached to a group chat or a
 * community. The poll form (and everything heavy) lives on /when, so mounting
 * this adds one link to the page it sits on.
 */
export function FindATimeLink({
  groupChatId,
  communityId,
  variant = 'icon',
}: {
  groupChatId?: string;
  communityId?: string;
  variant?: 'icon' | 'button';
}) {
  const { t } = useTranslation('f-calendar');
  const label = t('find-a-time', { defaultValue: 'Find a time' });
  const search = groupChatId ? { groupChatId } : { communityId };
  if (variant === 'button') {
    return (
      <Link to="/when" search={search}>
        <Button size="sm" variant="default">
          <CalendarCheck /> {label}
        </Button>
      </Link>
    );
  }
  return (
    <Link
      to="/when"
      search={search}
      aria-label={label}
      title={label}
      className="flex size-11 items-center justify-center rounded-full text-site-text-muted hover:bg-site-surface-hover hover:text-site-text focus-visible:ring-2 focus-visible:ring-site-accent"
    >
      <CalendarCheck className="size-5" aria-hidden />
    </Link>
  );
}

/** "Find a time" as a row of an `AnchoredMenu` (the community head's "More" menu). */
export function FindATimeMenuItem({ communityId }: { communityId: string }) {
  const { t } = useTranslation('f-calendar');
  const navigate = useNavigate();
  return (
    <MenuItem icon={CalendarCheck} onSelect={() => void navigate({ to: '/when', search: { communityId } })}>
      {t('find-a-time', { defaultValue: 'Find a time' })}
    </MenuItem>
  );
}
