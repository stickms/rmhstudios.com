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

  const mark = (hub: string | undefined) => {
    if (hub) root.dataset.current = hub;
    else delete root.dataset.current;
    // The same mark on the rail's rows that are mounted now, for a browser without `:has()`, which cannot read it from
    // the root (explore-sections.css).
    for (const row of root.ownerDocument.querySelectorAll<HTMLElement>('.xs-rail li[data-hub]')) {
      if (hub && row.dataset.hub === hub) row.dataset.current = '';
      else delete row.dataset.current;
    }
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
  };
}
