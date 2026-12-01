import { describe, expect, it } from 'vitest';
import { ACTIVITY_FACTOR, bmi, bmiCategory, bmr, dailyCalories, healthyRangeKg, inchesToCm, poundsToKg } from '@/lib/toolbox/health';
import { PAPER_SIZES, aspectRatio, mmToInches, mmToPixels, scaleHeight, scaleWidth } from '@/lib/toolbox/paper';

describe('health', () => {
  it('computes BMI and its bands', () => {
    expect(bmi(70, 175)).toBeCloseTo(22.86, 2);
    expect(bmiCategory(18.4)).toBe('underweight');
    expect(bmiCategory(18.5)).toBe('normal');
    expect(bmiCategory(25)).toBe('overweight');
    expect(bmiCategory(30)).toBe('obese');
  });

  it('gives the healthy range for a height and converts imperial input', () => {
    const [low, high] = healthyRangeKg(175);
    expect(low).toBeCloseTo(56.66, 1);
    expect(high).toBeCloseTo(76.26, 1);
    expect(poundsToKg(154.32)).toBeCloseTo(70, 1);
    expect(inchesToCm(69)).toBeCloseTo(175.26, 2);
  });

  it('uses Mifflin-St Jeor for BMR and scales it for activity', () => {
    expect(bmr('male', 80, 180, 30)).toBeCloseTo(1780);
    expect(bmr('female', 60, 165, 30)).toBeCloseTo(1320.25);
    expect(dailyCalories(1500, 'light')).toBeCloseTo(1500 * ACTIVITY_FACTOR.light);
  });
});

describe('paper and aspect ratio', () => {
  it('has A-series sheets that halve each other', () => {
    const a = (id: string) => PAPER_SIZES.find((p) => p.id === id)!.mm;
    expect(a('A4')).toEqual([210, 297]);
    expect(a('A3')[0]).toBeCloseTo(a('A4')[1], -1);
  });

  it('converts to pixels at a resolution', () => {
    expect(mmToPixels(210, 300)).toBe(2480);
    expect(mmToPixels(297, 300)).toBe(3508);
    expect(mmToInches(25.4)).toBe(1);
  });

  it('finds the simplest ratio', () => {
    expect(aspectRatio(1920, 1080)).toEqual([16, 9]);
    expect(aspectRatio(1366, 768)).toEqual([16, 9]);
    expect(aspectRatio(1000, 1000)).toEqual([1, 1]);
    expect(aspectRatio(0, 5)).toBeNull();
  });

  it('keeps the shape when one side changes', () => {
    expect(scaleHeight(1920, 1080, 1280)).toBe(720);
    expect(scaleWidth(1920, 1080, 540)).toBe(960);
  });
});
