/**
 * The HUD in the editor, drawn by the running game: every edit — typed, dragged, or applied by the
 * assistant — is handed to the game a moment later, without a save. The player's own HUD choice comes back
 * when the live mode closes.
 */

import { useEffect, useState } from 'react';
import { useHudChoice } from '@/components/tf2-game/custom-hud/hud-choice';
import { LiveOverlay } from '@/lib/tf2-game/client/custom-hud/live-overlay';
import { loadSelection } from '@/lib/tf2-game/client/custom-hud/selection';
import { baseCache } from '@/lib/tf2-hud/project/base-cache';
import { useEditor } from '@/lib/tf2-hud/store';

/** Long enough to fold a burst of keys into one redraw, short enough to feel immediate (ms). */
const SETTLE_MS = 120;

export interface LiveHud {
  /** The game is drawing the HUD in the editor. */
  ready: boolean;
  /** Files held at their last good version while their syntax is broken. */
  waiting: readonly string[];
}

export function useLiveHud(): LiveHud {
  const baseReady = useEditor((s) => s.baseStatus === 'ready');
  const [waiting, setWaiting] = useState<readonly string[]>([]);
  const ready = useHudChoice((s) => s.live && !!s.active?.hud.live);

  useEffect(() => {
    if (!baseReady) return undefined;
    const choice = useHudChoice.getState();
    // The remembered choice is read first, so it cannot land on top of the HUD being edited.
    choice.init();
    choice.setLive(true);
    const live = new LiveOverlay((p) => baseCache.getText(p));
    let project = '';
    let timer = 0;
    let sent: unknown = null;
    const send = () => {
      const ed = useEditor.getState();
      if (project !== ed.draftId) live.reset();
      project = ed.draftId;
      if (sent === ed.overlay) return;
      sent = ed.overlay;
      const next = live.take(ed.overlay);
      setWaiting((cur) => (cur.join() === next.waiting.join() ? cur : next.waiting));
      void useHudChoice
        .getState()
        .apply({ selection: { kind: 'draft', id: ed.draftId }, meta: ed.meta, overlay: next.overlay, live: true }, { persist: false });
    };
    send();
    const off = useEditor.subscribe((s, prev) => {
      if (s.overlay === prev.overlay && s.draftId === prev.draftId) return;
      window.clearTimeout(timer);
      timer = window.setTimeout(send, SETTLE_MS);
    });
    return () => {
      off();
      window.clearTimeout(timer);
      const c = useHudChoice.getState();
      c.setLive(false);
      void c.choose(loadSelection(), { persist: false });
    };
  }, [baseReady]);

  return { ready, waiting };
}
