/**
 * The flyover's one way to write an inline style (plan P-1): remember what an element had, write, and put it back.
 *
 * A property the page itself had set inline (an `.arrive` fade's `opacity`, a virtualiser's `transform`) is restored to
 * that value and priority, never just removed. An element that had no `style` attribute at all gets none back: a
 * browser leaves `style=""` behind once a property was written and removed, and the DOM after teardown must serialise
 * exactly as it did before the engine started (FR-12, N10).
 */
interface Saved {
  value: string;
  priority: string;
}
interface Entry {
  hadStyleAttr: boolean;
  props: Map<string, Saved>;
}

export class StyleSaver {
  private readonly entries = new Map<HTMLElement, Entry>();

  /** Remember `prop` as the element has it now (once; later calls keep the first copy). */
  remember(el: HTMLElement, prop: string): void {
    let entry = this.entries.get(el);
    if (!entry) {
      entry = { hadStyleAttr: el.hasAttribute('style'), props: new Map() };
      this.entries.set(el, entry);
    }
    if (!entry.props.has(prop)) {
      entry.props.set(prop, { value: el.style.getPropertyValue(prop), priority: el.style.getPropertyPriority(prop) });
    }
  }

  /** The value the page had before the engine first wrote `prop` ('' when none). */
  original(el: HTMLElement, prop: string): string {
    return this.entries.get(el)?.props.get(prop)?.value ?? el.style.getPropertyValue(prop);
  }

  set(el: HTMLElement, prop: string, value: string): void {
    this.remember(el, prop);
    el.style.setProperty(prop, value);
  }

  /** Put one property back (to its saved value) and forget it. */
  restore(el: HTMLElement, prop: string): void {
    const entry = this.entries.get(el);
    const saved = entry?.props.get(prop);
    if (!entry || !saved) return;
    if (saved.value === '') el.style.removeProperty(prop);
    else el.style.setProperty(prop, saved.value, saved.priority);
    entry.props.delete(prop);
    if (entry.props.size === 0) {
      if (!entry.hadStyleAttr && el.getAttribute('style') === '') el.removeAttribute('style');
      this.entries.delete(el);
    }
  }

  /** Put every property of one element back. */
  restoreElement(el: HTMLElement): void {
    const entry = this.entries.get(el);
    if (!entry) return;
    for (const prop of [...entry.props.keys()]) this.restore(el, prop);
  }

  restoreAll(): void {
    for (const el of [...this.entries.keys()]) this.restoreElement(el);
  }

  has(el: HTMLElement, prop: string): boolean {
    return this.entries.get(el)?.props.has(prop) ?? false;
  }

  get size(): number {
    return this.entries.size;
  }
}
