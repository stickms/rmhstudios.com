/**
 * Writes a live readout by changing its text node's value, not by replacing the node. On this microsite a replaced
 * child (what `textContent =` does) invalidates the shell's `:has()` rules and costs a whole-page style pass, about
 * 11 ms at 1280px on a fast laptop; a changed value costs almost nothing. The readouts change up to 60 times a second.
 */
export function setText(el: Element | null | undefined, s: string) {
  if (!el) return;
  const first = el.firstChild;
  if (first && first.nodeType === 3 && !first.nextSibling) {
    if (first.nodeValue !== s) first.nodeValue = s;
  } else el.textContent = s;
}
