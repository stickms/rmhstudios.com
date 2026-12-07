/**
 * RMH Elections layout: the microsite's own furniture under `.el-root`, outside
 * the site shell (it ignores the site's Day/Night editions).
 *
 * Renders the count bar (wordmark with the gate tally mark, the nine pages as a
 * numbered index, the election switcher, the Briefing Room button and the count
 * lamp), the page, the colophon footer, the phone menu and the Briefing Room
 * overlay. Every page below sets its own ground and type (`data-page`); only the
 * bar, the footer and the party code are shared.
 *
 * It mounts the ONE live store (`ElectionsLiveProvider`) so every sub-page
 * shares a single poll and event stream.
 *
 * `bare` (error and not-found pages) renders the same chrome with no data.
 */
import { useEffect, useRef, useState } from 'react';
import type { ReactNode, RefObject } from 'react';
import { Link, Outlet, useLoaderData, useRouterState, useSearch } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { Menu, MonitorPlay, X } from 'lucide-react';
import { countdownTo, type Cycle } from '@/lib/elections/calendar';
import { ELECTION_SECTIONS, type ElectionSection } from '@/lib/elections/site';
import { ElectionsLiveProvider, useElectionsLiveMaybe } from './context';
import { GiltDefs } from './ornament';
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
    <Link
      to="/elections/$section"
      params={{ section }}
      search={search as never}
      hash={hash}
      className={className}
      onClick={onClick}
      {...rest}
    >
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

/** Four strokes and a diagonal: the tally mark for a gate of five, in the text colour. */
export function TallyMark({ size = 20 }: { size?: number }) {
  return (
    <svg width={size} height={size} viewBox="0 0 20 20" aria-hidden focusable="false" className="el-tally-mark">
      <path
        d="M3 3v14M7 3v14M11 3v14M15 3v14M1.5 14l17-8"
        fill="none"
        stroke="currentColor"
        strokeWidth="1.8"
        strokeLinecap="square"
      />
    </svg>
  );
}

/** The count lamp: a square and a sentence, so the state is never the colour alone. */
function CountLamp() {
  const { t } = useTranslation('c-elections');
  const live = useElectionsLiveMaybe();
  if (!live) return null;
  const { facts, hasData, phase, cycle, now } = live;
  const open = phase === 'election-day' || phase === 'counting';
  let text: string;
  let on = false;
  if (hasData && facts && open) {
    on = true;
    text = t('bar.lamp.live', {
      defaultValue: 'LIVE {{called}}/{{total}} called',
      called: facts.racesCalled,
      total: facts.racesTotal,
    });
  } else if (hasData && facts) {
    text = t('bar.lamp.final', {
      defaultValue: 'FINAL {{called}}/{{total}} called',
      called: facts.racesCalled,
      total: facts.racesTotal,
    });
  } else if (phase === 'upcoming') {
    const days = now ? Math.max(0, countdownTo(cycle.date, now).days) : null;
    text = t('bar.lamp.open', { defaultValue: 'OPEN IN {{days}}d', days: days ?? '--' });
  } else {
    text = t('bar.lamp.none', { defaultValue: 'NO COUNT YET' });
  }
  return (
    <p className="el-lamp" data-on={on ? '' : undefined}>
      <i aria-hidden />
      <span suppressHydrationWarning>{text}</span>
    </p>
  );
}

function CountBar({
  menuOpen,
  onMenu,
  toggleRef,
}: {
  menuOpen: boolean;
  onMenu: () => void;
  toggleRef: RefObject<HTMLButtonElement | null>;
}) {
  const { t } = useTranslation('c-elections');
  const live = useElectionsLiveMaybe();
  const labels = useSectionLabels();
  const current = useCurrentSection();
  const selectOptions: Cycle[] = live ? (live.isGeneral ? live.options : [live.cycle, ...live.options]) : [];
  return (
    <header className="el-cb">
      <div className="el-cb__in">
        <ElLink section={null} className="el-cb__brand" aria-current={current === 'overview' ? 'page' : undefined}>
          <TallyMark />
          <span>{t('site.brandFull', { defaultValue: 'RMH Elections' })}</span>
        </ElLink>
        <nav className="el-cb__nav" aria-label={t('bar.nav', { defaultValue: 'Sections' })}>
          <ol>
            {ELECTION_SECTIONS.map((s, i) => (
              <li key={s}>
                <ElLink section={s} aria-current={current === s ? 'page' : undefined}>
                  <b aria-hidden>{String(i + 1).padStart(2, '0')}</b> {labels[s]}
                </ElLink>
              </li>
            ))}
          </ol>
        </nav>
        <div className="el-cb__tools">
          {live ? (
            <>
              <label className="el-sr" htmlFor="el-cycle">
                {t('bar.cycle', { defaultValue: 'Election' })}
              </label>
              <select
                id="el-cycle"
                className="el-cb__select"
                value={live.param}
                onChange={(e) => live.setCycle(e.target.value)}
              >
                {selectOptions.map((c) => (
                  <option key={c.date} value={c.kind === 'other' ? c.date : String(c.year)}>
                    {c.shortTitle}
                  </option>
                ))}
              </select>
              <button type="button" className="el-cb__room" onClick={() => live.openRoom({ kind: 'solo' })}>
                <MonitorPlay size={14} aria-hidden />
                <span>{t('bar.briefing', { defaultValue: 'Briefing Room' })}</span>
              </button>
            </>
          ) : null}
          <CountLamp />
          <button
            ref={toggleRef}
            type="button"
            className="el-cb__menu"
            aria-expanded={menuOpen}
            aria-controls="el-menu"
            onClick={onMenu}
          >
            {menuOpen ? <X size={20} aria-hidden /> : <Menu size={20} aria-hidden />}
            <span className="el-sr">{t('site.menu', { defaultValue: 'Menu' })}</span>
          </button>
        </div>
      </div>
    </header>
  );
}

/** One live line per page for the phone menu: what is happening there right now. */
export function useMenuStatus(): Record<ElectionSection | 'overview', string> {
  const { t } = useTranslation('c-elections');
  const live = useElectionsLiveMaybe();
  const facts = live?.facts;
  const closings = live?.snapshot?.pollClosings;
  const next = (() => {
    if (!closings || !live?.now) return null;
    const t0 = live.now.getTime();
    return Object.values(closings)
      .filter((c) => new Date(c.iso).getTime() > t0)
      .sort((a, b) => a.iso.localeCompare(b.iso))[0];
  })();
  const called = facts
    ? t('menu.called', {
        defaultValue: '{{called}}/{{total}} called',
        called: facts.racesCalled,
        total: facts.racesTotal,
      })
    : t('menu.noCount', { defaultValue: 'No count yet' });
  return {
    overview: called,
    map: called,
    races: facts
      ? t('menu.counting', {
          defaultValue: '{{n}} counting, {{f}} flipped',
          n: facts.racesCounting,
          f: facts.flips.length,
        })
      : t('menu.races', { defaultValue: 'Every contest, closest first' }),
    ballot: t('menu.ballot', { defaultValue: 'Measures and down-ballot seats' }),
    forecast: t('menu.forecast', { defaultValue: 'Paint your map, get graded' }),
    leagues: t('menu.leagues', { defaultValue: 'A code, your friends, one table' }),
    calendar: next
      ? t('menu.nextClose', { defaultValue: 'next close {{time}} ET', time: next.displayET })
      : t('menu.calendar', { defaultValue: 'Poll closings and election days' }),
    newswire: t('menu.newswire', { defaultValue: 'Calls, flips and the wires' }),
    watch: t('menu.watch', { defaultValue: 'Streams and the Briefing Room' }),
    methodology: t('menu.method', { defaultValue: 'Where every number comes from' }),
  };
}

function MenuOverlay({
  open,
  onClose,
  toggleRef,
}: {
  open: boolean;
  onClose: () => void;
  toggleRef: RefObject<HTMLButtonElement | null>;
}) {
  const { t } = useTranslation('c-elections');
  const labels = useSectionLabels();
  const status = useMenuStatus();
  const current = useCurrentSection();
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
  const rows: (ElectionSection | 'overview')[] = ['overview', ...ELECTION_SECTIONS];
  return (
    <div id="el-menu" ref={ref} className="el-menu" data-open={open ? '' : undefined} hidden={!open}>
      <p className="el-menu__title">{t('site.menuTitle2', { defaultValue: 'Nine pages, one count' })}</p>
      <ol className="el-menu__list">
        {rows.map((s, i) => (
          <li key={s}>
            <ElLink
              section={s === 'overview' ? null : s}
              onClick={onClose}
              aria-current={current === s ? 'page' : undefined}
            >
              <b aria-hidden>{String(i).padStart(2, '0')}</b>
              <span className="el-menu__name">{labels[s]}</span>
              <span className="el-menu__stat">{status[s]}</span>
            </ElLink>
          </li>
        ))}
      </ol>
    </div>
  );
}

function Footer() {
  const { t } = useTranslation('c-elections');
  const live = useElectionsLiveMaybe();
  const labels = useSectionLabels();
  const snapshot = live?.snapshot;
  return (
    <footer className="el-foot">
      <div className="el-foot__in">
        <p className="el-foot__data">
          {t('foot.data', {
            defaultValue:
              'Results, ratings and race calls come from a free public results feed and can lag or differ from official state tallies. Calls are projections, not certifications. Always check your state’s election office for official results.',
          })}
          {snapshot?.providers.length
            ? ' ' + t('foot.sources', { defaultValue: 'Sources: {{list}}.', list: snapshot.providers.join('; ') })
            : ''}
        </p>
        <nav aria-label={t('site.foot.pages', { defaultValue: 'All pages' })}>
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
        <ul className="el-foot__links el-foot__links--meta">
          {live && snapshot && live.hasData ? (
            <>
              <li>
                <a href={`/api/elections/races.csv?cycle=${live.param}`} download>
                  {t('foot.csv', { defaultValue: 'Download every race as CSV' })}
                </a>
              </li>
              <li>
                <a href={`/api/elections/public?cycle=${live.param}`}>
                  {t('foot.json', { defaultValue: 'JSON summary' })}
                </a>
              </li>
            </>
          ) : null}
          <li>
            {t('foot.vote', { defaultValue: 'Need to vote or check your registration?' })}{' '}
            <a href="https://vote.gov" target="_blank" rel="noopener noreferrer">
              vote.gov
            </a>
          </li>
          <li>
            <Link to="/">{t('site.foot.home', { defaultValue: '← RMH Studios' })}</Link>
          </li>
        </ul>
      </div>
    </footer>
  );
}

function Shell({ children }: { children: ReactNode }) {
  const { t } = useTranslation('c-elections');
  const [menuOpen, setMenuOpen] = useState(false);
  const toggleRef = useRef<HTMLButtonElement>(null);
  const live = useElectionsLiveMaybe();
  const pathname = useRouterState({ select: (s) => s.location.pathname });
  useEffect(() => setMenuOpen(false), [pathname]);
  // Pinned scenes start under the sticky bar, and the menu opens below it: both read `--el-bar-h`.
  const rootRef = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const root = rootRef.current;
    const bar = root?.querySelector<HTMLElement>('.el-cb');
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
      <CountBar menuOpen={menuOpen} onMenu={() => setMenuOpen((o) => !o)} toggleRef={toggleRef} />
      <MenuOverlay open={menuOpen} onClose={() => setMenuOpen(false)} toggleRef={toggleRef} />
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
