/**
 * ReportSong — the Report control on another member's public song. The dialog loads on demand.
 */
import { lazy, Suspense, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { useSession } from '@/components/Providers';
import { TEXT_BUTTON } from '../buttons';

const ReportDialog = lazy(() =>
  import('@/components/moderation/ReportDialog').then((m) => ({ default: m.ReportDialog })),
);

export function ReportSong({ songId }: { songId: string }) {
  const { t } = useTranslation('c-rmhmusic');
  const { data: session } = useSession();
  const [open, setOpen] = useState(false);
  if (!session?.user) return null;
  return (
    <>
      <button type="button" onClick={() => setOpen(true)} className={TEXT_BUTTON}>
        {t('song-report', { defaultValue: 'Report' })}
      </button>
      {open ? (
        <Suspense fallback={null}>
          <ReportDialog open onOpenChange={setOpen} entityType="music-song" entityId={songId} />
        </Suspense>
      ) : null}
    </>
  );
}
