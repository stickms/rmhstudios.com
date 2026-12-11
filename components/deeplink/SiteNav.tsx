/**
 * RMH Deeplink's site navigation: the header's section list with its dropdown panels (a wide screen), and the Menu, a
 * full-screen dialog that lists every section (a narrow screen, and the walk). Both are built from the nav data
 * (`lib/deeplink/nav.ts`), so the header, the menu and the footer agree. Everything is a real link in server HTML; the
 * scripts only open and close the panels. The current page carries `aria-current="page"` and its section `aria-current="true"`.
 */
import { useCallback, useEffect, useId, useRef, useState } from 'react';
import { Link, useRouterState } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { NAV_SECTIONS, normalizePath, sectionOfPath } from '@/lib/deeplink/nav';
import type { NavPath, NavSection } from '@/lib/deeplink/nav';
import { useClinicCopy } from './clinic/copy';
import { CLINIC_ROOMS, roomAnchor } from './clinic/rooms';
import { useNavLabels } from './nav-labels';
import { DlLink } from './shared';

const EXACT = { exact: true } as const;

/** The pages a section's panel lists: its own page first, under a label that says it is the whole. */
function usePanelItems(section: NavSection): { to: NavPath; label: string; all?: boolean }[] {
  const { t } = useTranslation('c-deeplink');
  const labels = useNavLabels();
  const items = section.items.map((to) => ({ to, label: labels.page(to) }));
  if (!section.to) return items;
  const all =
    section.id === 'capabilities'
      ? t('cap.all', { defaultValue: 'All six capabilities' })
      : t('nav.all-regions', { defaultValue: 'All eight plates' });
  return [{ to: section.to, label: all, all: true }, ...items];
}

function usePath() {
  return normalizePath(useRouterState({ select: (s) => s.location.pathname }));
}

function RoomLinks({ className }: { className?: string }) {
  const copy = useClinicCopy();
  return (
    <ul className={className}>
      {CLINIC_ROOMS.map((r, i) => (
        <li key={r.id}>
          <DlLink to="/deeplink" hash={roomAnchor(r.id)} className="dl-nl" activeOptions={{ exact: true, includeHash: true }}>
            <span className="dlc-ix" aria-hidden="true">
              {String(i + 1).padStart(2, '0')}
            </span>
            {copy[i]!.name}
          </DlLink>
        </li>
      ))}
    </ul>
  );
}

function SectionLinks({ section, className }: { section: NavSection; className?: string }) {
  const items = usePanelItems(section);
  return (
    <ul className={className} data-cols={items.length > 7 ? 2 : undefined}>
      {items.map((it) => (
        <li key={it.to}>
          <DlLink to={it.to} className="dl-nl" activeOptions={EXACT} data-all={it.all || undefined}>
            {it.label}
          </DlLink>
        </li>
      ))}
    </ul>
  );
}

/** The header's section list. A section with pages under it opens a panel; the others are links. */
export function PrimaryNav() {
  const { t } = useTranslation('c-deeplink');
  const labels = useNavLabels();
  const path = usePath();
  const here = sectionOfPath(path);
  const [open, setOpen] = useState<string | null>(null);
  const root = useRef<HTMLElement>(null);
  const base = useId();
  const pointer = useRef('');

  useEffect(() => setOpen(null), [path]);
  useEffect(() => {
    if (!open) return;
    const away = (e: PointerEvent) => {
      if (!root.current?.contains(e.target as Node)) setOpen(null);
    };
    document.addEventListener('pointerdown', away);
    return () => document.removeEventListener('pointerdown', away);
  }, [open]);

  const toggle = useCallback((id: string) => setOpen((o) => (o === id ? null : id)), []);
  const item = (id: string, label: string, current: boolean, panel: React.ReactNode) => {
    const pid = `${base}-${id}`;
    return (
      <li
        key={id}
        className="dlc-nav-item"
        data-open={open === id || undefined}
        onPointerEnter={(e) => e.pointerType === 'mouse' && setOpen(id)}
        onPointerLeave={(e) => e.pointerType === 'mouse' && setOpen((o) => (o === id ? null : o))}
        onKeyDown={(e) => {
          if (e.key === 'Escape' && open === id) {
            setOpen(null);
            (e.currentTarget.querySelector('button') as HTMLButtonElement | null)?.focus();
          }
        }}
        onBlur={(e) => {
          if (!e.currentTarget.contains(e.relatedTarget as Node | null)) setOpen((o) => (o === id ? null : o));
        }}
      >
        <button type="button" className="dlc-nav-btn" aria-expanded={open === id} aria-controls={pid} aria-current={current ? 'true' : undefined} onPointerDown={(e) => (pointer.current = e.pointerType)} onClick={() => (pointer.current === 'mouse' ? setOpen(id) : toggle(id))}>
          {label}
          <i className="dlc-chev" aria-hidden="true" />
        </button>
        <div id={pid} className="dlc-panel" hidden={open !== id}>
          {panel}
        </div>
      </li>
    );
  };
  return (
    <nav ref={root} className="dlc-nav" aria-label={t('nav.primary-label', { defaultValue: 'Primary' })}>
      <ul>
        {item('clinic', t('nav.section-clinic', { defaultValue: 'The clinic' }), false, <RoomLinks className="dlc-panel-list" />)}
        {NAV_SECTIONS.map((s) =>
          s.items.length === 0 && s.to ? (
            <li key={s.id} className="dlc-nav-item">
              <DlLink to={s.to} className="dlc-nav-link" activeOptions={EXACT} aria-current={path === s.to ? 'page' : here?.id === s.id ? 'true' : undefined}>
                {labels.section(s.id)}
              </DlLink>
            </li>
          ) : (
            item(s.id, labels.section(s.id), here?.id === s.id, <SectionLinks section={s} className="dlc-panel-list" />)
          ),
        )}
      </ul>
    </nav>
  );
}

/** The Menu button and the full-screen dialog it opens: every section, the current one open. */
export function SiteMenu({ always }: { always?: boolean }) {
  const { t } = useTranslation('c-deeplink');
  const labels = useNavLabels();
  const path = usePath();
  const here = sectionOfPath(path);
  const dlg = useRef<HTMLDialogElement>(null);
  const [open, setOpen] = useState(false);
  const close = useCallback(() => dlg.current?.close(), []);
  useEffect(() => {
    if (dlg.current?.open) dlg.current.close();
  }, [path]);
  // A followed link closes the Menu (a link to a room of the walk you are already on changes no path).
  useEffect(() => {
    const d = dlg.current;
    const onClick = (e: MouseEvent) => {
      if ((e.target as HTMLElement).closest('a')) d?.close();
    };
    d?.addEventListener('click', onClick);
    return () => d?.removeEventListener('click', onClick);
  }, []);
  const show = () => {
    const d = dlg.current;
    if (!d || d.open) return;
    d.showModal();
    setOpen(true);
    // The first stop is Close, not the wordmark: Enter there cannot send the reader somewhere by accident.
    d.querySelector<HTMLElement>('.dlc-menu-close')?.focus();
  };
  return (
    <>
      <button type="button" className="dlc-menu-btn" data-always={always || undefined} aria-haspopup="dialog" aria-expanded={open} onClick={show}>
        <i aria-hidden="true" />
        {t('nav.menu-label', { defaultValue: 'Menu' })}
      </button>
      <dialog
        ref={dlg}
        className="dlc-menu"
        aria-label={t('nav.menu-label', { defaultValue: 'Menu' })}
        onClose={() => setOpen(false)}
      >
        <div className="dlc-menu-top">
          <Link to="/deeplink" className="dlc-brand" aria-label={t('nav.brand-home', { defaultValue: 'RMH Deeplink, front page' })}>
            <i aria-hidden="true" />
            {t('clinic.brand', { defaultValue: 'RMH Deeplink' })}
          </Link>
          <button type="button" className="dlc-menu-close" onClick={close}>
            {t('nav.close', { defaultValue: 'Close' })}
            <i aria-hidden="true" />
          </button>
        </div>
        <nav className="dlc-menu-body" aria-label={t('nav.menu-label', { defaultValue: 'Menu' })}>
          <details className="dlc-menu-group">
            <summary>{t('nav.section-clinic', { defaultValue: 'The clinic' })}</summary>
            <RoomLinks />
          </details>
          {NAV_SECTIONS.map((s) =>
            s.items.length === 0 && s.to ? (
              <div key={s.id} className="dlc-menu-group dlc-menu-leaf">
                <DlLink to={s.to} activeOptions={EXACT} aria-current={path === s.to ? 'page' : here?.id === s.id ? 'true' : undefined}>
                  {labels.section(s.id)}
                </DlLink>
              </div>
            ) : (
              <details key={s.id} className="dlc-menu-group" open={here?.id === s.id || undefined}>
                <summary aria-current={here?.id === s.id ? 'true' : undefined}>{labels.section(s.id)}</summary>
                <SectionLinks section={s} />
              </details>
            ),
          )}
        </nav>
        <div className="dlc-menu-foot">
          <Link to="/deeplink" hash={roomAnchor(CLINIC_ROOMS[CLINIC_ROOMS.length - 1]!.id)} className="dlc-book">
            {t('clinic.book', { defaultValue: 'Book a chair' })}
          </Link>
        </div>
      </dialog>
    </>
  );
}
