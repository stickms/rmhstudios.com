/**
 * The daily boards' rows while they load (DailyPuzzleLeaderboard, FollowingBoard). A ranked row is a filled
 * `bg-site-bg-subtle` pill, the same colour as a skeleton, so the placeholder is the empty pill itself at the row's
 * height (py-2 around one line): five of them, where a 72px spinner used to stand in for a board of up to ten.
 */
export function RankRowsPending({ label, rows = 5 }: { label: string; rows?: number }) {
  return (
    <ol className="flex flex-col gap-2" role="status" aria-label={label}>
      {Array.from({ length: rows }, (_, i) => (
        <li key={i} aria-hidden className="h-10 rounded-site-sm bg-site-bg-subtle" />
      ))}
    </ol>
  );
}
