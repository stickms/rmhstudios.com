/**
 * The firm's mark: the geometric hexagon, a ring with a dot at its centre. The ring takes the current colour; the dot
 * is the emerald ink (mint on deep), so the mark follows its ground without a variant of its own.
 */
export function Mark({ className = '' }: { className?: string }) {
  return (
    <svg className={`rc-mark ${className}`.trim()} viewBox="0 0 100 100" aria-hidden="true" focusable="false">
      <path
        className="rc-mark-ring"
        d="M50 4 90 27v46L50 96 10 73V27Zm0 20L27.5 37v26L50 76l22.5-13V37Z"
        fill="currentColor"
        fillRule="evenodd"
      />
      <circle className="rc-mark-dot" cx="50" cy="50" r="7" />
    </svg>
  );
}
