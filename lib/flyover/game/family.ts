/**
 * Spine Run's one family (Sprint 16, feature 22, FR-7). It draws nothing itself: the engine calls a family's `frame` and
 * nothing else, and a run needs a frame each tick with the engine's camera, so the game is registered as a family whose
 * mount only listens for the run-out's pad (19's `runout.onPad`). Everything else is `session.ts`, a lazy chunk imported
 * when the pad first comes up: before that, and on every page whose list never ends, the game is this file and nothing more.
 * At rest `frame` returns false, so nothing is pending.
 */
import { type PadMount, runout } from '../runout';
import type { DrawingFamily, FamilyContext, FrameContext } from '../types';
import type { Session } from './session';

let ctx: FamilyContext | null = null;
let session: Session | null = null;
let loading = false;
let livePad: PadMount | null = null;
let lastFrame: FrameContext | null = null;
let offPad: (() => void) | null = null;

async function ensure(): Promise<void> {
  const c = ctx;
  if (!c || session || loading) return;
  loading = true;
  try {
    const mod = await import('./session');
    const made = await mod.createSession(c, () => lastFrame);
    if (!made) return;
    if (ctx !== c) {
      made.dispose();
      return;
    }
    session = made;
    if (livePad) made.attach(livePad);
  } catch {
    // Without the game the pad is simply the pad.
  } finally {
    loading = false;
  }
}

export const family: DrawingFamily = {
  id: 'game',
  minTier: 0,
  mount(c) {
    ctx = c;
    offPad = runout.onPad((pad) => {
      livePad = pad;
      if (session) session.attach(pad);
      else void ensure();
      return () => {
        if (livePad === pad) livePad = null;
        session?.detach(pad);
      };
    });
  },
  layout(f) {
    lastFrame = f;
  },
  frame(f) {
    lastFrame = f;
    return session?.frame(f) ?? false;
  },
  unmount() {
    offPad?.();
    offPad = null;
    session?.dispose();
    session = null;
    ctx = null;
    livePad = null;
    lastFrame = null;
    loading = false;
  },
};
