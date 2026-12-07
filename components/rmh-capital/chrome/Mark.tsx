/** The firm's mark: an axis corner with one tick, drawn in the current colour. */
export function Mark({ className = '' }: { className?: string }) {
  return (
    <svg className={`rc-mark ${className}`.trim()} viewBox="0 0 20 20" aria-hidden="true" focusable="false">
      <path d="M3.5 2.5v14h14M11 16.5v-4.5" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="square" />
    </svg>
  );
}
