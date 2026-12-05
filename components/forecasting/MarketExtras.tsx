import { lazy, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { MessageSquare } from 'lucide-react';
import { Spinner } from '@/components/ui/spinner';
import { ArrivalSuspense } from '@/components/ui/arrive';
import { Button } from '@/components/ui/button';

// Discussion and the devil's-advocate button load only when a card is opened.
const MarketPanel = lazy(() =>
  import('./MarketPanel').then((m) => ({
    default: m.MarketPanel,
  })),
);

interface Props {
  marketId: string;
  signedIn: boolean;
  /** The side the viewer holds, if any. */
  held: 'YES' | 'NO' | null;
}

export function MarketExtras({ marketId, signedIn, held }: Props) {
  const { t } = useTranslation('f-forecasting');
  const [open, setOpen] = useState(false);
  return (
    <div className="flex flex-col gap-2">
      <Button variant="ghost" size="xs" onClick={() => setOpen((o) => !o)} aria-expanded={open}>
        <MessageSquare className="size-3.5" aria-hidden />
        {open
          ? t('hide', {
              defaultValue: 'Hide discussion',
            })
          : t('discuss', {
              defaultValue: 'Discuss',
            })}
      </Button>
      {open && (
        <ArrivalSuspense fallback={<Spinner />}>
          <MarketPanel marketId={marketId} signedIn={signedIn} held={held} />
        </ArrivalSuspense>
      )}
    </div>
  );
}
