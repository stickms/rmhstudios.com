import { describe, expect, it } from 'vitest';
import { addPercent, beforePercentAdded, percentChange, percentOf, takePercent, whatPercent } from '@/lib/toolbox/percent';
import { salePrice, validateSale } from '@/lib/toolbox/discount';
import { MAX_SAVINGS_YEARS, projectSavings, requiredContribution } from '@/lib/toolbox/savings';
import { affordability, payment, rentVsBuy } from '@/lib/toolbox/home';
import { litresPer100km, tripCost } from '@/lib/toolbox/trip';

describe('percent', () => {
  it('answers the usual questions', () => {
    expect(percentOf(15, 200)).toBe(30);
    expect(whatPercent(50, 200)).toBe(25);
    expect(percentChange(80, 100)).toBe(25);
    expect(percentChange(100, 80)).toBe(-20);
    expect(addPercent(200, 10)).toBeCloseTo(220);
    expect(takePercent(200, 10)).toBeCloseTo(180);
    expect(beforePercentAdded(110, 10)).toBeCloseTo(100);
  });

  it('refuses to divide by zero', () => {
    expect(whatPercent(1, 0)).toBeNaN();
    expect(percentChange(0, 5)).toBeNaN();
    expect(beforePercentAdded(1, -100)).toBeNaN();
  });
});

describe('salePrice', () => {
  it('takes discounts one after the other, then adds tax', () => {
    const r = salePrice({ original: 100, discountPercent: 20, extraPercent: 10, taxPercent: 8 });
    expect(r.afterDiscount).toBeCloseTo(72);
    expect(r.savings).toBeCloseTo(28);
    expect(r.savingsPercent).toBeCloseTo(28);
    expect(r.tax).toBeCloseTo(5.76);
    expect(r.total).toBeCloseTo(77.76);
  });

  it('validates its inputs', () => {
    expect(validateSale({ original: 10, discountPercent: 101 })).toBe('discount');
    expect(validateSale({ original: -1, discountPercent: 1 })).toBe('original');
    expect(validateSale({ original: 10, discountPercent: 1, taxPercent: Number.NaN })).toBe('tax');
    expect(validateSale({ original: 10, discountPercent: 10, extraPercent: 5, taxPercent: 5 })).toBe('ok');
  });
});

describe('savings', () => {
  it('compounds yearly to the textbook figure', () => {
    const rows = projectSavings({ initial: 10_000, monthly: 0, annualRatePercent: 5, years: 10, compounding: 'yearly' });
    expect(rows).toHaveLength(10);
    expect(rows[9]?.balance).toBeCloseTo(16_288.95, 2);
  });

  it('adds contributions and splits them from interest', () => {
    const rows = projectSavings({ initial: 0, monthly: 100, annualRatePercent: 0, years: 2, compounding: 'monthly' });
    expect(rows[1]).toMatchObject({ contributions: 2400, interest: 0, balance: 2400 });
  });

  it('shows inflation-adjusted balances', () => {
    const [row] = projectSavings({ initial: 1000, monthly: 0, annualRatePercent: 0, years: 1, compounding: 'yearly', inflationPercent: 10 });
    expect(row?.realBalance).toBeCloseTo(909.09, 2);
  });

  it('solves the monthly contribution for a goal, and agrees with the projection', () => {
    const base = { initial: 1000, annualRatePercent: 6, years: 10, compounding: 'monthly' as const };
    const c = requiredContribution(50_000, base);
    const rows = projectSavings({ ...base, monthly: c });
    expect(rows[9]?.balance).toBeCloseTo(50_000, 4);
    expect(requiredContribution(2400, { initial: 0, annualRatePercent: 0, years: 2, compounding: 'yearly' })).toBe(100);
    expect(requiredContribution(1, { ...base, years: 0 })).toBeNaN();
    expect(MAX_SAVINGS_YEARS).toBeGreaterThan(0);
  });
});

describe('home', () => {
  it('computes a loan payment', () => {
    expect(payment(100_000, 6, 30)).toBeCloseTo(599.55, 2);
    expect(payment(1200, 0, 1)).toBe(100);
    expect(payment(1, 5, 0)).toBeNaN();
  });

  const afford = {
    annualIncome: 120_000,
    monthlyDebts: 500,
    annualRatePercent: 6,
    years: 30,
    downPayment: 60_000,
    propertyTaxPercent: 1.2,
    insuranceMonthly: 150,
    frontPercent: 28,
    backPercent: 36,
  };

  it('finds the price whose full monthly cost lands on the limit', () => {
    const r = affordability(afford);
    expect(r.maxPayment).toBeCloseTo(2800);
    expect(r.limitedBy).toBe('front');
    const cost = payment(r.maxLoan, 6, 30) + (r.maxPrice * 1.2) / 100 / 12 + 150;
    expect(cost).toBeCloseTo(r.maxPayment, 4);
    expect(r.maxPrice).toBe(r.maxLoan + 60_000);
  });

  it('uses the back ratio when other debt is heavy, and never goes negative', () => {
    expect(affordability({ ...afford, monthlyDebts: 2000 }).limitedBy).toBe('back');
    expect(affordability({ ...afford, annualIncome: 1000, downPayment: 0 }).maxPrice).toBe(0);
  });

  it('compares buying with renting year by year', () => {
    const r = rentVsBuy({
      price: 400_000,
      downPaymentPercent: 20,
      annualRatePercent: 6,
      loanYears: 30,
      propertyTaxPercent: 1.2,
      maintenancePercent: 1,
      insuranceMonthly: 120,
      closingPercent: 3,
      sellingPercent: 6,
      appreciationPercent: 3,
      monthlyRent: 2200,
      rentIncreasePercent: 3,
      investReturnPercent: 5,
      horizonYears: 15,
    });
    expect(r.years).toHaveLength(15);
    expect(r.years[0]?.year).toBe(1);
    expect(r.monthlyOwnership).toBeGreaterThan(2200);
    // Buying costs a lot up front, so it is behind in year one.
    expect(r.years[0]!.buyNetWorth).toBeLessThan(r.years[0]!.rentNetWorth);
    if (r.breakEvenYear !== null) {
      const y = r.years[r.breakEvenYear - 1]!;
      expect(y.buyNetWorth).toBeGreaterThanOrEqual(y.rentNetWorth);
    }
  });
});

describe('trip', () => {
  it('converts the three economy units to litres per 100 km', () => {
    expect(litresPer100km(10, 'l100')).toBe(10);
    expect(litresPer100km(20, 'kml')).toBe(5);
    expect(litresPer100km(25, 'mpg')).toBeCloseTo(9.409, 2);
    expect(litresPer100km(0, 'mpg')).toBeNaN();
  });

  it('prices a trip in either unit system', () => {
    const us = tripCost({ distance: 100, distanceUnit: 'mi', economy: 25, economyUnit: 'mpg', fuelPrice: 4, roundTrip: false, people: 1 });
    expect(us.gallons).toBeCloseTo(4, 6);
    expect(us.cost).toBeCloseTo(16, 6);
    const metric = tripCost({ distance: 150, distanceUnit: 'km', economy: 8, economyUnit: 'l100', fuelPrice: 1.5, roundTrip: true, people: 3 });
    expect(metric.litres).toBeCloseTo(24);
    expect(metric.cost).toBeCloseTo(36);
    expect(metric.perPerson).toBeCloseTo(12);
    expect(metric.perKm).toBeCloseTo(0.12);
  });
});
