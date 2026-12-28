import { useTranslation } from 'react-i18next';
import { TrackToggle } from '@/components/achievements/TrackToggle';
import { AchievementTips } from '@/components/arcade/AchievementTips';
import { CoinIcon } from '@/components/ui/CoinIcon';
import { Sheet, SheetContent, SheetDescription, SheetTitle } from '@/components/ui/sheet';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';
import { Stamp, type StampOf } from './Stamp';

/** A stamp held up to the light: who else has it, when it came, and how to get it. */
export function StampSheet({
  of: a,
  holders,
  tracking,
  onClose,
}: {
  of: StampOf & { description: string; unlockedAt: string | null };
  /** The share of members who hold it, 0 to 1, where it is known. */
  holders: number | undefined;
  tracking: { tracked: boolean; busy: boolean; onToggle: () => void } | null;
  onClose: () => void;
}) {
  const { t } = useTranslation('f-discovery');
  const fmt = useLocaleFormat();
  return (
    <Sheet open onOpenChange={(open) => !open && onClose()}>
      <SheetContent>
        <div className="td-scope jy-held">
          <Stamp of={a} />
          <div className="jy-held__words">
            <SheetTitle>{a.name}</SheetTitle>
            <SheetDescription>{a.description}</SheetDescription>
            <ul className="jy-held__facts">
              <li>
                {a.unlockedAt
                  ? t('stamp-got', {
                      defaultValue: 'Yours since {{date}}',
                      date: fmt.date(a.unlockedAt, { day: 'numeric', month: 'long', year: 'numeric' }),
                    })
                  : a.target > 1 &&
                    t('stamp-progress', {
                      defaultValue: '{{done}} of {{target}} so far',
                      done: fmt.number(a.progress),
                      target: fmt.number(a.target),
                    })}
              </li>
              {holders !== undefined && (
                <li>
                  {t('stamp-holders', {
                    defaultValue: '{{share}} of members have it',
                    share: fmt.number(holders, { style: 'percent', maximumFractionDigits: 1 }),
                  })}
                </li>
              )}
              {a.coinReward > 0 && (
                <li>
                  <CoinIcon className="size-4" />
                  {t('stamp-coins', {
                    defaultValue_one: '{{formatted}} coin',
                    defaultValue_other: '{{formatted}} coins',
                    count: a.coinReward,
                    formatted: fmt.number(a.coinReward),
                  })}
                </li>
              )}
            </ul>
            <div className="jy-held__do">
              {tracking && !a.unlocked && !a.secret && (
                <TrackToggle name={a.name} tracked={tracking.tracked} busy={tracking.busy} onToggle={tracking.onToggle} />
              )}
              {!(a.secret && !a.unlocked) && <AchievementTips achievementId={a.id} name={a.name} />}
            </div>
          </div>
        </div>
      </SheetContent>
    </Sheet>
  );
}
