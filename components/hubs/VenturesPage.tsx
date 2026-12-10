import { Fragment } from 'react';
import { useTranslation } from 'react-i18next';
import { PageLayout } from '@/components/feed/PageLayout';
import { HubPanel, HubPanelTrigger, hubAnchor } from './HubMenu';
import { VENTURES, type VentureTab } from './identities';
import { Scene } from './scenes';
import { morphAnchorStyle } from '@/components/ui/morph-menu';
import { Swatches, Wordmark, WordmarkSprite } from './Swatches';

/**
 * /ventures: the studio's sample book of its brands, a drawer of seven folders on the site's own paper. Each folder is
 * the brand's chip (its ground, ink, accent and wordmark, hubs.css) mounted with one keyline, and its scene is drawn
 * from a true fact of the brand. The folders stack as you scroll (ventures.css). No script: a static document.
 */
export function VenturesPage() {
  const { t } = useTranslation(['site', 'feed']);

  // Spelled out per id: i18next-cli cannot see through a computed key, and a key it never sees is never translated.
  const copy: Record<VentureTab, { desc: string; fact: string }> = {
    'rmh-capital': {
      desc: t('ventures-capital-desc-v2', {
        defaultValue:
          'The investment arm of RMH Studios. Long-horizon capital placed behind the operators, technology and infrastructure the group builds around.',
      }),
      fact: t('ventures-fact-capital', { defaultValue: 'Long-horizon capital behind the operators' }),
    },
    'rmh-datacenter': {
      desc: t('ventures-datacenter-desc-v2', {
        defaultValue:
          'The infrastructure arm. Six owned campuses, 148 MW of contracted power and a private backbone between them, sold as colocation, bare metal and liquid-cooled accelerated compute.',
      }),
      fact: t('ventures-fact-datacenter', { defaultValue: '6 campuses, 148 MW contracted' }),
    },
    'rmh-pmc': {
      desc: t('ventures-pmc-desc-v2', {
        defaultValue:
          'The private security arm. Operators, an intelligence cell and a logistics tail, held under a single chain of command.',
      }),
      fact: t('ventures-fact-pmc', { defaultValue: 'Operators, intelligence cell, logistics' }),
    },
    'rmh-research': {
      // Non-breaking hyphens (U+2011): "r-index" never breaks across a line.
      desc: t('ventures-research-desc-v2', {
        defaultValue:
          'The research institute. Work across twelve scientific fields, a searchable archive of its papers, and the r‑index, a measure of how far a result travelled.',
      }),
      fact: t('ventures-fact-research-v2', { defaultValue: '12 fields, an archive, the r‑index' }),
    },
    'adaptive-intelligence': {
      desc: t('ventures-ai-desc-v2', {
        defaultValue:
          'The applied AI arm. Its work shows up across the platform, from the feed to the tools that build pages and games.',
      }),
      fact: t('ventures-fact-adaptive', { defaultValue: 'Applied AI across the platform' }),
    },
    deeplink: {
      desc: t('ventures-deeplink-desc-v2', {
        defaultValue:
          'The neurotechnology arm of RMH Studios. It builds the interface between people and the systems the group makes.',
      }),
      fact: t('ventures-fact-deeplink', { defaultValue: 'Neurotechnology' }),
    },
    elections: {
      desc: t('ventures-elections-desc-v2', {
        defaultValue:
          'The election desk. Live results and a map for each race, forecasts you can make yourself, and leagues to compare them with friends.',
      }),
      fact: t('ventures-fact-elections', { defaultValue: 'Live results, forecasts, leagues' }),
    },
  };

  return (
    <PageLayout
      title={t('nav-ventures', { ns: 'feed', defaultValue: 'RMH Ventures' })}
      description={t('ventures-subtitle', { defaultValue: 'The brands and programmes built around RMH Studios.' })}
    >
      <div className="hv" data-hub="ventures">
        <WordmarkSprite chips={VENTURES.map((v) => v.chip)} />
        <ol className="hv-drawer">
          {VENTURES.map((v, i) => (
            <Fragment key={v.id}>
              <li
                id={v.id}
                className="hv-folder"
                data-chip={v.chip}
                data-s={i % 4}
                data-mp-host=""
                style={{ '--i': i, '--s': i % 4, ...morphAnchorStyle(hubAnchor(v.chip)) } as React.CSSProperties}
              >
                <div className="hv-tab" aria-hidden="true">
                  <Wordmark chip={v.chip} name={v.name} />
                </div>
                <div className="hv-face">
                  <div className="hv-copy">
                    <h2 className="hv-name">
                      <Wordmark chip={v.chip} name={v.name} />
                    </h2>
                    <p id={`hv-desc-${v.id}`} className="hv-desc">
                      <bdi>{copy[v.id].desc}</bdi>
                    </p>
                    <p className="hv-fact">
                      <bdi>{copy[v.id].fact}</bdi>
                    </p>
                    <div className="hv-foot">
                      <HubPanelTrigger chip={v.chip} className="hv-open hv-link" aria-describedby={`hv-desc-${v.id}`}>
                        {t('ventures-open', { defaultValue: 'Open {{name}}', name: v.name })}
                        <span className="hv-arrow" aria-hidden="true">
                          →
                        </span>
                      </HubPanelTrigger>
                      <Swatches chip={v.chip} />
                    </div>
                  </div>
                  <div className="hv-art">
                    <Scene id={v.id} />
                  </div>
                </div>
                <HubPanel chip={v.chip} />
              </li>
            </Fragment>
          ))}
        </ol>
      </div>
    </PageLayout>
  );
}
