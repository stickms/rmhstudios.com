import { useRef } from 'react';
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { PageLayout } from '@/components/feed/PageLayout';
import { VENTURES, type VentureEntry, type VentureTab } from './identities';
import { Scene } from './scenes';
import { useDrawer } from './use-drawer';
import { Wordmark, WordmarkSprite } from './Wordmark';

interface Sheet {
  to: string;
  label: string;
}

const VENTURE_IDS = VENTURES.map((v) => v.id);

/**
 * /ventures: a file drawer. Seven folders stand one behind another, each cut from its brand's own ground, lined in its
 * accent and lettered with its wordmark; the front one leans open and its papers stand up out of it (a print drawn from
 * a true fact of the brand, and two sheets that are links to pages inside it). The wheel, a swipe, the arrow keys or a
 * tab riffles the drawer (use-drawer.ts): the front folder tips forward and out, the next one steps up.
 *
 * Script only ever writes how many places back each folder stands (`data-d`) and which are shut (`data-shut`); every movement is a CSS transition on
 * transform (ventures.css), so it runs off the main thread in every engine and always settles on a whole folder.
 * Without script, under Still and in a short window the same markup is a plain list of open folders.
 */
export function VenturesPage() {
  const { t } = useTranslation(['site', 'feed']);
  const stage = useRef<HTMLDivElement>(null);
  const { at, shut, go } = useDrawer(stage, VENTURE_IDS);

  // Spelled out per id: i18next-cli cannot see through a computed key, and a key it never sees is never translated.
  const copy: Record<VentureTab, { desc: string; sheets: readonly [Sheet, Sheet] }> = {
    'rmh-capital': {
      desc: t('ventures-capital-desc-v2', {
        defaultValue:
          'The investment arm of RMH Studios. Long-horizon capital placed behind the operators, technology and infrastructure the group builds around.',
      }),
      sheets: [
        { to: '/rmh-capital/deals', label: t('ventures-sheet-deals', { defaultValue: 'Deals' }) },
        { to: '/rmh-capital/insights', label: t('ventures-sheet-insights', { defaultValue: 'Insights' }) },
      ],
    },
    'rmh-datacenter': {
      desc: t('ventures-datacenter-desc-v2', {
        defaultValue:
          'The infrastructure arm. Six owned campuses, 148 MW of contracted power and a private backbone between them, sold as colocation, bare metal and liquid-cooled accelerated compute.',
      }),
      sheets: [
        { to: '/rmh-datacenter/facilities', label: t('ventures-sheet-campuses', { defaultValue: 'Campuses' }) },
        { to: '/rmh-datacenter/tour', label: t('ventures-sheet-tour', { defaultValue: 'Tour' }) },
      ],
    },
    'rmh-pmc': {
      desc: t('ventures-pmc-desc-v2', {
        defaultValue:
          'The private security arm. Operators, an intelligence cell and a logistics tail, held under a single chain of command.',
      }),
      sheets: [
        { to: '/rmh-pmc/operations', label: t('ventures-sheet-operations', { defaultValue: 'Operations' }) },
        { to: '/rmh-pmc/careers', label: t('ventures-sheet-careers', { defaultValue: 'Careers' }) },
      ],
    },
    'rmh-research': {
      // Non-breaking hyphens (U+2011): "r-index" never breaks across a line.
      desc: t('ventures-research-desc-v3', {
        defaultValue:
          'A research co-scientist for any field. Look up any paper or researcher, read and cite it, and measure how far a result travelled with the r‑index.',
      }),
      sheets: [
        { to: '/rmh-research/search', label: t('ventures-sheet-papers', { defaultValue: 'Search papers' }) },
        { to: '/rmh-research/r-index', label: t('ventures-sheet-rindex', { defaultValue: 'The r‑index' }) },
      ],
    },
    'adaptive-intelligence': {
      desc: t('ventures-ai-desc-v2', {
        defaultValue:
          'The applied AI arm. Its work shows up across the platform, from the feed to the tools that build pages and games.',
      }),
      sheets: [
        {
          to: '/adaptive-intelligence/simulations',
          label: t('ventures-sheet-simulations', { defaultValue: 'Simulations' }),
        },
        { to: '/adaptive-intelligence/lab', label: t('ventures-sheet-lab', { defaultValue: 'Lab' }) },
      ],
    },
    deeplink: {
      desc: t('ventures-deeplink-desc-v2', {
        defaultValue:
          'The neurotechnology arm of RMH Studios. It builds the interface between people and the systems the group makes.',
      }),
      sheets: [
        { to: '/deeplink/atlas', label: t('ventures-sheet-atlas', { defaultValue: 'Atlas' }) },
        { to: '/deeplink/glossary', label: t('ventures-sheet-glossary', { defaultValue: 'Glossary' }) },
      ],
    },
    elections: {
      desc: t('ventures-elections-desc-v2', {
        defaultValue:
          'The election desk. Live results and a map for each race, forecasts you can make yourself, and leagues to compare them with friends.',
      }),
      sheets: [
        { to: '/elections/map', label: t('ventures-sheet-map', { defaultValue: 'Map' }) },
        { to: '/elections/forecast', label: t('ventures-sheet-forecast', { defaultValue: 'Forecast' }) },
      ],
    },
  };

  // A tab or a small folder is a link to its folder's `#id`, which works before the script does; with it, the drawer riffles there.
  const bring = (e: React.MouseEvent, i: number) => {
    if (e.metaKey || e.ctrlKey || e.shiftKey || e.altKey) return;
    if (go(i) || i === at) e.preventDefault();
  };

  return (
    <PageLayout title={t('nav-ventures', { ns: 'feed', defaultValue: 'RMH Ventures' })}>
      <div className="hv" data-hub="ventures">
        <WordmarkSprite chips={VENTURES.map((v) => v.chip)} />
        <div className="hv-stage" ref={stage}>
          <ol className="hv-drawer">
            {VENTURES.map((v, i) => (
              <li
                key={v.id}
                className="hv-item"
                data-chip={v.chip}
                data-d={i - at < 0 ? 'out' : i - at}
                data-shut={shut.has(i) ? '' : undefined}
                style={{ '--i': i, '--d': Math.max(0, i - at), '--s': i % 4 } as React.CSSProperties}
                onFocus={() => go(i)}
              >
                <span id={v.id} className="hv-mark" />
                <Folder v={v} desc={copy[v.id].desc} sheets={copy[v.id].sheets} onTab={(e) => bring(e, i)} />
              </li>
            ))}
          </ol>
          <nav className="hv-lip" aria-label={t('ventures-drawer', { defaultValue: 'Folders' })}>
            {VENTURES.map((v, i) => (
              <a
                key={v.id}
                href={`#${v.id}`}
                className="hv-mini"
                data-chip={v.chip}
                aria-label={v.name}
                aria-current={i === at ? 'true' : undefined}
                onClick={(e) => bring(e, i)}
              >
                <svg viewBox="0 0 30 24" aria-hidden="true" focusable="false">
                  <path d="M1.5 5.5a3 3 0 0 1 3-3h6.2c1 0 1.6.4 2.1 1.1l1 1.4h11.7a3 3 0 0 1 3 3v11.5a3 3 0 0 1-3 3h-21a3 3 0 0 1-3-3z" />
                </svg>
              </a>
            ))}
          </nav>
        </div>
      </div>
    </PageLayout>
  );
}

interface FolderProps {
  v: VentureEntry;
  desc: string;
  sheets: readonly [Sheet, Sheet];
  onTab: (e: React.MouseEvent) => void;
}

function Folder({ v, desc, sheets, onTab }: FolderProps) {
  const { t } = useTranslation('site');
  return (
    <div className="hv-folder">
      <div className="hv-back" aria-hidden="true" />
      {/* The part of a folder that shows when it stands further back: a press on it brings that folder forward. The
          drawer's front (.hv-lip) is the same list for a keyboard and a screen reader. */}
      <a href={`#${v.id}`} className="hv-tab" tabIndex={-1} aria-hidden="true" onClick={onTab}>
        <svg className="hv-ear" viewBox="0 0 22 36" preserveAspectRatio="none" focusable="false">
          <path d="M0 36C9 36 9 1 22 1V36Z" className="hv-ear__fill" />
          <path d="M0 36C9 36 9 .5 22 .5" className="hv-ear__line" />
        </svg>
        <span className="hv-tab__face">
          <Wordmark chip={v.chip} name={v.name} />
        </span>
        <svg className="hv-ear hv-ear--end" viewBox="0 0 22 36" preserveAspectRatio="none" focusable="false">
          <path d="M0 36C9 36 9 1 22 1V36Z" className="hv-ear__fill" />
          <path d="M0 36C9 36 9 .5 22 .5" className="hv-ear__line" />
        </svg>
      </a>
      <div className="hv-front">
        <h2 className="hv-name">
          <Wordmark chip={v.chip} name={v.name} />
        </h2>
        <p id={`hv-desc-${v.id}`} className="hv-desc">
          <bdi>{desc}</bdi>
        </p>
        <Link to={v.href} className="hub-link hv-open" aria-describedby={`hv-desc-${v.id}`}>
          {t('ventures-open', { defaultValue: 'Open {{name}}', name: v.name })}
          <span className="hv-arrow" aria-hidden="true">
            →
          </span>
        </Link>
      </div>
      <div className="hv-paper hv-paper--print" aria-hidden="true">
        <div className="hv-print">
          <Scene id={v.id} />
        </div>
      </div>
      {sheets.map((s, n) => (
        <Link key={s.to} to={s.to} className="hv-paper hv-paper--sheet" data-n={n}>
          <span className="hv-paper__head">
            <bdi>{s.label}</bdi>
            <span className="hv-arrow" aria-hidden="true">
              →
            </span>
          </span>
        </Link>
      ))}
    </div>
  );
}
