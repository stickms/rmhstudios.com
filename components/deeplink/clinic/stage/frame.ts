/** What the page's one loop (`ClinicScene.tsx`) hands the lazy three.js stage each frame. No three.js import: the page can load without it. */
export interface StageFrame {
  /** The walk: 0 at the first room, `rooms - 1` at the last. */
  walk: number;
  /** The eased pointer, -1 to 1 each way, already mirrored for a right-to-left page. */
  lookX: number;
  lookY: number;
  /** Sideways image shift in units of the short screen side (the object moves to its side), and the upward lift on a narrow screen. */
  shift: number;
  up: number;
  /** Seconds of motion; held at 0 under Still. */
  seconds: number;
  rooms: number;
  /** True while the walk or the look is still easing toward its target: the frames that say something about the GPU. */
  moving: boolean;
  /** Written by the stage from its tier: frames a second to redraw at while nothing moves (the products turning); 0 stops the redraws. */
  idleFps: number;
}

export interface StageProps {
  frame: { current: StageFrame };
  /** True while the page's loop is running (on screen, tab visible, not Still): the quality governor listens only then. */
  live: boolean;
  /** The canvas exists and can draw; hands over its `invalidate`. */
  onReady: (invalidate: () => void) => void;
  /** The context was lost or could not be made. */
  onLost: () => void;
}
