import { describe, expect, it } from 'vitest';
import { formatQuantity, parseQuantity, scaleRecipe } from '@/lib/toolbox/recipe';

describe('parseQuantity / formatQuantity', () => {
  it('reads whole numbers, fractions, mixed numbers and vulgar fractions', () => {
    expect(parseQuantity('2')).toBe(2);
    expect(parseQuantity('1 1/2')).toBe(1.5);
    expect(parseQuantity('3/4')).toBe(0.75);
    expect(parseQuantity('½')).toBe(0.5);
    expect(parseQuantity('1½')).toBe(1.5);
    expect(parseQuantity('2.5')).toBe(2.5);
    expect(parseQuantity('salt')).toBeNull();
    expect(parseQuantity('1/0')).toBeNull();
  });

  it('writes the fractions a cook reads', () => {
    expect(formatQuantity(1.5)).toBe('1 1/2');
    expect(formatQuantity(0.3333)).toBe('1/3');
    expect(formatQuantity(2)).toBe('2');
    expect(formatQuantity(1.99)).toBe('2');
    expect(formatQuantity(0.45)).toBe('0.45');
    expect(formatQuantity(12.2)).toBe('12.2');
  });
});

describe('scaleRecipe', () => {
  it('scales the leading quantity of each line and leaves the rest alone', () => {
    const out = scaleRecipe('2 cups flour\n1 1/2 tsp salt\nA pinch of pepper\n1/2 cup milk', 2);
    expect(out).toBe('4 cups flour\n3 tsp salt\nA pinch of pepper\n1 cup milk');
  });

  it('scales ranges, keeps indentation and handles unicode fractions', () => {
    expect(scaleRecipe('  2-3 apples\n½ cup sugar', 3)).toBe('  6-9 apples\n1 1/2 cup sugar');
  });

  it('returns the text unchanged for a bad factor', () => {
    expect(scaleRecipe('2 eggs', 0)).toBe('2 eggs');
    expect(scaleRecipe('2 eggs', Number.NaN)).toBe('2 eggs');
  });
});
