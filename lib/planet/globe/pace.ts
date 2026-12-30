/**
 * How much of the light a machine is asked for (worker.ts): fewer pixels when frames come late, then fewer frames, then
 * only what a hand asks for, and in the end none.
 *
 * Late is late for this screen. A phone that saves its battery shows 30 frames a second however little is drawn, and drawing
 * less would only blur it. So before anything is taken away the light leaves a few frames alone and looks how often the
 * screen comes round by itself.
 */

/** Frames left alone to hear the screen's own rate. */
const HEAR = 5;
/** How long frames may take before the light gives way, ms, on a screen of 60 a second. */
const LATE = 22;

export class Pace {
  /** The share of the canvas's pixels that is drawn. */
  share = 1;
  /** Every other frame, while nothing is under way. */
  slow = false;
  /** Only while something is under way. */
  calm = false;
  /** Not even that. */
  hopeless = false;
  /** The processor draws it, there is no graphics card. */
  dear = false;
  /** What the screen takes from frame to frame, ms. */
  beat = 16;
  private mean = 16;
  private late = 0;
  private fine = 0;
  /** Frames that must be on time before there are more pixels again: more each time, so that it does not go to and fro. */
  private wait = 150;
  private worst = 0;
  private hear = 0;
  private heard = 99;

  private get limit(): number {
    return Math.max(LATE, this.beat * 1.35);
  }
  /** Whether it has little to spare: what else goes on, a page that scrolls, comes first. */
  get strained(): boolean {
    return this.dear || this.share < 1 || this.slow || this.mean > this.beat * 1.15;
  }

  /** The screen came round `gap` ms after the last time, when something was `drawn` or not. Whether to draw now. */
  next(gap: number, drawn: boolean, busy: boolean): boolean {
    // It was asleep.
    if (gap > 250) return true;
    if (this.hear) {
      this.heard = Math.min(this.heard, gap);
      if (--this.hear && !busy) return false;
      this.hear = 0;
      this.beat = Math.min(50, Math.max(16, this.heard));
      if (this.mean > this.limit) this.less();
      else this.mean = this.beat;
      return true;
    }
    if (gap < this.beat) this.beat += (Math.max(16, gap) - this.beat) * 0.1;
    if (!drawn) return true;
    this.mean += (Math.min(gap, 100) - this.mean) * 0.08;
    if (this.mean > this.limit) {
      this.fine = 0;
      this.late += gap > 2 * this.limit ? 4 : 1;
      if (this.late < 12) return true;
      this.late = 0;
      if (busy) this.less();
      else [this.hear, this.heard] = [HEAR, 99];
      return !this.hear;
    }
    this.late = this.worst = 0;
    if (this.share < 1 && this.mean < Math.max(18, this.beat * 1.12) && ++this.fine > this.wait) {
      this.share = Math.min(1, this.share * 1.25);
      this.fine = 0;
    }
    return true;
  }
  private less(): void {
    const { mean } = this;
    // One late moment is no reason to draw fewer frames.
    if (this.share === 0.5 && ++this.worst < 5) return;
    this.worst = 0;
    this.mean = this.beat;
    if (this.share > 0.5) {
      this.share = Math.max(0.5, this.share * 0.78);
      this.wait = Math.min(2400, this.wait * 2);
    } else if (!this.slow) this.slow = true;
    else if (!this.calm) this.calm = mean > 45;
    else this.hopeless = mean > 60;
  }
  /** An opening begins with fewer pixels, and has them all soon after it is there. */
  open(): void {
    if (this.share <= 0.75) return;
    this.share = 0.75;
    this.fine = this.wait - 40;
  }
}
