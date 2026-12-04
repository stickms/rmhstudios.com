import { createRoot, type Root } from 'react-dom/client';
import type { GameUi, Labels, OverlayHandle, OverlayHandlers, OverlayView } from '@/lib/flyover/game/ui';
import { FinishCard } from './FinishCard';
import { Hud } from './Hud';
import { StartBar } from './StartBar';
import { TouchControls } from './TouchControls';

/**
 * The React half of Spine Run (Sprint 16, feature 22, FR-6), loaded as its own chunk the first time the run-out's pad is
 * up (`lib/flyover/game/ui.ts` is the slot, `boot.ts` the loader). `createRoot` renders into nodes the game owns: the
 * start bar into the hud plane posed with the pad, and the overlay root (timer, mute, close, touch controls, the finish
 * card and the one polite live region) into the hud layer, fixed 16 px plus the safe area off the edges, below the globe.
 */

const SLOTS = 4;

function mountBar(el: HTMLElement, props: Parameters<GameUi['mountBar']>[1]): () => void {
  const host = el.ownerDocument.createElement('div');
  host.className = 'fly-game-bar-host';
  el.appendChild(host);
  const root = createRoot(host);
  root.render(<StartBar {...props} />);
  return () => {
    root.unmount();
    host.remove();
  };
}

function Overlay({
  labels,
  view,
  time,
  handlers,
}: {
  labels: Labels;
  view: OverlayView;
  time: () => string;
  handlers: OverlayHandlers;
}) {
  if (view.phase === 'playing') {
    return (
      <>
        <Hud labels={labels} muted={view.muted} time={time} onMute={handlers.onMute} onClose={handlers.onClose} />
        {view.touch ? <TouchControls labels={labels} onTouch={handlers.onTouch} /> : null}
      </>
    );
  }
  if ((view.phase === 'fell' || view.phase === 'finished') && view.result) {
    return <FinishCard labels={labels} result={view.result} onAgain={handlers.onAgain} onClose={handlers.onClose} />;
  }
  return null;
}

function mountOverlay(parent: HTMLElement, labels: Labels, handlers: OverlayHandlers): OverlayHandle {
  const doc = parent.ownerDocument;
  const el = doc.createElement('div');
  el.className = 'fly-game-root';
  el.tabIndex = -1;
  el.setAttribute('role', 'group');
  el.setAttribute('aria-label', labels['game-title'] ?? 'Spine Run');
  const live = doc.createElement('output');
  live.className = 'fly-live';
  live.setAttribute('aria-live', 'polite');
  const host = doc.createElement('div');
  host.className = 'fly-game-ui';
  el.append(live, host);
  parent.appendChild(el);
  const root: Root = createRoot(host);
  let time = '';
  let timer: number | null = null;
  return {
    el,
    render(view) {
      root.render(<Overlay labels={labels} view={view} time={() => time} handlers={handlers} />);
    },
    setTime(text) {
      time = text;
      const node = host.querySelector('[data-fly-game="time"]');
      if (node && node.textContent !== text) node.textContent = text;
    },
    announce(text) {
      if (timer !== null) window.clearTimeout(timer);
      live.textContent = '';
      timer = window.setTimeout(() => {
        timer = null;
        live.textContent = text;
      }, 50);
    },
    focus(target) {
      // The finish card's "Again" takes focus itself as it mounts; the play group is the root, which exists already.
      if (target === 'play') el.focus({ preventScroll: true });
    },
    boxes() {
      const out: Array<DOMRect | null> = Array.from({ length: SLOTS }, () => null);
      for (const node of Array.from(host.querySelectorAll<HTMLElement>('[data-fly-box]'))) {
        const i = Number(node.getAttribute('data-fly-box'));
        if (i >= 0 && i < SLOTS) out[i] = node.getBoundingClientRect();
      }
      return out;
    },
    dispose() {
      if (timer !== null) window.clearTimeout(timer);
      root.unmount();
      el.remove();
    },
  };
}

export const gameUi: GameUi = { mountBar, mountOverlay };
