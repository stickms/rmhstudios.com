import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import { Keypad } from '../Keypad';
import { FN_KEYS, FN_NARROW, FN_WIDE, KEYS, MAIN, MAIN_KEYS, gridAreas, keyForInput, keyMove } from '../keys';

const html = renderToStaticMarkup(<Keypad onPress={() => {}} onType={() => {}} />);

describe('Keypad: two toolbars of kit Keycaps placed from one key table', () => {
  it('is two labelled toolbars with one tab stop each, every key a named Keycap', () => {
    expect(html.match(/role="toolbar"/g)).toHaveLength(2);
    expect(html).toContain('aria-label="Functions"');
    expect(html).toContain('aria-label="Numbers and operators"');
    const keys = html.match(/data-slot="keycap"/g) ?? [];
    expect(keys).toHaveLength(FN_KEYS.length + MAIN_KEYS.length);
    expect(html.match(/tabindex="0"/g)).toHaveLength(2);
    // A digit is named by its legend; every other key by its spoken name (the legend is an abbreviation or a glyph).
    const caps = html.match(/<button[^>]*data-slot="keycap"[^>]*>/g) ?? [];
    expect(caps.every((b) => /aria-label="[^"]+"/.test(b) || /data-key="k\d"/.test(b))).toBe(true);
    expect(html).toContain('aria-label="Square root"');
    expect(html).not.toMatch(/<button(?![^>]*data-slot="keycap")/);
  });

  it('stays left to right in every language and latches 2nd with aria-pressed', () => {
    expect(html).toMatch(/class="rmhcalc-keys" dir="ltr"/);
    expect(html).toMatch(/data-key="second"[^>]*aria-pressed="false"|aria-pressed="false"[^>]*data-key="second"/);
  });

  it('places every key of each matrix in its toolbar, and only those', () => {
    for (const matrix of [FN_WIDE, FN_NARROW]) for (const id of matrix.flat()) expect(FN_KEYS).toContain(id);
    for (const id of MAIN.flat()) expect(MAIN_KEYS).toContain(id);
    expect(gridAreas(MAIN)).toContain('"k0 k0 point equals"');
    for (const id of [...FN_KEYS, ...MAIN_KEYS]) expect(KEYS[id].id).toBe(id);
  });
});

describe('Keypad navigation and the keystroke echo', () => {
  it('arrows move in two dimensions without wrapping, and 0 is one stop', () => {
    expect(keyMove(MAIN, 'k5', 'ArrowRight')).toBe('k6');
    expect(keyMove(MAIN, 'k5', 'ArrowUp')).toBe('k8');
    expect(keyMove(MAIN, 'k0', 'ArrowRight')).toBe('point');
    expect(keyMove(MAIN, 'point', 'ArrowLeft')).toBe('k0');
    expect(keyMove(MAIN, 'divide', 'ArrowRight')).toBeNull();
    expect(keyMove(MAIN, 'equals', 'ArrowDown')).toBeNull();
    expect(keyMove(MAIN, 'k4', 'End')).toBe('minus');
    expect(keyMove(MAIN, 'k4', 'Home', true)).toBe('clear');
    expect(keyMove(FN_WIDE, 'sin', 'End', true)).toBe('fact');
    expect(keyMove(MAIN, 'k4', 'Tab')).toBeNull();
  });

  it('echoes typed digits, operators and the acting keys, never letters', () => {
    expect(keyForInput('7')).toBe('k7');
    expect(keyForInput('*')).toBe('multiply');
    expect(keyForInput('−')).toBe('minus');
    expect(keyForInput('^')).toBe('pow');
    expect(keyForInput('Enter')).toBe('equals');
    expect(keyForInput('Backspace')).toBe('back');
    expect(keyForInput('Escape')).toBe('clear');
    expect(keyForInput('e')).toBeNull();
    expect(keyForInput('x')).toBeNull();
  });
});
