import type { ReactNode } from 'react';
import { useQuery } from '@tanstack/react-query';
import { useArrival } from '@/components/ui/arrive';
import { useRiskSurfacesHidden } from '@/hooks/useRiskSurfacesHidden';
import { wheelQuery } from '@/lib/today.queries';
import { CoinWheel } from './CoinWheel';
import './today.css';

/** The coin wheel where a page puts it: on Today and in the wallet's Earn tab. Its wrapper sets `.td-*`'s variables. */
export function WheelPanel({ callbackURL, pending }: { callbackURL: string; pending: ReactNode }) {
  const wheel = useQuery(wheelQuery());
  const arrival = useArrival(!!wheel.data);
  // A self-excluded member does not see the wheel (W8).
  if (useRiskSurfacesHidden()) return null;
  if (!wheel.data) return wheel.isPending ? pending : null;
  return (
    <div className={arrival}>
      <CoinWheel state={wheel.data} callbackURL={callbackURL} />
    </div>
  );
}
