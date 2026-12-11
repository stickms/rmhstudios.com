/**
 * Where a reader is on a Deeplink subpage and where to go from it: the breadcrumb with the way back to the walk, the
 * strip of sibling pages under a capability or a plate, the "On this page" list built from the page's own headings, and
 * the end of the page (the section's pages, and the previous and next page in the reading order). Paths and order come
 * from `lib/deeplink/nav.ts`; labels from `nav-labels.ts`.
 */
import { useEffect, useRef, useState } from 'react';
import { Link, useRouterState } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { adjacentPages, crumbsOf, normalizePath, sectionOfPath, sectionPages } from '@/lib/deeplink/nav';
import { useClinicCopy } from './clinic/copy';
import { CLINIC_ROOMS, roomAnchor } from './clinic/rooms';
import type { ClinicRoom } from './clinic/rooms';
import { useNavLabels } from './nav-labels';
import { DlLink } from './shared';

const EXACT = { exact: true } as const;
const usePath = () => normalizePath(useRouterState({ select: (s) => s.location.pathname }));

/** Under the header: the path to this page, each level a link, and the way back to the room on the walk. */
export function Breadcrumb({ room }: { room: ClinicRoom }) {
  const { t } = useTranslation('c-deeplink');
  const labels = useNavLabels();
  const copy = useClinicCopy();
  const path = usePath();
  const trail = crumbsOf(path);
  const name = copy[CLINIC_ROOMS.findIndex((r) => r.id === room.id)]!.name;
  return (
    <div className="dl-room">
      <nav className="dl-crumbs" aria-label={t('nav.breadcrumb', { defaultValue: 'Breadcrumb' })}>
        <ol>
          <li>
            <DlLink to="/deeplink" className="dl-nl" activeOptions={EXACT}>
              {t('clinic.brand', { defaultValue: 'RMH Deeplink' })}
            </DlLink>
          </li>
          {trail ? (
            <li>
              {trail.section.to && trail.page ? (
                <DlLink to={trail.section.to} className="dl-nl" activeOptions={EXACT}>
                  {labels.section(trail.section.id)}
                </DlLink>
              ) : (
                <span aria-current={trail.page ? undefined : 'page'}>{labels.section(trail.section.id)}</span>
              )}
            </li>
          ) : null}
          {trail?.page ? (
            <li>
              <span aria-current="page">{labels.page(trail.page)}</span>
            </li>
          ) : null}
        </ol>
      </nav>
      <Link to="/deeplink" hash={roomAnchor(room.id)} className="dl-room-back">
        <span aria-hidden="true" className="dl-room-arrow" />
        {t('clinic.back-to-room', { defaultValue: 'Back to the {{room}}', room: name })}
      </Link>
    </div>
  );
}

/** Under a capability or a plate: the other pages of its kind, as a strip that scrolls sideways on a phone. */
export function SiblingStrip() {
  const { t } = useTranslation('c-deeplink');
  const labels = useNavLabels();
  const path = usePath();
  const list = useRef<HTMLUListElement>(null);
  const sec = sectionOfPath(path);
  const show = !!sec && (sec.id === 'capabilities' || sec.id === 'atlas') && sec.to !== path;
  useEffect(() => {
    const ul = list.current;
    const cur = ul?.querySelector<HTMLElement>('[aria-current="page"]');
    if (!ul || !cur) return;
    ul.scrollLeft += cur.getBoundingClientRect().left - ul.getBoundingClientRect().left - 48;
  }, [path]);
  if (!show || !sec) return null;
  return (
    <nav className="dl-sibs" aria-label={t('nav.in-section', { defaultValue: 'In this section' })}>
      <ul ref={list}>
        {sec.items.map((to) => (
          <li key={to}>
            <DlLink to={to} className="dl-nl" activeOptions={EXACT}>
              {labels.page(to)}
            </DlLink>
          </li>
        ))}
      </ul>
    </nav>
  );
}

/** The end of every subpage: the section's pages where it has several, then the previous and next page. */
export function PageEnd() {
  const { t } = useTranslation('c-deeplink');
  const labels = useNavLabels();
  const path = usePath();
  const { prev, next } = adjacentPages(path);
  const group = sectionPages(path);
  const listed = group && (group.section.id === 'research' || group.section.id === 'about');
  if (!prev && !next && !listed) return null;
  return (
    <div className="dl-end">
      {listed && group ? (
        <nav className="dl-end-sec" aria-labelledby="dl-end-sec-h">
          <h2 id="dl-end-sec-h" className="dl-end-h">
            {t('nav.in-section', { defaultValue: 'In this section' })}
            <span className="dl-end-of">{labels.section(group.section.id)}</span>
          </h2>
          <ul>
            {group.pages.map((to) => (
              <li key={to}>
                <DlLink to={to} className="dl-nl" activeOptions={EXACT}>
                  {labels.page(to)}
                </DlLink>
              </li>
            ))}
          </ul>
        </nav>
      ) : null}
      <nav className="dl-pager" aria-label={t('nav.pager', { defaultValue: 'Previous and next page' })}>
        {prev ? (
          <DlLink to={prev} rel="prev" className="dl-pager-link" data-dir="prev">
            <span className="dl-pager-k">
              <span aria-hidden="true" className="dl-room-arrow" />
              {t('nav.prev-page', { defaultValue: 'Previous page' })}
            </span>
            <span className="dl-pager-v">{labels.page(prev)}</span>
          </DlLink>
        ) : (
          <span />
        )}
        {next ? (
          <DlLink to={next} rel="next" className="dl-pager-link" data-dir="next">
            <span className="dl-pager-k">
              {t('nav.next-page', { defaultValue: 'Next page' })}
              <span aria-hidden="true" className="dl-room-arrow dl-arrow-next" />
            </span>
            <span className="dl-pager-v">{labels.page(next)}</span>
          </DlLink>
        ) : null}
      </nav>
    </div>
  );
}

interface Head {
  id: string;
  text: string;
}

/** The page's own `h2`s that carry an id (the pages give their headings stable ids; the list never writes to the page). */
function collectHeads(): { el: HTMLElement; head: Head }[] {
  const out: { el: HTMLElement; head: Head }[] = [];
  for (const el of document.querySelectorAll<HTMLElement>('main h2[id]')) {
    if (el.closest('.dl-toc, .dl-end')) continue;
    const text = (el.textContent ?? '').replace(/\s+/g, ' ').trim();
    if (text) out.push({ el, head: { id: el.id, text } });
  }
  return out;
}

/**
 * "On this page": a sticky list at the start of a wide screen, a collapsible list under the breadcrumb on a small one.
 * Built from the page's headings after it mounts; the current heading is marked as you read, found with an
 * IntersectionObserver (no scroll listener).
 */
export function OnThisPage() {
  const { t } = useTranslation('c-deeplink');
  const path = usePath();
  const [heads, setHeads] = useState<Head[]>([]);
  const [active, setActive] = useState<string | undefined>();
  const [open, setOpen] = useState(false);
  const listId = 'dl-toc-list';

  useEffect(() => {
    setHeads([]);
    setActive(undefined);
    setOpen(false);
    let io: IntersectionObserver | undefined;
    const seen = new Set<Element>();
    const build = () => {
      io?.disconnect();
      seen.clear();
      const found = collectHeads();
      setHeads((old) => (old.length === found.length && old.every((h, i) => h.id === found[i]!.head.id) ? old : found.map((f) => f.head)));
      if (found.length < 2 || typeof IntersectionObserver === 'undefined') return;
      io = new IntersectionObserver(
        (entries) => {
          for (const e of entries) {
            if (e.isIntersecting) seen.add(e.target);
            else seen.delete(e.target);
          }
          const first = found.find((f) => seen.has(f.el));
          // Nothing in the reading band: the current heading is the last one above it.
          setActive(first ? first.head.id : found.filter((f) => f.el.getBoundingClientRect().top < 0).at(-1)?.head.id);
        },
        { rootMargin: '-80px 0px -60% 0px' },
      );
      for (const f of found) io.observe(f.el);
    };
    // The page may arrive after this list (a lazy route, a hydrating page): look again while it settles, then stop.
    let wait: ReturnType<typeof setTimeout> | undefined;
    const again = () => {
      clearTimeout(wait);
      wait = setTimeout(build, 60);
    };
    const body = document.querySelector('main .dl-main-body');
    const mo = new MutationObserver(again);
    if (body) mo.observe(body, { childList: true, subtree: true });
    const stop = setTimeout(() => mo.disconnect(), 4000);
    again();
    return () => {
      clearTimeout(stop);
      clearTimeout(wait);
      mo.disconnect();
      io?.disconnect();
    };
  }, [path]);

  return (
    <aside className="dl-toc" data-empty={heads.length < 2 || undefined} aria-label={t('nav.on-page', { defaultValue: 'On this page' })}>
      {heads.length >= 2 ? (
        <div className="dl-toc-in" data-open={open || undefined}>
          <button type="button" className="dl-toc-btn" aria-expanded={open} aria-controls={listId} onClick={() => setOpen((o) => !o)}>
            {t('nav.on-page', { defaultValue: 'On this page' })}
            <i className="dlc-chev" aria-hidden="true" />
          </button>
          <p className="dl-toc-h" aria-hidden="true">
            {t('nav.on-page', { defaultValue: 'On this page' })}
          </p>
          <ol id={listId} className="dl-toc-list">
            {heads.map((h) => (
              <li key={h.id}>
                <a href={`#${h.id}`} className="dl-nl" aria-current={active === h.id ? 'location' : undefined} onClick={() => setOpen(false)}>
                  {h.text}
                </a>
              </li>
            ))}
          </ol>
        </div>
      ) : null}
    </aside>
  );
}
