import { useTranslation } from 'react-i18next';
import { Skeleton, SkeletonText } from '@/components/ui/skeleton';
import { PuzzleHeader } from '@/components/daily-puzzles/PuzzleShell';

/**
 * Loading state shown while a daily puzzle is fetched from the server (generated on the fly for the day, then cached).
 * It is the puzzle's own header (back link, icon and name, with the "#N · Today" line as a skeleton) over the board's
 * place at the board's floor height, the way Lights Out reserves `min-h-100`: a centred spinner and caption used to
 * stand where the header and board land, so both moved when the puzzle arrived.
 */
export function PuzzleLoading({ title, emoji }: { title: string; emoji?: string }) {
  const { t } = useTranslation('c-daily-puzzles');
  return (
    <>
      <PuzzleHeader icon={emoji} title={title}>
        <SkeletonText variant="t-body" widths={['7rem']} className="w-full" lineClassName="justify-center text-sm" />
      </PuzzleHeader>
      <div
        role="status"
        aria-label={t('loading-puzzle', {
          defaultValue: "Preparing today's puzzle…",
        })}
      >
        <Skeleton className="min-h-100 w-full" aria-hidden />
      </div>
    </>
  );
}
