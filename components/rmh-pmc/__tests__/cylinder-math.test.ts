import { describe, expect, it } from 'vitest';
import {
  angleForFace,
  FACE_LIGHT_FLOOR,
  faceFacing,
  faceLight,
  faceStep,
  frontFace,
  normalise,
  ringRadius,
  snapAngle,
  throwDuration,
  throwTarget,
} from '../motion/cylinder-math';

describe('cylinder maths', () => {
  it('spaces five faces 72 degrees apart', () => {
    expect(faceStep(5)).toBe(72);
  });

  it('normalises into (-180, 180]', () => {
    expect(normalise(190)).toBe(-170);
    expect(normalise(-190)).toBe(170);
    expect(normalise(360)).toBe(0);
    expect(normalise(180)).toBe(180);
    expect(normalise(-180)).toBe(180);
    expect(normalise(725)).toBe(5);
  });

  it('puts the ring radius where neighbouring faces meet', () => {
    // 5 faces of 420px: apothem = 210 / tan(36deg)
    expect(ringRadius(420, 5)).toBeCloseTo(289.04, 1);
    expect(ringRadius(420, 5, 24)).toBeCloseTo(313.04, 1);
  });

  it('snaps to the nearest face and keeps whole turns', () => {
    expect(snapAngle(40, 5)).toBe(72);
    expect(snapAngle(35, 5)).toBe(0);
    expect(snapAngle(30, 5)).toBe(0);
    expect(snapAngle(-40, 5)).toBe(-72);
    expect(snapAngle(-1000, 5)).toBe(-1008);
    expect(snapAngle(0.4, 5)).toBe(0);
  });

  it('names the face in front, LTR and RTL', () => {
    expect(frontFace(0, 5, 1)).toBe(0);
    expect(frontFace(-72, 5, 1)).toBe(1);
    expect(frontFace(-150, 5, 1)).toBe(2);
    expect(frontFace(72, 5, -1)).toBe(1);
    expect(frontFace(-72, 5, -1)).toBe(4);
    expect(frontFace(-360 * 3 - 72, 5, 1)).toBe(1);
  });

  it('turns to a face by the shortest way', () => {
    expect(angleForFace(0, 1, 5, 1)).toBe(-72);
    expect(angleForFace(0, 4, 5, 1)).toBe(72); // 4 is one step the other way
    expect(angleForFace(-350, 0, 5, 1)).toBe(-360);
    expect(angleForFace(0, 1, 5, -1)).toBe(72);
    expect(frontFace(angleForFace(123, 3, 5, 1), 5, 1)).toBe(3);
  });

  it('throws further when thrown harder, always landing on a face', () => {
    const soft = throwTarget(0, 100, 5);
    const hard = throwTarget(0, 800, 5);
    expect(Math.abs(hard)).toBeGreaterThan(Math.abs(soft));
    for (const v of [-900, -333, -10, 0, 17, 250, 5000]) {
      const t = throwTarget(10, v, 5);
      expect(Math.abs(t / 72 - Math.round(t / 72))).toBeLessThan(1e-9);
    }
    expect(throwTarget(0, 5000, 5)).toBe(throwTarget(0, 900, 5));
    expect(throwTarget(0, -300, 5)).toBeLessThan(0);
  });

  it('keeps throw time between its bounds', () => {
    expect(throwDuration(0, 72, 5000)).toBe(0.55);
    expect(throwDuration(0, 720, 10)).toBe(2.2);
    expect(throwDuration(0, 72, 200)).toBeCloseTo(1.08, 2);
  });

  it('lights the front face fully and the back face least', () => {
    expect(faceLight(0, 0, 5, 1)).toBeCloseTo(1, 5);
    expect(faceLight(0, 1, 5, 1)).toBeLessThan(faceLight(0, 0, 5, 1));
    expect(faceLight(0, 2, 5, 1)).toBeCloseTo(FACE_LIGHT_FLOOR, 2);
  });

  it('faces the reader fully in front and not at all behind', () => {
    expect(faceFacing(0, 0, 5, 1)).toBeCloseTo(1, 5);
    expect(faceFacing(0, 2, 5, 1)).toBe(0);
  });

  it('never lights a face below the floor', () => {
    for (let a = 0; a < 360; a += 7) for (let i = 0; i < 5; i++) expect(faceLight(a, i, 5, 1)).toBeGreaterThanOrEqual(FACE_LIGHT_FLOOR - 1e-9);
  });
});
