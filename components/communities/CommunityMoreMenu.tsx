import { useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { MoreHorizontal } from 'lucide-react';
import { AnchoredMenu } from '@/components/ui/anchored-menu';
import { Button } from '@/components/ui/button';
import { MenuSeparator } from '@/components/ui/menu';
import { WatchMenuItems } from '@/components/discovery/WatchControl';
import { PostAlertsMenuItems } from '@/components/communities/PostAlertsControl';
import { FindATimeMenuItem } from '@/components/calendar/FindATimeLink';
import { RssMenuItem } from '@/components/feed/RssLink';
import { MENU_ITEM_ATTR } from '@/components/ui/menu';

/**
 * The community head's one quiet "More" pill: everything about following the place that is not Join or Members
 * (Find a time, the watch level, post alerts, the RSS feed), so the head is one row of three pills on a phone instead
 * of three rows of mixed controls. Each group draws nothing until it applies (members only, loaded, a public feed).
 */
export function CommunityMoreMenu({
  slug,
  communityId,
  member,
  publicFeed,
  className,
}: {
  slug: string;
  communityId: string;
  /** Signed in and joined: Find a time, watch and alerts are members' tools. */
  member: boolean;
  publicFeed: boolean;
  className?: string;
}) {
  const { t } = useTranslation('feed');
  const [open, setOpen] = useState(false);
  const triggerRef = useRef<HTMLButtonElement>(null);
  if (!member && !publicFeed) return null;
  const label = t('community-more', { defaultValue: 'More for this community' });
  const closeOnRow = (e: { target: EventTarget }) => {
    if ((e.target as Element).closest(`[${MENU_ITEM_ATTR}]`)) setOpen(false);
  };
  return (
    <>
      <Button
        ref={triggerRef}
        type="button"
        variant="default"
        size="sm"
        aria-haspopup="menu"
        aria-expanded={open}
        aria-label={label}
        title={label}
        className={className}
        onClick={() => setOpen((v) => !v)}
      >
        <MoreHorizontal aria-hidden />
      </Button>
      <AnchoredMenu open={open} onClose={() => setOpen(false)} anchorRef={triggerRef} label={label} className="w-64">
        {/* A chosen row closes the menu (by pointer, Enter or Space, after the row's own handler); a heading does not. */}
        <div
          role="none"
          onClick={closeOnRow}
          onKeyDown={(e) => {
            if (e.key === 'Enter' || e.key === ' ') closeOnRow(e);
          }}
        >
          {member && (
            <>
              <FindATimeMenuItem communityId={communityId} />
              <WatchMenuItems kind="community" targetId={communityId} />
              <PostAlertsMenuItems slug={slug} />
            </>
          )}
          {publicFeed && (
            <>
              {member && <MenuSeparator />}
              <RssMenuItem href={`/c/${slug}/rss.xml`} />
            </>
          )}
        </div>
      </AnchoredMenu>
    </>
  );
}
