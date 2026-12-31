/**
 * The light's own clock, on a thread of its own: a page that is busy does not hold it up, and it never holds up a page. It is
 * told ends (where things go, since when) and says when a canvas has its picture.
 *
 * It draws while somebody can see it, and gives way where frames are dear (pace.ts). After 25 s without a hand it draws
 * every other frame, and so it does beside a page that scrolls.
 */
import { Life, Light } from './light';
import type { Pane, Said, Told } from './pose';

/** How many frames of a canvas are drawn before it counts as seen. */
const SEEN = 3;
/** Without a hand for so long it slows down; and so long after it stopped for want of time it tries again, ms. */
const ALONE = 25_000;
const AGAIN = 60_000;

const life = new Life();
const panes: Partial<Record<Pane, Light>> = {};
const say = (said: Said) => postMessage(said);
/** The page's clock: this thread's began at another moment. */
const clock = () => performance.timeOrigin + performance.now();

let on: Pane = 'rest';
let still = false;
let hidden = false;
let held: boolean | 'slow' = false;
let gone = false;
let asked = false;
/** When the screen last came round, whether something was drawn then, and when something last was. */
let before = 0;
let drew = false;
let last = 0;
/** The canvas whose picture the page has been told of. */
let told: Light | undefined;
/** When a hand was last on it. */
let touched = clock();
let retry: ReturnType<typeof setTimeout> | undefined;

function wake(): void {
  if (asked || hidden || gone) return;
  asked = true;
  if ('requestAnimationFrame' in self) self.requestAnimationFrame(frame);
  else setTimeout(frame, 16);
}

function give(): void {
  gone = true;
  say('none');
}

/**
 * Said when a frame is on the screen and not when it is drawn: by the third the first has been. And not before the other
 * canvas is ready too, so that nothing is left to be made when a hand comes.
 */
function tellOf(): void {
  const pane = panes[on];
  const other = panes[on === 'rest' ? 'wide' : 'rest'];
  if (!pane || told === pane || pane.drawn < SEEN || (on === 'rest' && other && !other.warm && !other.lost)) return;
  told = pane;
  say(on);
}

function frame(): void {
  asked = false;
  const seen = Object.values(panes).filter((pane) => pane === panes[on] || pane.drawn);
  if (hidden || gone || !seen.length || !life.known) return;
  let main = panes[on];
  try {
    // The one that opens may still be on its way to the driver: the small one goes on until it is there.
    if (!main?.check()) main = seen.find((pane) => pane !== main && pane.check());
  } catch {
    return give();
  }
  // One that is lost says so when it is back; a shader that is being made does not.
  if (!main) return seen.some((pane) => !pane.lost) ? wake() : undefined;
  const at = clock();
  const busy = life.busy(at);
  const { pace } = main;
  const gap = before ? at - before : 0;
  before = at;
  const shown = main.drawn >= SEEN;
  if (shown && !busy && (held === 'slow' ? pace.strained : held)) return void (before = 0);
  const ready = still || !gap || pace.next(gap, drew, busy);
  if (pace.hopeless) return give();
  // A screen that comes round 120 times a second is drawn half as often while nothing is under way.
  const least = busy || !shown ? 0 : pace.slow || held || at - touched > ALONE ? 27 : 10;
  if (!ready || at - last < least) {
    drew = false;
    return wake();
  }
  life.step(at, still || !main.drawn ? 0 : Math.min(0.08, (at - last) / 1000));
  drew = true;
  last = at;
  for (const pane of seen) if (pane.check()) pane.draw(life, at);
  tellOf();
  if (still && told) return;
  if (pace.calm && !busy && told) {
    before = 0;
    retry ??= setTimeout(() => {
      retry = undefined;
      pace.calm = false;
      wake();
    }, AGAIN);
    return;
  }
  wake();
}

self.onmessage = ({ data }: MessageEvent<Told>) => {
  if (gone) return;
  switch (data.to) {
    case 'pane': {
      const { name, canvas } = data;
      let pane = panes[name];
      if (canvas) {
        const made = (pane = panes[name] = new Light(canvas));
        if (!made.gl) return give();
        canvas.addEventListener('webglcontextlost', (event) => {
          event.preventDefault();
          made.lose();
          if (told === made) told = undefined;
          if (made === panes[on]) say('lost');
        });
        canvas.addEventListener('webglcontextrestored', () => {
          made.begin();
          if (made === panes[on]) wake();
          else warm(made);
        });
      }
      if (!pane) return;
      pane.part = data.part;
      pane.seen = data.seen;
      if (data.size) {
        [pane.canvas.width, pane.canvas.height] = data.size;
        pane.drawn = 0;
        if (told === pane) told = undefined;
      }
      if (name !== on) warm(pane);
      break;
    }
    case 'on':
      if (on !== data.name) {
        on = data.name;
        if (on === 'wide') panes.wide?.pace.open();
      }
      told = undefined;
      tellOf();
      break;
    case 'clear':
      if (data.name !== on) panes[data.name]?.clear();
      return;
    case 'go':
      if (data.last) touched = clock();
      life.go(data.pose, Math.min(data.at, clock() + 200), still ? 0 : data.last, data.guess);
      break;
    case 'ink':
      life.colours(data.ink, data.soft && !still);
      if (data.soft) life.until = Math.max(life.until, clock() + 700);
      break;
    case 'strike':
      life.strikes[data.limb] = life.struck = data.at;
      break;
    case 'boughs':
      life.boughs = data.boughs;
      break;
    case 'bough':
      if (data.at >= 0) life.bough.at = data.at;
      life.bough.want = data.at >= 0 ? 1 : 0;
      if (still) life.bough.heat = life.bough.want;
      touched = clock();
      break;
    case 'hand': {
      const { hand } = life;
      if (data.x !== undefined && data.y !== undefined) {
        if (hand.pull < 0.05) [hand.x, hand.y] = [data.x, data.y];
        [hand.tx, hand.ty] = [data.x, data.y];
      }
      hand.want = data.want;
      touched = clock();
      break;
    }
    case 'still':
      still = data.on;
      break;
    case 'hide':
      hidden = data.on;
      break;
    case 'hold':
      held = data.on;
      break;
  }
  before = asked ? before : 0;
  if (still) {
    life.settle();
    for (const pane of Object.values(panes)) pane.drawn = Math.min(pane.drawn, SEEN - 1);
  }
  wake();
};

/** The one that opens is drawn once while nobody waits for it: the driver makes a shader ready when it is first used. */
function warm(pane: Light): void {
  if (gone || pane.warm || pane.lost || pane === panes[on]) return;
  try {
    if (!pane.check() || !life.known) return void setTimeout(() => warm(pane), 60);
  } catch {
    return give();
  }
  pane.draw(life, clock());
  pane.clear();
  pane.warm = true;
}
