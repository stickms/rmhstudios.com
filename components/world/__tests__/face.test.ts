// @vitest-environment node
/**
 * A post's face in the world (components/world/face.ts, docs/world.md "Posts as tiles"): the type is sized for the
 * reader, never below the flat page's body size on screen where it is read, and a face that holds less than its post
 * clamps the text rather than shrinking it.
 */
import { describe, expect, it } from 'vitest';
import { BODY, faceLayout, faceType, insetOf, INSET } from '../face';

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
