// @vitest-environment node
/**
 * A post's face in the world (components/world/face.ts, docs/world.md "Posts as tiles"): the type is sized for the
 * reader, never below the flat page's body size on screen where it is read, and a face that holds less than its post
 * clamps the text rather than shrinking it.
 */
import { describe, expect, it } from 'vitest';
import { BODY, BODY_TOUCH, faceLayout, faceType, fitFace, insetOf, INSET } from '../face';

const post = { kind: 'text', w: 640, h: 180, body: 'A post that runs on for a while.', avatar: '/a.png' };

describe('faceType', () => {
  it('renders the body at least the page body size at the reading scale', () => {
    for (const scale of [0.45, 0.5, 0.6, 0.8]) {
      const t = faceType(scale);
      expect(t.body * scale).toBeGreaterThanOrEqual(BODY - 0.25);
    }
  });
  it('is never below the page body size, nor more than 2.4 times it', () => {
    expect(faceType(1.5).body).toBe(BODY);
    expect(faceType(0.1).body).toBe(2.4 * BODY);
    expect(faceType(Number.NaN).body).toBe(BODY);
  });
  it('on a touch screen renders the body at the feed reading size, 17px (a phone: the reading scale 0.75)', () => {
    expect(BODY_TOUCH).toBe(17);
    for (const scale of [0.56, 0.75, 0.88]) expect(faceType(scale, BODY_TOUCH).body * scale).toBeGreaterThanOrEqual(BODY_TOUCH - 0.25);
    expect(faceType(1.2, BODY_TOUCH).body).toBe(BODY_TOUCH);
  });
  it('sets the handle a step smaller and the line a little over the size', () => {
    const t = faceType(0.5);
    expect(t.meta).toBeLessThan(t.body);
    expect(t.line).toBeGreaterThan(t.body);
  });
});

describe('insetOf', () => {
  it('leaves a gap between tiles, less on a block too small to give it', () => {
    expect(insetOf(640, 180)).toBe(INSET);
    expect(insetOf(640, 20)).toBeCloseTo(2.4);
  });
});

describe('faceLayout', () => {
  const t = faceType(0.5);
  it('lays a post out as the page does: the avatar, the name line, then the body at the body size', () => {
    const l = faceLayout(post, 628, 168, t);
    expect(l.mode).toBe('post');
    expect(l.picture).toMatchObject({ x: l.pad, y: l.pad, round: true, src: 'avatar' });
    expect(l.photo).toBe(false);
    expect(l.textX0).toBeGreaterThan(l.pad + l.picture!.size);
    expect(l.titleSize).toBe(t.body);
    expect(l.bodyTop).toBeGreaterThan(l.titleTop + l.titleSize);
    expect(l.bodyRows).toBeGreaterThanOrEqual(1);
    // Every body line fits on the face.
    expect(l.bodyTop + l.bodyRows * t.line).toBeLessThanOrEqual(168 - l.pad + 1e-6);
  });
  it('fits more lines on a taller face, at the same size: it clamps, never shrinks', () => {
    const short = faceLayout(post, 628, 168, t);
    const tall = faceLayout(post, 628, 400, t);
    expect(tall.bodyRows).toBeGreaterThan(short.bodyRows);
    expect(tall.titleSize).toBe(short.titleSize);
  });
  it('uses the whole width for a post without a picture', () => {
    const l = faceLayout({ ...post, avatar: undefined }, 628, 168, t);
    expect(l.picture).toBeNull();
    expect(l.textX0).toBe(l.pad);
  });
  it('makes a short block a row, its one line as large as the row allows, and round only for an avatar', () => {
    const person = faceLayout({ kind: 'media', w: 640, h: 52, body: '', avatar: '/a.png' }, 628, 40, t);
    expect(person.mode).toBe('row');
    expect(person.picture).toMatchObject({ round: true, src: 'avatar' });
    expect(person.pad).toBeLessThanOrEqual(3);
    expect(person.titleLines).toBe(1);
    expect(person.titleSize).toBeLessThanOrEqual(t.body);
    expect(person.titleLine).toBeLessThanOrEqual(40 - 2 * person.pad + 1e-6);
    // A row as tall as the body line takes the body size whole.
    expect(faceLayout({ kind: 'media', w: 640, h: 30, body: '', avatar: '/a.png' }, 628, 24, faceType(1)).titleSize).toBe(BODY);
    const thumb = faceLayout({ kind: 'media', w: 640, h: 52, body: '', image: '/t.png' }, 628, 40, t);
    expect(thumb.picture).toMatchObject({ round: false, src: 'image' });
  });
  it("puts a post's own photo under its body, in its shape, with the avatar in the author line", () => {
    const l = faceLayout({ ...post, h: 400, image: '/p.png' }, 628, 388, t);
    expect(l.mode).toBe('post');
    expect(l.picture).toMatchObject({ round: true, src: 'avatar' });
    expect(l.photo).toBe(true);
    // The photo keeps at least 40% of the face under the body lines.
    expect(388 - l.pad - (l.bodyTop + l.bodyRows * t.line)).toBeGreaterThanOrEqual(0.4 * 388);
    // A post with no avatar shows its photo at the start edge in its own shape instead.
    expect(faceLayout({ ...post, avatar: undefined, image: '/p.png' }, 628, 168, t).picture).toMatchObject({ round: false, src: 'image' });
  });
  it('shows about two body lines on a 150px post at the nearest tiles', () => {
    const near = faceType(1);
    const l = faceLayout(post, 900 - 2 * INSET, 150 - 2 * INSET, near);
    expect(l.bodyRows).toBeGreaterThanOrEqual(2);
  });
  it('lets a picture not much wider than tall fill its face', () => {
    expect(faceLayout({ kind: 'media', w: 300, h: 200, body: '', image: '/a.png' }, 288, 188, t).mode).toBe('fill');
  });
});

describe('fitFace', () => {
  // The reader's type where the nearest posts sit (scale about 0.5), and a post as the page sets it: a 96px row, its
  // body on two lines (the harness feed's Ada Lovelace), so its face is 84px tall, the row less its inset.
  const t = faceType(0.5);
  const ada = { kind: 'text', w: 640, h: 96, body: 'Spent the morning rebuilding the synth patch from scratch. The filter finally sits right in the mix.', avatar: '/a.png', lines: 2 };
  it("keeps a two-line post's body at its real row height, stepping its type down", () => {
    // At the reader's size the name line alone fills the face.
    expect(faceLayout(ada, 628, 84, t).mode).toBe('row');
    const { type, layout } = fitFace(ada, 628, 84, t);
    expect(layout.mode).toBe('post');
    expect(layout.bodyRows).toBeGreaterThanOrEqual(2);
    expect(type.body).toBeLessThan(t.body);
    expect(type.body).toBeGreaterThanOrEqual(BODY);
    expect(layout.bodyTop + layout.bodyRows * type.line).toBeLessThanOrEqual(84 - layout.pad + 1e-6);
  });
  it('asks one body line of a one-line post, so it keeps a larger size', () => {
    const one = fitFace({ ...ada, lines: 1 }, 628, 84, t);
    const two = fitFace(ada, 628, 84, t);
    expect(one.layout.bodyRows).toBeGreaterThanOrEqual(1);
    expect(one.type.body).toBeGreaterThanOrEqual(two.type.body);
  });
  it("leaves a face that fits at the reader's size, and anything but a post, as it is", () => {
    expect(fitFace(post, 628, 400, t).type).toBe(t);
    const person = { kind: 'media', w: 640, h: 52, body: '', avatar: '/a.png' };
    expect(fitFace(person, 628, 40, t).type).toBe(t);
  });
  it("never goes below the page's own size, and keeps what body it can there", () => {
    const tiny = fitFace({ ...ada, lines: 3 }, 628, 44, t);
    expect(tiny.type.body).toBeGreaterThanOrEqual(BODY);
    expect(tiny.layout.mode === 'post' ? tiny.layout.bodyRows : 0).toBeGreaterThanOrEqual(1);
  });
});
