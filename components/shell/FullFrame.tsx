/**
 * Render this anywhere in a page to widen the shell's frame from 1240px to 1680px on a desktop, for a page whose
 * content is a drawing that needs the width (Explore's index), as shopify.com/editions does. Like `NoMargin`, it is a
 * marker, not a hook: site-shell.css reads it with `:has()`, so the server HTML is already the right frame and nothing
 * shifts on hydration. Renders nothing visible. Reading content inside the page keeps its own measure.
 */
export function FullFrame() {
  return <span hidden data-shell-frame="full" />;
}
