/**
 * Body mass index and daily energy needs. These are screening formulas for adults, not
 * diagnoses: BMI ignores muscle and build, and the calorie figures are estimates.
 */

export type BmiCategory = 'underweight' | 'normal' | 'overweight' | 'obese';

export const poundsToKg = (lb: number): number => lb * 0.45359237;
export const inchesToCm = (inches: number): number => inches * 2.54;

export function bmi(weightKg: number, heightCm: number): number {
  const m = heightCm / 100;
  return weightKg / (m * m);
}

/** The WHO adult bands. */
export function bmiCategory(value: number): BmiCategory {
  if (value < 18.5) return 'underweight';
  if (value < 25) return 'normal';
  if (value < 30) return 'overweight';
  return 'obese';
}

/** The weights, in kg, that give a BMI of 18.5 and 24.9 at this height. */
export function healthyRangeKg(heightCm: number): [number, number] {
  const m2 = (heightCm / 100) ** 2;
  return [18.5 * m2, 24.9 * m2];
}

export type Sex = 'female' | 'male';
export type Activity = 'sedentary' | 'light' | 'moderate' | 'active' | 'very-active';

export const ACTIVITY_FACTOR: Record<Activity, number> = {
  sedentary: 1.2,
  light: 1.375,
  moderate: 1.55,
  active: 1.725,
  'very-active': 1.9,
};

/** Basal metabolic rate by the Mifflin-St Jeor equation, in kcal per day. */
export function bmr(sex: Sex, weightKg: number, heightCm: number, ageYears: number): number {
  return 10 * weightKg + 6.25 * heightCm - 5 * ageYears + (sex === 'male' ? 5 : -161);
}

export const dailyCalories = (bmrValue: number, activity: Activity): number => bmrValue * ACTIVITY_FACTOR[activity];
