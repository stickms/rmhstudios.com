/**
 * The datamosh off the main thread (spec 8.4, ./mosh-core.ts). The page hands over the mosh's canvas while the
 * takeover prepares, then posts the document's scroll from each scroll event; this worker steps the mosh once per frame
 * of its own, however many scrolls arrive in it, and draws nothing between scrolls. So the encoder, the decoder's
 * commands and a recapture's scaling and luma never hold up the page's scrolling on a fast screen, and the page's own
 * work never holds up a mosh frame. Typed through a hand-written view of the worker global, as the repo's other
 * workers are (components/explore/nebula/render.worker.ts).
 */
import { MoshCore, type Point } from './mosh-core';
import { createMoshRenderer, type MoshRenderer } from './mosh-gl';
import type { MoshIn, MoshOut } from './mosh-protocol';

interface WorkerScope {
  postMessage: (message: MoshOut) => void;
  addEventListener: (type: 'message', listener: (event: { data: MoshIn }) => void) => void;
  requestAnimationFrame?: (callback: () => void) => number;
  cancelAnimationFrame?: (handle: number) => void;
  setTimeout: (callback: () => void, ms: number) => number;
  clearTimeout: (handle: number) => void;
  close: () => void;
}

const scope = globalThis as unknown as WorkerScope;
// A worker's own frame clock where the browser gives one (it follows the display, 120 Hz included); a timer otherwise.
const raf = scope.requestAnimationFrame?.bind(scope);
const caf = scope.cancelAnimationFrame?.bind(scope);

let renderer: MoshRenderer | null = null;
let setup: { side: number; sizeCss: number } | null = null;
let core: MoshCore | null = null;
let target: Point | null = null;
let frame = 0;
let ended = false;

function cancelFrame(): void {
  if (!frame) return;
  if (raf && caf) caf(frame);
  else scope.clearTimeout(frame);
  frame = 0;
}

function end(spent: boolean): void {
  if (ended) return;
  ended = true;
  cancelFrame();
  core?.dispose();
  if (!core) renderer?.dispose();
  core = null;
  renderer = null;
  if (spent) scope.postMessage({ type: 'spent' });
}

function run(): void {
  frame = 0;
  if (!core || !target) return;
  if (!core.step(target)) end(true);
}

scope.addEventListener('message', ({ data }) => {
  if (data.type === 'dispose') {
    end(false);
    scope.close();
    return;
  }
  if (ended) {
    if (data.type === 'begin') {
      data.frame.close();
      data.capture.close();
    } else if (data.type === 'recapture') data.capture.close();
    return;
  }
  switch (data.type) {
    case 'init': {
      if (renderer) return;
      renderer = createMoshRenderer(data.canvas, data);
      setup = renderer ? { side: data.side, sizeCss: data.sizeCss } : null;
      scope.postMessage({ type: 'init', ok: !!renderer });
      return;
    }
    case 'begin': {
      if (renderer && setup && !core) {
        core = MoshCore.start(renderer, data.frame, data.capture, data.still, data.base, setup.sizeCss, setup.side);
      }
      data.frame.close();
      data.capture.close();
      scope.postMessage({ type: 'begun', ok: !!core });
      if (!core) end(false);
      return;
    }
    case 'scroll': {
      target = data.at;
      if (!frame) frame = raf ? raf(run) : scope.setTimeout(run, 0);
      return;
    }
    case 'recapture': {
      // Taken where the page then stood: a scroll since then has moved past it, and the next pause captures again.
      const at = target ?? core?.at;
      if (core && at && at.x === data.at.x && at.y === data.at.y) {
        if (frame) {
          cancelFrame();
          run();
        }
        if (core && !core.recapture(data.capture, data.still, data.at)) end(true);
      }
      data.capture.close();
      return;
    }
  }
});

// Loaded: the page hands over the canvas only now, so a worker that fails to load leaves the canvas on the page.
scope.postMessage({ type: 'ready' });
