interface AnimatedMainProps {
  children: React.ReactNode;
  className?: string;
}

/**
 * The reading column. It has no width of its own: site-shell.css gives every page the same box (one frame, the column
 * centred between the stem and an end track as wide as the stem, capped at 640px). There is no wider variant.
 */
export function AnimatedMain({ children, className }: AnimatedMainProps) {
  // A plain layout column, NOT a landmark: the `_site` shell already renders
  // the single <main id="main-content"> skip-link target around its Outlet.
  return (
    <div data-slot="site-main-column" className={className}>
      {children}
    </div>
  );
}
