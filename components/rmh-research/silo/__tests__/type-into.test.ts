// @vitest-environment node
import { afterEach, describe, expect, it, vi } from 'vitest';
import { typeInto } from '../type-into';

/** The pieces of the DOM the helper touches: an input class whose `value` is an accessor, and an event it can send. */
class FakeInput {
  private held = '';
  selection: [number, number] | null = null;
  events: string[] = [];
  set value(v: string) {
    this.held = v;
  }
  get value(): string {
    return this.held;
  }
  setSelectionRange(a: number, b: number) {
    this.selection = [a, b];
  }
  dispatchEvent(e: Event) {
    // what React's onChange would read at that moment
    this.events.push(`${e.type}:${this.held}`);
    return true;
  }
}

afterEach(() => vi.unstubAllGlobals());

describe('typing the first key into the search field', () => {
  it('writes the character into the field and tells it, with the caret after it', () => {
    vi.stubGlobal('HTMLInputElement', FakeInput);
    const field = new FakeInput();
    typeInto(field as unknown as HTMLInputElement, 'q');
    expect(field.value).toBe('q');
    expect(field.events).toEqual(['input:q']);
    expect(field.selection).toEqual([1, 1]);
    // the next key is typed after it, not over an empty field
    field.value = field.value + 'u';
    expect(field.value).toBe('qu');
  });
});
