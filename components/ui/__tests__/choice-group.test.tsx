import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import { ChoiceGroup, choiceKeyTarget } from '../choice-group';

const OPTIONS = [
  { value: 'rad', label: 'RAD' },
  { value: 'deg', label: 'DEG' },
  { value: 'grad', label: 'GRAD' },
] as const;

const render = (value: 'rad' | 'deg' | 'grad', description?: string) =>
  renderToStaticMarkup(
    <ChoiceGroup value={value} onChange={() => {}} options={OPTIONS} aria-label="Angle mode" description={description} />,
  );

describe('ChoiceGroup: a value chosen on a track (the radio pattern, built from kit Buttons)', () => {
  it('is one labelled radiogroup of Buttons with exactly one option checked', () => {
    const html = render('deg');
    expect(html.match(/role="radiogroup"/g)).toHaveLength(1);
    expect(html).toContain('aria-label="Angle mode"');
    expect(html.match(/role="radio"/g)).toHaveLength(3);
    expect(html.match(/data-slot="button"/g)).toHaveLength(3);
    expect(html.match(/aria-checked="true"/g)).toHaveLength(1);
    expect(html).toMatch(/aria-checked="true"[^>]*>.*?DEG/);
  });

  it('has one tab stop, the chosen option', () => {
    const html = render('grad');
    expect(html.match(/tabindex="0"/g)).toHaveLength(1);
    expect(html.match(/tabindex="-1"/g)).toHaveLength(2);
    expect(html).toMatch(/aria-checked="true" tabindex="0"/);
  });

  it('places the thumb by the chosen index', () => {
    expect(render('rad')).toContain('--choice-index:0');
    expect(render('grad')).toContain('--choice-index:2');
    expect(render('grad')).toContain('--choice-count:3');
  });

  it('wires the description by aria-describedby, and only when there is one', () => {
    const html = render('rad', 'Radians, the default.');
    const id = html.match(/aria-describedby="([^"]+)"/)?.[1];
    expect(id).toBeTruthy();
    expect(html).toContain(`id="${id}"`);
    expect(html).toContain('Radians, the default.');
    expect(render('rad')).not.toContain('aria-describedby');
  });

  it('arrows move and choose, wrapping; Home and End choose the ends', () => {
    expect(choiceKeyTarget('ArrowRight', 0, 3)).toBe(1);
    expect(choiceKeyTarget('ArrowDown', 2, 3)).toBe(0);
    expect(choiceKeyTarget('ArrowLeft', 0, 3)).toBe(2);
    expect(choiceKeyTarget('ArrowUp', 1, 3)).toBe(0);
    expect(choiceKeyTarget('Home', 2, 3)).toBe(0);
    expect(choiceKeyTarget('End', 0, 3)).toBe(2);
    expect(choiceKeyTarget('Tab', 0, 3)).toBeNull();
    expect(choiceKeyTarget('a', 0, 3)).toBeNull();
  });

  it('swaps Left and Right in a right-to-left page', () => {
    expect(choiceKeyTarget('ArrowLeft', 0, 3, true)).toBe(1);
    expect(choiceKeyTarget('ArrowRight', 0, 3, true)).toBe(2);
    expect(choiceKeyTarget('ArrowDown', 0, 3, true)).toBe(1);
  });
});
