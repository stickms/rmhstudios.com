import { useState } from 'react';
import { motionStill } from '@/lib/core/motion-still';
import { isLowEndCapability } from '@/lib/low-end';
import { joinCrew } from '../net/hub';
import { KeelsongGame } from './KeelsongGame';

/** The game on the site: crews over the games hub, picture quality by machine, motion by the reader's setting. */
export function KeelsongPage() {
  const [low] = useState(isLowEndCapability);
  const [still] = useState(() => motionStill());
  return (
    <main className="fixed inset-0">
      <KeelsongGame joinCrew={joinCrew} quality={low ? 'low' : 'high'} still={still} />
    </main>
  );
}
