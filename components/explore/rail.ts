/**
 * The rail for Explore's sections (`ExploreSections`): the hero's numbered index again, under "Explore" in the site's
 * sidebar from 1024px, with the current section's row marked. `trackSections` is the sections root's ref callback: one
 * IntersectionObserver whose box is a line across the middle of the window, so the section crossing the middle is the
 * current one, and `data-current` moves to that hub's row. The stylesheet fills the row's marker. The rail is the
 * pointer's copy of the index (hidden from assistive tech), so nothing here is announced. It reacts to scrolling only
 * (no frame loop). Without script there is no rail: the hero's index links to the sections.
 */
export function trackSections(root: HTMLElement | null): (() => void) | undefined {
  if (!root || typeof IntersectionObserver === 'undefined') return undefined;
  // The rail is portalled into the sidebar (`SidebarLocal`), outside `root`, and may mount after it: a row is looked up
  // when it is marked.
  const row = (hub: string) => document.querySelector<HTMLElement>(`.xs-rail li[data-hub="${hub}"]`);
  const sections = [...root.querySelectorAll<HTMLElement>('[data-xs-section]')];
  const crossing = new Set<HTMLElement>();
  let current: string | undefined;

  const mark = (hub: string | undefined) => {
    if (hub === current) return;
    if (current) row(current)?.removeAttribute('data-current');
    current = hub;
    if (hub) row(hub)?.setAttribute('data-current', '');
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
