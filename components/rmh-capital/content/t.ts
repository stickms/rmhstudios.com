/**
 * The translate function the content modules take. Every key in them is a
 * literal `t()` call so the extractor sees it; `t` is passed in so a module is
 * callable from a hook, a test or a route without React.
 */
export type CapT = (key: string, options: { defaultValue: string; [k: string]: unknown }) => string;

/** A figure printed as text: the number and, when there is one, its unit in a smaller size. */
export interface Figure {
  value: string;
  unit?: string;
  label: string;
}

/** A term on a ledger line: what it is, and what it says. */
export interface Term {
  k: string;
  v: string;
}
