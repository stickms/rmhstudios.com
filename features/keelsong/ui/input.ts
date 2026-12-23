/** Keyboard, mouse and touch, folded into one `Controls` plus a list of key presses. */
import type { Controls } from './motion';

export type Press = 'use' | 'hook' | 'buoy' | 'shop1' | 'shop2' | 'shop3' | 'shop4' | 'menu';

const PRESS: Record<string, Press> = {
  KeyE: 'use',
  KeyG: 'hook',
  KeyB: 'buoy',
  Digit1: 'shop1',
  Digit2: 'shop2',
  Digit3: 'shop3',
  Digit4: 'shop4',
  Escape: 'menu',
};

export class Input {
  readonly c: Controls = { fwd: 0, side: 0, run: false, sneak: false, up: false, cut: false, yaw: 0.9, pitch: -0.1 };
  /** Set by the on-screen stick and buttons. */
  readonly touch = { fwd: 0, side: 0, up: false, down: false, run: false, cut: false };
  enabled = false;
  private readonly keys = new Set<string>();
  private mouseCut = false;
  private drag: { id: number; x: number; y: number } | null = null;
  private readonly off: (() => void)[] = [];

  constructor(
    private readonly el: HTMLElement,
    private readonly onPress: (p: Press) => void,
  ) {
    const on = <K extends keyof WindowEventMap>(t: EventTarget, k: K | 'pointerlockchange', f: (e: WindowEventMap[K]) => void): void => {
      t.addEventListener(k, f as EventListener);
      this.off.push(() => t.removeEventListener(k, f as EventListener));
    };
    on(window, 'keydown', (e) => {
      if (!this.enabled || e.repeat || e.metaKey || e.ctrlKey) return;
      // A focused button keeps its own Space and Enter.
      if (e.target instanceof HTMLInputElement) return;
      const press = PRESS[e.code];
      if (press) this.onPress(press);
      this.keys.add(e.code);
      if (/^(Space|Arrow|Tab)/.test(e.code) && !(e.target instanceof HTMLButtonElement)) e.preventDefault();
    });
    on(window, 'keyup', (e) => this.keys.delete(e.code));
    on(window, 'blur', () => this.clear());
    on(el, 'pointerdown', (e) => {
      if (!this.enabled) return;
      if (e.pointerType === 'mouse') {
        if (document.pointerLockElement === el) {
          if (e.button === 0) this.mouseCut = true;
          return;
        }
        void this.lockPointer(el);
      }
      this.drag = { id: e.pointerId, x: e.clientX, y: e.clientY };
    });
    on(window, 'pointermove', (e) => {
      if (!this.enabled) return;
      if (document.pointerLockElement === el) return this.look(e.movementX * 0.0023, e.movementY * 0.0021);
      if (this.drag?.id !== e.pointerId) return;
      const k = e.pointerType === 'touch' ? 0.0062 : 0.0045;
      this.look((e.clientX - this.drag.x) * k, (e.clientY - this.drag.y) * k);
      this.drag.x = e.clientX;
      this.drag.y = e.clientY;
    });
    const up = (e: PointerEvent): void => {
      this.mouseCut = false;
      if (this.drag?.id === e.pointerId) this.drag = null;
    };
    on(window, 'pointerup', up);
    on(window, 'pointercancel', up);
  }

  look(dx: number, dy: number): void {
    this.c.yaw -= dx;
    this.c.pitch = Math.max(-1.2, Math.min(0.95, this.c.pitch - dy));
  }

  private async lockPointer(el: HTMLElement): Promise<void> {
    try {
      await el.requestPointerLock();
    } catch {
      // Refused, for instance inside a sandboxed frame. Drag-to-look still works.
    }
  }

  clear(): void {
    this.keys.clear();
    this.mouseCut = false;
    this.drag = null;
    Object.assign(this.touch, { fwd: 0, side: 0, up: false, down: false, run: false, cut: false });
  }

  /** Refresh the control state for this frame. */
  read(dt: number): Controls {
    const k = (code: string): number => (this.enabled && this.keys.has(code) ? 1 : 0);
    const { c, touch } = this;
    c.fwd = Math.max(-1, Math.min(1, k('KeyW') + k('ArrowUp') - k('KeyS') - k('ArrowDown') + touch.fwd));
    c.side = Math.max(-1, Math.min(1, k('KeyD') - k('KeyA') + touch.side));
    // The camera turns from the keyboard too, so the whole game plays without a mouse.
    const turn = k('ArrowRight') - k('ArrowLeft');
    if (turn) this.look(turn * dt * 2, 0);
    const tilt = k('PageUp') - k('PageDown');
    if (tilt) this.look(0, -tilt * dt * 1.2);
    c.run = !!(k('ShiftLeft') || k('ShiftRight') || touch.run);
    c.sneak = !!(k('KeyC') || touch.down);
    c.up = !!(k('Space') || touch.up);
    c.cut = this.enabled && (this.mouseCut || !!k('KeyF') || touch.cut);
    return c;
  }

  release(): void {
    this.clear();
    if (document.pointerLockElement === this.el) document.exitPointerLock();
  }
  dispose(): void {
    this.release();
    this.off.forEach((f) => f());
  }
}
