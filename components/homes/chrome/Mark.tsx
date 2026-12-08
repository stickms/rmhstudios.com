/**
 * The RMHHomes mark: a pitched roof whose floor line runs past both walls as a survey lot line, with a tick at each
 * end. One object that is the nav emblem, the footer rule's end-stop, the menu's glyph and (on the index) the pin.
 * `open` leaves the right wall off: the 404's house that is not there.
 */
export function Mark({ open = false, className }: { open?: boolean; className?: string }) {
  return (
    <svg
      className={className}
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.6"
      strokeLinecap="square"
      strokeLinejoin="miter"
      aria-hidden="true"
      focusable="false"
    >
      {open ? <path className="hm-roof" d="M5 18V10.5L12 4.5l4.2 3.6" /> : <path className="hm-roof" d="M5 18V10.5L12 4.5l7 6V18" />}
      <path d="M0.8 18H23.2" />
      <path d="M0.8 15.6v4.8M23.2 15.6v4.8" strokeWidth="1.2" />
    </svg>
  );
}
