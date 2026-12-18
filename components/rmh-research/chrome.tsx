/**
 * The microsite's shared chrome parts (Concept-script, FINAL.md section 7). The sheet's head and foot
 * (sheet-chrome.tsx) are built from them: the six sections, the Light and Motion words, the account word, and the
 * find sheet ("/" from anywhere off home). Pages use the "Falls under" path, the old trail (kept for the pages phase
 * B rebuilds) and the phone dock.
 *
 * Light and Motion follow the site's appearance settings (`html.style-graphite`, the Still setting): the words say
 * which is on, by CSS alone so the server and the browser agree, and they link to Settings, which owns them. The
 * microsite keeps no second copy of either.
 */
import { Children, createContext, useContext, useEffect, useRef, useState, type ReactNode } from 'react';
import { createPortal } from 'react-dom';
import { Link, useRouterState } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { useSession } from '@/components/Providers';
import { CloseIcon } from './icons';
import { SECTIONS, type SectionId } from './page-keys';
import { Composer } from './Composer';

const NS = 'c-rmh-research';

const SECTION_TO = {
  search: '/rmh-research/search',
  fields: '/rmh-research/fields',
  register: '/rmh-research/authors',
  reports: '/rmh-research/r-index',
  reader: '/rmh-research/read',
  library: '/rmh-research/library',
} as const satisfies Record<SectionId, string>;

/** The six sections in the order the room's ring names them, each with its word and its address. */
export function useSections() {
  const { t } = useTranslation(NS);
  const label: Record<SectionId, string> = {
    search: t('rr-nav-search', { defaultValue: 'Search' }),
    fields: t('rr-nav-fields', { defaultValue: 'Fields' }),
    register: t('rr-nav-register', { defaultValue: 'Register' }),
    reports: t('rr-nav-rindex', { defaultValue: 'r-index' }),
    reader: t('rr-nav-reader', { defaultValue: 'Reader' }),
    library: t('rr-nav-library', { defaultValue: 'Library' }),
  };
  return SECTIONS.map((id) => ({ id, to: SECTION_TO[id], label: label[id] }));
}

/**
 * Light (Day or Night) and Motion (Moving or Still) as words, the setting's word before its state. Both states are
 * written; the stylesheet shows the one the site's setting has on (`html.style-graphite`, the Still setting), so
 * nothing here reads or writes either. Each links to Settings, where the reader changes it.
 */
export function Prefs() {
  const { t } = useTranslation(NS);
  const settings = t('rr-head-settings', { defaultValue: 'Settings' });
  return (
    <>
      <a className="rr-word" href="/settings/appearance">
        <span className="rr-vh">{settings}, </span>
        <span className="rr-word-k">{t('rr-head-light', { defaultValue: 'Light' })} </span>
        <span className="rr-word-state rr-when-day">{t('rr-head-day', { defaultValue: 'Day' })}</span>
        <span className="rr-word-state rr-when-night">{t('rr-head-night', { defaultValue: 'Night' })}</span>
      </a>
      <a className="rr-word" href="/settings/appearance">
        <span className="rr-vh">{settings}, </span>
        <span className="rr-word-k">{t('rr-head-motion', { defaultValue: 'Motion' })} </span>
        <span className="rr-word-state rr-when-moving">{t('rr-head-moving', { defaultValue: 'Moving' })}</span>
        <span className="rr-word-state rr-when-still">{t('rr-head-still', { defaultValue: 'Still' })}</span>
      </a>
    </>
  );
}

/** Sign in as a word, or the account's initial once signed in. */
export function Account() {
  const { t } = useTranslation(NS);
  const { data: session } = useSession();
  const pathname = useRouterState({ select: (s) => s.location.pathname });
  if (!session) {
    return (
      <a className="rr-word" href={`/login?callbackURL=${encodeURIComponent(pathname)}`}>
        {t('rr-sign-in', { defaultValue: 'Sign in' })}
      </a>
    );
  }
  const user = session.user as { name?: string | null; handle?: string | null };
  const name = user.name || user.handle || '';
  return (
    <a className="rr-account rr-account--in" href="/settings" title={name}>
      <span className="rr-account-avatar" aria-hidden="true">
        {name.slice(0, 1) || '·'}
      </span>
      <span className="rr-vh">{t('rr-account', { defaultValue: 'Your account' })}</span>
    </a>
  );
}

/**
 * The find sheet: one field over the whole index, with type-ahead, opened from the sheet head's Search word and
 * with "/" from anywhere that is not a text field.
 */
export function FindSheet({ onClose }: { onClose: () => void }) {
  const { t } = useTranslation(NS);
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const prev = document.activeElement as HTMLElement | null;
    ref.current?.querySelector<HTMLInputElement>('input')?.focus();
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') onClose();
    };
    window.addEventListener('keydown', onKey);
    return () => {
      window.removeEventListener('keydown', onKey);
      prev?.focus?.();
    };
  }, [onClose]);
  const title = t('rr-find-title', { defaultValue: 'Find a paper or researcher' });
  return (
    <>
      <div className="rr-scrim" onClick={onClose} aria-hidden="true" />
      <div ref={ref} className="rr-sheet rr-find" role="dialog" aria-modal="true" aria-label={title}>
        <div className="rr-sheet-head">
          <p className="rr-find-title">
            <span className="rr-tee rr-tee--sm" aria-hidden="true" />
            {title}
          </p>
          <button type="button" className="rr-icon-btn" onClick={onClose} aria-label={t('rr-close', { defaultValue: 'Close' })}>
            <CloseIcon />
          </button>
        </div>
        <Composer compact onDone={onClose} />
      </div>
    </>
  );
}

// ── where a page sits ────────────────────────────────────────────────────

/**
 * The "Falls under" path: the concepts an object falls under (field, subfield, topic), from a small tee, each joined
 * to the next by an 18px stroke. Children are the links, in order; the stylesheet draws the strokes between them. A
 * real list, so a screen reader hears how many steps there are.
 */
export function FallsUnder({ children, label }: { children: ReactNode; label?: string }) {
  const { t } = useTranslation(NS);
  const steps = Children.toArray(children);
  if (!steps.length) return null;
  return (
    <nav className="rr-under" aria-label={label ?? t('rr-under-label', { defaultValue: 'Concepts it falls under' })}>
      <span className="rr-tee rr-tee--sm" aria-hidden="true" />
      <ol>
        {steps.map((step, i) => (
          <li key={i}>{step}</li>
        ))}
      </ol>
    </nav>
  );
}

export interface TrailStep {
  label: string;
  to?: '/rmh-research/search' | '/rmh-research/fields' | '/rmh-research/authors' | '/rmh-research/r-index';
}

/**
 * Where a page sits: RMH Research / section / page. Kept for the pages phase B has not rebuilt yet; rebuilt pages
 * use the kind line and `FallsUnder` instead (FINAL.md section 7).
 */
export function Trail({ steps }: { steps: readonly TrailStep[] }) {
  const { t } = useTranslation(NS);
  return (
    <nav className="rr-crumbs" aria-label={t('breadcrumb-label', { defaultValue: 'Breadcrumb' })}>
      <ol>
        <li>
          <Link to="/rmh-research">RMH Research</Link>
        </li>
        {steps.map((s) => (
          <li key={s.label}>
            {s.to ? (
              <Link to={s.to}>{s.label}</Link>
            ) : (
              <span aria-current="page" className="rr-src">
                {s.label}
              </span>
            )}
          </li>
        ))}
      </ol>
    </nav>
  );
}

// ── the phone dock ───────────────────────────────────────────────────────

const DockSlot = createContext<HTMLElement | null>(null);

/** The layout's dock slot: renders the page and, after it, the element a page's `Dock` is drawn into. */
export function DockHost({ children }: { children: ReactNode }) {
  const [slot, setSlot] = useState<HTMLElement | null>(null);
  return (
    <DockSlot.Provider value={slot}>
      {children}
      <div ref={setSlot} className="rr-dock-slot" data-rr-noprint="" />
    </DockSlot.Provider>
  );
}

/**
 * The phone dock (FINAL.md section 6): up to three actions (Read, Cite, Keep on an object page), 54px tall, held at
 * the bottom of the screen above the safe area. The page decides when it is `shown` (its inline actions have left
 * the screen); hidden, the dock slides away and leaves the focus order. Phones only; nothing is drawn on the server.
 */
export function Dock({ shown, label, children }: { shown: boolean; label: string; children: ReactNode }) {
  const slot = useContext(DockSlot);
  if (!slot) return null;
  return createPortal(
    <nav className="rr-dock" aria-label={label} data-shown={shown ? 'true' : 'false'}>
      {children}
    </nav>,
    slot,
  );
}
