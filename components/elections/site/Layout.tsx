/**
 * RMH Elections layout: the microsite's own furniture under `.el-root` (light
 * only, ignores the site's Day/Night editions), outside the site shell.
 *
 * Renders the shared gilt defs, the masthead (escutcheon, live seal, Briefing
 * Room, election switcher), the section nav, the headline ticker, the page, the
 * colophon footer, the mobile menu, the route-change curtain and the Briefing
 * Room overlay. It mounts the ONE live store (`ElectionsLiveProvider`) so every
 * sub-page shares a single poll and event stream.
 *
 * `bare` (error and not-found pages) renders the same chrome with no data.
 */
import { useEffect, useMemo, useRef, useState } from 'react';
import type { ReactNode, RefObject } from 'react';
import { Link, Outlet, useLoaderData, useRouterState, useSearch } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { Menu, MonitorPlay, X } from 'lucide-react';
import type { Cycle } from '@/lib/elections/calendar';
import { ELECTION_SECTIONS, type ElectionSection } from '@/lib/elections/site';
import { ElectionsLiveProvider, useElectionsLiveMaybe } from './context';
import { Escutcheon, Filigree, GiltDefs, Rosette } from './ornament';
import { Ticker } from '../Ticker';
import { RoomOverlay } from '../room/RoomOverlay';

/** The nav's label for each page, in nav order; `null` is the overview. */
export function useSectionLabels(): Record<ElectionSection | 'overview', string> {
  const { t } = useTranslation('c-elections');
  return {
    overview: t('site.nav.overview', { defaultValue: 'Overview' }),
    map: t('site.nav.map', { defaultValue: 'Map' }),
    races: t('site.nav.races', { defaultValue: 'Races' }),
    ballot: t('site.nav.ballot', { defaultValue: 'Ballot' }),
    forecast: t('site.nav.forecast', { defaultValue: 'Forecast' }),
    leagues: t('site.nav.leagues', { defaultValue: 'Leagues' }),
    calendar: t('site.nav.calendar', { defaultValue: 'Calendar' }),
    newswire: t('site.nav.newswire', { defaultValue: 'Newswire' }),
    watch: t('site.nav.watch', { defaultValue: 'Watch' }),
    methodology: t('site.nav.methodology', { defaultValue: 'Method' }),
  };
}

/** Search params that travel with in-site navigation: the election day and an open watch room. */
function carry(s: Record<string, unknown>) {
  return { cycle: s.cycle as string | undefined, room: s.room as string | undefined };
}

/** A link to a page of the microsite that keeps `?cycle=` and `?room=`. */
export function ElLink({
  section,
  className,
  children,
  hash,
  extra,
  onClick,
  ...rest
}: {
  section: ElectionSection | null;
  className?: string;
  children: ReactNode;
  hash?: string;
  extra?: Record<string, string | undefined>;
  onClick?: () => void;
  'aria-current'?: 'page' | undefined;
}) {
  const search = (s: Record<string, unknown>) => ({ ...carry(s), ...extra });
  return section ? (
    <Link to="/elections/$section" params={{ section }} search={search as never} hash={hash} className={className} onClick={onClick} {...rest}>
      {children}
    </Link>
  ) : (
    <Link to="/elections" search={search as never} hash={hash} className={className} onClick={onClick} {...rest}>
      {children}
    </Link>
  );
}

function useCurrentSection(): ElectionSection | 'overview' | null {
  const pathname = useRouterState({ select: (s) => s.location.pathname });
  const m = /^\/elections(?:\/([^/]+))?\/?$/.exec(pathname);
  if (!m) return null;
  if (!m[1]) return 'overview';
  return (ELECTION_SECTIONS as readonly string[]).includes(m[1]) ? (m[1] as ElectionSection) : null;
}

function NavLinks({ onNavigate, className }: { onNavigate?: () => void; className?: string }) {
  const labels = useSectionLabels();
  const current = useCurrentSection();
  return (
    <ul className={className}>
      <li>
        <ElLink section={null} onClick={onNavigate} aria-current={current === 'overview' ? 'page' : undefined}>
          {labels.overview}
        </ElLink>
      </li>
      {ELECTION_SECTIONS.map((s) => (
        <li key={s}>
          <ElLink section={s} onClick={onNavigate} aria-current={current === s ? 'page' : undefined}>
            {labels[s]}
          </ElLink>
        </li>
      ))}
    </ul>
  );
}

function Masthead({ menuOpen, onMenu, toggleRef }: { menuOpen: boolean; onMenu: () => void; toggleRef: RefObject<HTMLButtonElement | null> }) {
  const { t } = useTranslation('c-elections');
  const live = useElectionsLiveMaybe();
  const selectOptions: Cycle[] = live ? (live.isGeneral ? live.options : [live.cycle, ...live.options]) : [];
  return (
    <header className="el-bar">
      <div className="el-wrap el-bar__in">
        <ElLink section={null} className="el-brand">
          <Escutcheon size={34} />
          <span className="el-brand__words">
            <span className="el-brand__rmh">RMH</span>
            <span className="el-brand__name">{t('site.brand', { defaultValue: 'Elections' })}</span>
          </span>
        </ElLink>
        <div className="el-bar__tools">
          {live?.live ? (
            <span className="el-live">
              <Rosette size={18} />
              {t('hero.live', { defaultValue: 'LIVE' })}
            </span>
          ) : null}
          {live ? (
            <button type="button" className="el-btn el-btn--sm el-btn--pink" onClick={() => live.openRoom({ kind: 'solo' })}>
              <MonitorPlay size={14} aria-hidden />{' '}
              <span className="el-room__lbl">{t('bar.briefing', { defaultValue: 'Briefing Room' })}</span>
            </button>
          ) : null}
          {live ? (
            <>
              <label className="el-sr" htmlFor="el-cycle">
                {t('bar.cycle', { defaultValue: 'Election' })}
              </label>
              <select id="el-cycle" className="el-input el-cycle" value={live.param} onChange={(e) => live.setCycle(e.target.value)}>
                {selectOptions.map((c) => (
                  <option key={c.date} value={c.kind === 'other' ? c.date : String(c.year)}>
                    {c.shortTitle}
                  </option>
                ))}
              </select>
            </>
          ) : null}
          <button
            ref={toggleRef}
            type="button"
            className="el-menu-btn"
            aria-expanded={menuOpen}
            aria-controls="el-menu"
            onClick={onMenu}
          >
            {menuOpen ? <X size={20} aria-hidden /> : <Menu size={20} aria-hidden />}
            <span className="el-sr">{t('site.menu', { defaultValue: 'Menu' })}</span>
          </button>
        </div>
      </div>
      <nav className="el-nav" aria-label={t('bar.nav', { defaultValue: 'Sections' })}>
        <div className="el-wrap">
          <NavLinks className="el-nav__list" />
        </div>
      </nav>
    </header>
  );
}

function MenuOverlay({ open, onClose, toggleRef }: { open: boolean; onClose: () => void; toggleRef: RefObject<HTMLButtonElement | null> }) {
  const { t } = useTranslation('c-elections');
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (!open) return;
    const behind = Array.from(document.querySelectorAll<HTMLElement>('.el-root main, .el-root footer'));
    behind.forEach((el) => el.setAttribute('inert', ''));
    ref.current?.querySelector<HTMLElement>('a')?.focus();
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') onClose();
    };
    window.addEventListener('keydown', onKey);
    const toggle = toggleRef.current;
    return () => {
      behind.forEach((el) => el.removeAttribute('inert'));
      window.removeEventListener('keydown', onKey);
      toggle?.focus();
    };
  }, [open, onClose, toggleRef]);
  return (
    <div id="el-menu" ref={ref} className="el-menu" data-open={open ? '' : undefined} hidden={!open}>
      <p className="el-menu__title">{t('site.menuTitle', { defaultValue: 'The rooms of the republic' })}</p>
      <NavLinks className="el-menu__list" onNavigate={onClose} />
      <Filigree className="el-menu__rule" />
    </div>
  );
}

/** A plum curtain with a gilt hem that sweeps once per page change. Never on first load, never stuck. */
function Curtain() {
  const pathname = useRouterState({ select: (s) => s.location.pathname });
  const first = useRef(true);
  const [key, setKey] = useState(0);
  useEffect(() => {
    if (first.current) {
      first.current = false;
      return;
    }
    setKey((k) => k + 1);
    const timer = window.setTimeout(() => setKey(0), 900);
    return () => window.clearTimeout(timer);
  }, [pathname]);
  if (key === 0) return null;
  return <div key={key} className="el-curtain" aria-hidden="true" onAnimationEnd={() => setKey(0)} />;
}

function Footer() {
  const { t } = useTranslation('c-elections');
  const live = useElectionsLiveMaybe();
  const labels = useSectionLabels();
  const snapshot = live?.snapshot;
  return (
    <footer className="el-foot">
      <div className="el-wrap">
        <Filigree className="el-foot__rule" />
        <div className="el-foot__grid">
          <div className="el-foot__colophon">
            <p className="el-foot__mark">
              <Escutcheon size={44} />
              <span>RMH Elections</span>
            </p>
            <p className="el-foot__motto">{t('site.foot.motto', { defaultValue: 'Every vote counted. Every count shown.' })}</p>
            <p>
              {t('foot.data', {
                defaultValue:
                  'Results, ratings and race calls come from a free public results feed and can lag or differ from official state tallies. Calls are projections, not certifications. Always check your state’s election office for official results.',
              })}
            </p>
            {snapshot?.providers.length ? (
              <p>{t('foot.sources', { defaultValue: 'Sources: {{list}}.', list: snapshot.providers.join('; ') })}</p>
            ) : null}
          </div>
          <nav aria-label={t('site.foot.pages', { defaultValue: 'All pages' })}>
            <p className="el-eyebrow">{t('site.foot.pages', { defaultValue: 'All pages' })}</p>
            <ul className="el-foot__links">
              <li>
                <ElLink section={null}>{labels.overview}</ElLink>
              </li>
              {ELECTION_SECTIONS.map((s) => (
                <li key={s}>
                  <ElLink section={s}>{labels[s]}</ElLink>
                </li>
              ))}
            </ul>
          </nav>
          <div>
            <p className="el-eyebrow">{t('site.foot.data', { defaultValue: 'The data' })}</p>
            {live && snapshot && live.hasData ? (
              <ul className="el-foot__links">
                <li>
                  <a href={`/api/elections/races.csv?cycle=${live.param}`} download>
                    {t('foot.csv', { defaultValue: 'Download every race as CSV' })}
                  </a>
                </li>
                <li>
                  <a href={`/api/elections/public?cycle=${live.param}`}>{t('foot.json', { defaultValue: 'JSON summary' })}</a>
                </li>
              </ul>
            ) : null}
            <p>
              {t('foot.vote', { defaultValue: 'Need to vote or check your registration?' })}{' '}
              <a href="https://vote.gov" target="_blank" rel="noopener noreferrer">
                vote.gov
              </a>
            </p>
            <p className="el-foot__home">
              <Link to="/">{t('site.foot.home', { defaultValue: '← RMH Studios' })}</Link>
            </p>
          </div>
        </div>
      </div>
    </footer>
  );
}

function HeadlineTicker() {
  const { t } = useTranslation('c-elections');
  const live = useElectionsLiveMaybe();
  const items = useMemo(() => {
    if (!live) return [];
    const { snapshot, facts, events, cycle } = live;
    if (!snapshot || !facts) return [cycle.title, cycle.date];
    const out = [live.headline ?? cycle.title];
    for (const r of facts.flips.slice(0, 4)) out.push(`Flip · ${r.label} → ${r.leader ?? 'called'}`);
    for (const r of facts.closest.slice(0, 3)) out.push(`Too close · ${r.label}`);
    if (!snapshot.live) out.push(t('ticker.soon', { defaultValue: 'Polls open soon' }));
    // What just happened beats what is generally true: the latest events lead the strip.
    const recent = events
      .filter((e) => e.kind !== 'polls-closed' || e.importance > 1)
      .slice(-6)
      .reverse()
      .map((e) => e.text);
    return [...recent, ...out];
  }, [live, t]);
  if (!items.length) return null;
  return <Ticker label={t('ticker.label', { defaultValue: 'Election headlines' })} items={items} />;
}

function Shell({ children }: { children: ReactNode }) {
  const { t } = useTranslation('c-elections');
  const [menuOpen, setMenuOpen] = useState(false);
  const toggleRef = useRef<HTMLButtonElement>(null);
  const live = useElectionsLiveMaybe();
  const pathname = useRouterState({ select: (s) => s.location.pathname });
  useEffect(() => setMenuOpen(false), [pathname]);
  // Pinned scenes start under the sticky masthead, and the menu opens below it: both read `--el-bar-h`.
  const rootRef = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const root = rootRef.current;
    const bar = root?.querySelector<HTMLElement>('.el-bar');
    if (!root || !bar || typeof ResizeObserver === 'undefined') return;
    const ro = new ResizeObserver(() => root.style.setProperty('--el-bar-h', `${bar.offsetHeight}px`));
    ro.observe(bar);
    return () => ro.disconnect();
  }, []);
  return (
    <div className="el-root" ref={rootRef}>
      <GiltDefs />
      <a className="el-skip" href="#main">
        {t('site.skip', { defaultValue: 'Skip to content' })}
      </a>
      <Masthead menuOpen={menuOpen} onMenu={() => setMenuOpen((o) => !o)} toggleRef={toggleRef} />
      <MenuOverlay open={menuOpen} onClose={() => setMenuOpen(false)} toggleRef={toggleRef} />
      <HeadlineTicker />
      <Curtain />
      <main id="main">{children}</main>
      <Footer />
      {live?.room ? (
        <RoomOverlay
          cycle={live.param}
          source={live.room}
          snapshot={live.snapshot}
          events={live.events}
          live={live.live}
          onClose={live.closeRoom}
          onUseSolo={() => live.openRoom({ kind: 'solo' })}
        />
      ) : null}
    </div>
  );
}

function LiveShell({ children }: { children: ReactNode }) {
  const data = useLoaderData({ from: '/elections' });
  const search = useSearch({ from: '/elections' });
  return (
    <ElectionsLiveProvider cycle={data.cycle} options={data.options} roomCode={search.room}>
      <Shell>{children}</Shell>
    </ElectionsLiveProvider>
  );
}

export function ElectionsLayout({ children, bare = false }: { children?: ReactNode; bare?: boolean }) {
  if (bare) return <Shell>{children}</Shell>;
  return <LiveShell>{children ?? <Outlet />}</LiveShell>;
}
