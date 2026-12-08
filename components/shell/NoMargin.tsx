/**
 * Render this anywhere in a page to leave the shell's margin (search, trending, who to follow) out. The frame does not
 * change: the end track stays, empty, so the column has the same box as on every other page (site-shell.css, "ONE FRAME
 * FOR EVERY PAGE"), and search and the account move into the stem's brand row. It is a marker, not a hook: site-shell.css
 * reads it with `:has()`, so the server HTML is already right and nothing shifts on hydration. Renders nothing visible.
 */
export function NoMargin() {
  return <span hidden data-shell-margin="off" />;
}
