/**
 * The rail beside Explore's sections (`ExploreSections`): the hero's numbered index again, sticky at the start of the
 * column from 1024px, with the current section's row marked. `trackSections` is the sections root's ref callback: one
 * IntersectionObserver whose box is a line across the middle of the window, so the section crossing the middle is the
 * current one, and `data-current` (with `aria-current` on its link) moves to that hub's row. The stylesheet draws the
 * marker and the hairline from it to the section. It reacts to scrolling only (no frame loop), and without script the
 * rail is still the list of links to the sections, with no row marked.
 */
export function trackSections(root: HTMLElement | null): (() => void) | undefined {
  if (!root || typeof IntersectionObserver === 'undefined') return undefined;
  const rows = new Map<string, HTMLElement>();
  for (const li of root.querySelectorAll<HTMLElement>('.xs-rail li[data-hub]')) rows.set(li.dataset.hub!, li);
  const sections = [...root.querySelectorAll<HTMLElement>('[data-xs-section]')];
  const crossing = new Set<HTMLElement>();
  let current: string | undefined;

  const mark = (hub: string | undefined) => {
    if (hub === current) return;
    const before = current && rows.get(current);
    if (before) {
      before.removeAttribute('data-current');
      before.querySelector('a')?.removeAttribute('aria-current');
    }
    current = hub;
    const row = hub && rows.get(hub);
    if (row) {
      row.setAttribute('data-current', '');
      row.querySelector('a')?.setAttribute('aria-current', 'location');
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
