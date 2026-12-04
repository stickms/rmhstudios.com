import { useTranslation } from 'react-i18next';
import { Plus } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { SearchField } from '@/components/ui/search-field';
import { LoadingStatus } from '@/components/ui/skeletons/LoadingStatus';
import { DirectoryListSkeleton } from '@/components/ui/skeletons/DirectoryItemSkeleton';
import { useSession } from '@/components/Providers';

/** The communities list before it arrives: directory items on rules, in the list's own `ul`. */
export function CommunityListSkeleton({ count = 6 }: { count?: number }) {
  const { t } = useTranslation('feed');
  return (
    <div aria-busy="true">
      <LoadingStatus label={t('loading-communities', { defaultValue: 'Loading communities…' })} />
      <DirectoryListSkeleton count={count} />
    </div>
  );
}

/**
 * The /communities tab's body while the route's loader runs (its `pendingComponent`, under the real title and tab
 * strip): the column's real toolbar (the search field, and New for a member) and the list as directory items. It used to
 * draw a sticky header capsule the embedded column does not have, skip the tab strip, and inset 16px rows with gaps
 * where the real ones are flush rows on rules.
 */
export function CommunitiesSkeleton() {
  const { t } = useTranslation('feed');
  const { data: session } = useSession();
  return (
    <div>
      <div className="flex items-center gap-2 px-4 pb-3">
        <SearchField
          containerClassName="flex-1"
          value=""
          onValueChange={() => {}}
          placeholder={t('search-communities', { defaultValue: 'Search communities' })}
          aria-label={t('search-communities', { defaultValue: 'Search communities' })}
        />
        {session && (
          <Button size="sm" variant="default" disabled>
            <Plus className="h-4 w-4" /> {t('new-button', { defaultValue: 'New' })}
          </Button>
        )}
      </div>
      <CommunityListSkeleton />
    </div>
  );
}
