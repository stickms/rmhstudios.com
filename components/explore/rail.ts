/**
 * The rail for Explore's sections (`ExploreSections`): the hero's numbered index again, under "Explore" in the site's
 * sidebar from 1024px, with the current section's row marked. `trackSections` is the sections root's ref callback: one
 * IntersectionObserver whose box is a line across the middle of the window, so the section crossing the middle is the
 * current one: its hub is written on the root as `data-current`, and the stylesheet marks that hub's row. The rail is
 * the pointer's copy of the index (hidden from assistive tech), so nothing here is announced. It reacts to scrolling
 * only (no frame loop). Without script there is no rail: the hero's index links to the sections.
 */
export function trackSections(root: HTMLElement | null): (() => void) | undefined {
  if (!root || typeof IntersectionObserver === 'undefined') return undefined;
  // The rail is in the sidebar (`ExploreSidebarIndex`), outside `root`, and its portal may mount or move after this:
  // the current hub is written on `root` (`data-current`), and the stylesheet marks the rail's row from it, so a row
  // that mounts later is marked all the same.
  const sections = [...root.querySelectorAll<HTMLElement>('[data-xs-section]')];
  const crossing = new Set<HTMLElement>();

  // A browser without `:has()` cannot read the mark from the root (explore-sections.css), so the rail's rows carry it
  // themselves: every row in the document now, and every row that mounts later (the sidebar's copy is portalled in
  // after hydration and again on each visit), which a MutationObserver catches. Browsers with `:has()` skip all of it.
  const doc = root.ownerDocument;
  const rowsNeedMark =
    typeof CSS !== 'undefined' && typeof CSS.supports === 'function' && !CSS.supports('selector(:has(a))');
  let current: string | undefined;
  const markRows = () => {
    for (const row of doc.querySelectorAll<HTMLElement>('.xs-rail li[data-hub]')) {
      if (current && row.dataset.hub === current) row.dataset.current = '';
      else delete row.dataset.current;
    }
  };
  const rowsMounting =
    rowsNeedMark && typeof MutationObserver !== 'undefined' ? new MutationObserver(() => markRows()) : null;
  rowsMounting?.observe(doc.body, { childList: true, subtree: true });

  const mark = (hub: string | undefined) => {
    current = hub;
    if (hub) root.dataset.current = hub;
    else delete root.dataset.current;
    if (rowsNeedMark) markRows();
  };

  const io = new IntersectionObserver(
    (records) => {
      for (const rec of records) {
        const section = rec.target as HTMLElement;
        if (rec.isIntersecting) crossing.add(section);
        else crossing.delete(section);
      }
      const at = sections.find((s) => crossing.has(s));
      if (at) mark(at.dataset.hub);
      // Nothing crosses the middle only above the first section (the hero): no section is current there. Between two
      // sections (none is ever apart from the next) the last one marked stays.
      else if (sections[0] && sections[0].getBoundingClientRect().top > innerHeight / 2) mark(undefined);
    },
    { rootMargin: '-50% 0px -50% 0px' },
  );
  for (const s of sections) io.observe(s);
  return () => {
    io.disconnect();
    mark(undefined);
    rowsMounting?.disconnect();
  };
}
