import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { PageFrame } from '@/components/feed/PageLayout';
import { NoMargin } from '@/components/shell/NoMargin';
import { VENTURES, type VentureTab } from './identities';
import { Scene } from './scenes';

/**
 * /ventures: a filing drawer of seven folders, one per brand, each in the brand's own colours and type. The names are
 * the display (wordmark subsets, hubs.css), the folders stack as you scroll (ventures.css), and every scene is drawn
 * from a true fact of the brand. No script: the page stays a static document.
 */
export function VenturesPage() {
  const { t } = useTranslation(['site', 'feed']);

  // Spelled out per id: i18next-cli cannot see through a computed key, and a key it never sees is never translated.
  const copy: Record<VentureTab, { desc: string; fact: string }> = {
    'rmh-capital': {
      desc: t('ventures-capital-desc', {
        defaultValue:
          'The investment arm of RMH Studios — long-horizon capital placed behind the operators, technology, and infrastructure the group builds around.',
      }),
      fact: t('ventures-fact-capital', { defaultValue: 'Long-horizon capital behind the operators' }),
    },
    'rmh-datacenter': {
      desc: t('ventures-datacenter-desc', {
        defaultValue:
          'The infrastructure arm — six owned campuses, 148 MW of contracted power and a private backbone between them, sold as colocation, bare metal and liquid-cooled accelerated compute.',
      }),
      fact: t('ventures-fact-datacenter', { defaultValue: '6 campuses, 148 MW contracted' }),
    },
    'rmh-pmc': {
      desc: t('ventures-pmc-desc', {
        defaultValue:
          'The private security arm: operators, an intelligence cell, and a logistics tail held under a single chain of command.',
      }),
      fact: t('ventures-fact-pmc', { defaultValue: 'Operators, intelligence cell, logistics' }),
    },
    'rmh-research': {
      desc: t('ventures-research-desc', {
        defaultValue:
          'The research institute: work across twelve scientific fields, a searchable archive of its papers, and the r-index, a measure of how far a result travelled.',
      }),
      fact: t('ventures-fact-research', { defaultValue: '12 fields, an archive, the r-index' }),
    },
    'adaptive-intelligence': {
      desc: t('ventures-ai-desc-applied', {
        defaultValue:
          'The applied AI arm — the work that shows up across the platform, from the feed to the tools that build pages and games.',
      }),
      fact: t('ventures-fact-adaptive', { defaultValue: 'Applied AI across the platform' }),
    },
    deeplink: {
      desc: t('ventures-deeplink-desc', {
        defaultValue:
          'The neurotechnology arm of RMH Studios — the interface work between people and the systems the group builds.',
      }),
      fact: t('ventures-fact-deeplink', { defaultValue: 'Neurotechnology' }),
    },
    elections: {
      desc: t('ventures-elections-desc', {
        defaultValue:
          'The election desk: live results and a map for each race, forecasts you can make yourself, and leagues to compare them with friends.',
      }),
      fact: t('ventures-fact-elections', { defaultValue: 'Live results, forecasts, leagues' }),
    },
  };

  return (
    <PageFrame wide>
      <NoMargin />
      <div className="hv" data-hub="ventures">
        <header className="hv-label">
          <p className="hv-label__meta">{t('ventures-drawer', { defaultValue: 'Drawer, 7 folders' })}</p>
          <h1 className="hv-label__title">{t('nav-ventures', { ns: 'feed', defaultValue: 'RMH Ventures' })}</h1>
          <p className="hv-label__lede">
            {t('ventures-subtitle', { defaultValue: 'The brands and programmes built around RMH Studios.' })}
          </p>
        </header>
        <ol className="hv-drawer">
          {VENTURES.map((v, i) => (
            <li key={v.id} id={v.id} className="hv-folder" data-chip={v.chip} data-s={i % 4} style={{ '--i': i, '--s': i % 4 } as React.CSSProperties}>
              <Link to={v.href} className="hv-tab" aria-hidden="true" tabIndex={-1}>
                {v.name}
              </Link>
              <div className="hv-face">
                <div className="hv-copy">
                  <h2 className="hv-name">
                    <Link to={v.href} className="hv-link" aria-describedby={`hv-desc-${v.id}`}>
                      {v.name}
                    </Link>
                  </h2>
                  <p id={`hv-desc-${v.id}`} className="hv-desc">
                    {copy[v.id].desc}
                  </p>
                  <p className="hv-fact">{copy[v.id].fact}</p>
                  <p className="hv-open" aria-hidden="true">
                    {t('ventures-open', { defaultValue: 'Open {{name}}', name: v.name })}
                    <span className="hv-arrow">→</span>
                  </p>
                </div>
                <div className="hv-art">
                  <Scene id={v.id} />
                </div>
              </div>
            </li>
          ))}
        </ol>
      </div>
    </PageFrame>
  );
}
