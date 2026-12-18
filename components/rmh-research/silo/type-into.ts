/**
 * Put the first typed character into a field that is about to take the focus, so the next key lands after it. The field
 * is a controlled input: React writes its value back from state on its own schedule, which can be later than the
 * reader's second key on a busy frame. Setting the DOM value and sending the input event makes React's `onChange` see
 * the character at once, and the DOM already holds it whenever the next key comes.
 */
export function typeInto(field: HTMLInputElement, text: string): void {
  const set = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')?.set;
  if (set) set.call(field, text);
  else field.value = text;
  field.setSelectionRange?.(text.length, text.length);
  field.dispatchEvent(new Event('input', { bubbles: true }));
}
