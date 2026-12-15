/**
 * THE COLLECTION DEAL (owner, 2026-12-14: "add similar themed animations for other library elements"). A collection
 * on the shelf is a stack of volumes; opening it now deals them out. The dialog's panel rises from the stack, and each
 * member volume flies out of the stack's cover to its place on the dialog's shelf, turned three-quarter as it stands
 * on the shelf and squaring up as it lands, one after another. Closing gathers them back: every volume flies home into
 * the stack, the last first, and the panel sinks into it before the dialog goes.
 *
 * The same object language as the book and album flights (flight-kit.ts curves): no layer of its own, the dialog's own
 * elements are moved, so nothing is cloned. Under the Globe motion setting Still the dialog opens and closes as before.
 *
 * COST: one transform and opacity animation per member volume and one on the panel, about 0.7s; nothing at rest.
 */
import { motionStill } from '@/lib/appearance/prefs';
import { ease, settled, timing } from './flight-kit';

const canRun = () =>
  typeof document !== 'undefined' && typeof Element.prototype.animate === 'function' && !motionStill();

/** The transform that puts `el` (laid out at `to`) over `from`, about its centre. */
function from(to: DOMRect, at: DOMRect, extra: string): string {
  const dx = at.left + at.width / 2 - (to.left + to.width / 2);
  const dy = at.top + at.height / 2 - (to.top + to.height / 2);
  const k = Math.min(1, at.width / Math.max(1, to.width));
  return `translate(${dx}px, ${dy}px) scale(${k}) ${extra}`;
}

const covers = (panel: HTMLElement) => [...panel.querySelectorAll<HTMLElement>('.lib-book__cover')];

/** Deal the collection's volumes out of `stack` (the tile's cover) into `panel`. */
export function dealCollection(panel: HTMLElement, stack: HTMLElement | null): void {
  if (!canRun() || !stack) return;
  const at = stack.getBoundingClientRect();
  if (at.width < 4) return;
  const orbit = ease('--ease-orbit');
  const overshoot = ease('--ease-overshoot', 'cubic-bezier(0.34, 1.4, 0.64, 1)');
  const p = panel.getBoundingClientRect();
  panel.animate(
    [
      { opacity: 0, transform: `${from(p, at, '')}`, clipPath: 'inset(0 round 24px)' },
      { opacity: 1, transform: 'none', clipPath: 'inset(0 round 16px)' },
    ],
    timing(420, 0, orbit),
  );
  covers(panel).forEach((cover, i) => {
    const r = cover.getBoundingClientRect();
    const turn = i % 2 ? 1 : -1;
    const deal = cover.animate(
      [
        { transform: from(r, at, `rotateY(-30deg) rotate(${turn * 4}deg)`), opacity: 0 },
        { transform: from(r, at, `rotateY(-30deg) rotate(${turn * 4}deg)`), opacity: 1, offset: 0.08 },
        { transform: `translateY(-14px) rotateY(-20deg) rotate(${-turn * 2}deg)`, offset: 0.7 },
        { transform: 'none', opacity: 1 },
      ],
      timing(620, 120 + i * 70, overshoot),
    );
    // Landed square, which is the volume's rest pose (bound-books.css): let go of it, so the hover turn can run.
    void deal.finished.then(() => deal.cancel(), () => undefined);
  });
}

/**
 * Gather the volumes back into `stack` and sink the panel into it, then call `done` (the dialog closes). Returns
 * false, having done nothing, when it does not run; the caller then closes at once.
 */
export function gatherCollection(panel: HTMLElement, stack: HTMLElement | null, done: () => void): boolean {
  if (!canRun() || !stack) return false;
  const at = stack.getBoundingClientRect();
  if (at.width < 4) return false;
  if (panel.dataset.gathering) return true;
  panel.dataset.gathering = '';
  const inOut = ease('--ease-in-out', 'ease-in-out');
  const list = covers(panel);
  const moves = list.map((cover, i) => {
    const r = cover.getBoundingClientRect();
    const turn = i % 2 ? 1 : -1;
    return cover.animate(
      [
        { transform: 'none', opacity: 1 },
        { transform: `translateY(-12px) rotateY(-20deg) rotate(${turn * 2}deg)`, opacity: 1, offset: 0.25 },
        { transform: from(r, at, `rotateY(-30deg) rotate(${turn * 4}deg)`), opacity: 0.2 },
      ],
      timing(460, (list.length - 1 - i) * 50, inOut),
    );
  });
  const p = panel.getBoundingClientRect();
  const sink = panel.animate(
    [
      { opacity: 1, transform: 'none' },
      { opacity: 0, transform: from(p, at, '') },
    ],
    timing(360, Math.min(240, list.length * 50), inOut),
  );
  // The dialog's dimmed ground clears with the panel.
  const ground = panel.parentElement?.animate([{ opacity: 1 }, { opacity: 0 }], timing(300, Math.min(300, list.length * 50 + 60), inOut));
  void settled([...moves, sink, ...(ground ? [ground] : [])]).then(done);
  return true;
}
