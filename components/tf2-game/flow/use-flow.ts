/** The way into a match (lib/tf2-game/client/flow/flow-state.ts) with a clock: it ticks only while something waits. */

import { useCallback, useEffect, useRef, useState } from 'react';
import {
  flowReducer,
  flowWaits,
  initialFlow,
  type FlowAction,
  type FlowState,
} from '@/lib/tf2-game/client/flow/flow-state';
import type { HudTestKind } from '@/lib/tf2-game/server/match-host';

const TICK_MS = 200;
const clock = () => performance.now() / 1000;

export interface Flow {
  state: FlowState;
  /** The clock it was last stepped with (seconds). */
  now: number;
  send: (action: FlowAction) => void;
}

export function useFlow(onMatch: (kind: HudTestKind) => void): Flow {
  const [state, setState] = useState<FlowState>(initialFlow);
  const [now, setNow] = useState(0);
  const send = useCallback((action: FlowAction) => {
    const at = clock();
    setNow(at);
    setState((s) => flowReducer(s, action, at));
  }, []);
  const waits = flowWaits(state);
  useEffect(() => {
    if (!waits) return undefined;
    const id = window.setInterval(() => send({ kind: 'tick' }), TICK_MS);
    return () => window.clearInterval(id);
  }, [waits, send]);
  const startRef = useRef(onMatch);
  startRef.current = onMatch;
  useEffect(() => {
    if (!state.ready) return;
    startRef.current(state.ready);
    send({ kind: 'started' });
  }, [state.ready, send]);
  return { state, now, send };
}
