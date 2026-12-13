/**
 * The brain lab: two tools that run in the reader's browser, on the page kit (kit.tsx) on a paper ground.
 *
 * Compose (components/rmhtech/lab/Compose.tsx) builds networks of spiking populations by hand and runs them in a
 * Web Worker; Evolve (lab/Evolve.tsx) runs selection over small spiking controllers in a flat world, in another
 * worker. Between them, eight hand-built plans along one path through the animals open into Compose, and an evolved
 * agent's brain opens there too. Then what the lab is and is not, its sources as ruled rows, and the way on to the
 * fly brain and the models.
 *
 * Still path (reduced motion, or the Still motion setting): neither tool runs until the reader presses Run; Step
 * advances 10 ms. Both pause off screen and while the tab is hidden. Engines live in lib/adaptive-intelligence/lab/.
 */
import { useRef } from 'react';
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { PRESETS } from '@/lib/adaptive-intelligence/lab/presets';
import type { PresetId } from '@/lib/adaptive-intelligence/lab/presets';
import { SOURCES, SOURCE_ORDER } from '@/lib/adaptive-intelligence/lab/sources';
import type { Composition } from '@/lib/adaptive-intelligence/lab/types';
import { AiPage } from '../Shell';
import { Band, Cta, Hero, SectionHead, Tile, Tiles } from '../kit';
import { useStill } from '../motion/prefers';
import { Compose } from '../lab/Compose';
import type { ComposeHandle } from '../lab/Compose';
import { Evolve } from '../lab/Evolve';
import { Btn } from '../lab/controls';
import { usePresetText, useSourceNotes } from '../lab/text';
import './lab.css';

function Presets({ onOpen }: { onOpen: (id: PresetId) => void }) {
  const { t } = useTranslation('c-rmhtech');
  const text = usePresetText();
  return (
    <Band ground="paper" width="wide" id="presets" labelledBy="presets-h">
      <SectionHead
        id="presets-h"
        title={t('lab.presets.title', { defaultValue: 'From nerve net to cortex.' })}
        turn={t('lab.presets.turn', { defaultValue: 'Eight plans, built by hand.' })}
        lede={t('lab.presets.lede', {
          defaultValue:
            'Each follows a step on one path through the animals and is drawn from the papers cited under it. They are sketches small enough to run here, and each says what it leaves out.',
        })}
      />
      <Tiles className="lb-presets">
        {PRESETS.map((p) => {
          const tx = text[p.id];
          return (
            <Tile
              key={p.id}
              span={6}
              as="article"
              eyebrow={tx.stage}
              title={tx.title}
              titleId={`preset-${p.id}`}
              body={
                <>
                  <p>{tx.body}</p>
                  <p className="lb-limits-line">{tx.limits}</p>
                  <p className="lb-cites">
                    {p.sources.map((s, k) => (
                      <span key={s}>
                        {k > 0 ? ' · ' : null}
                        <a href={SOURCES[s].url} rel="noopener noreferrer" target="_blank">
                          {t('lab.cite', {
                            defaultValue: '{{who}} {{year}}',
                            who: SOURCES[s].authors.split(/[,&]/)[0]!.trim(),
                            year: SOURCES[s].year,
                          })}
                        </a>
                      </span>
                    ))}
                  </p>
                </>
              }
            >
              <div className="lb-tile-act">
                <Btn ghost onClick={() => onOpen(p.id)} label={t('lab.presets.open-label', { defaultValue: 'Open {{name}} in Compose', name: tx.title })}>
                  {t('lab.presets.open', { defaultValue: 'Open in Compose' })}
                </Btn>
              </div>
            </Tile>
          );
        })}
      </Tiles>
    </Band>
  );
}

function Limits() {
  const { t } = useTranslation('c-rmhtech');
  const is = [
    t('lab.is.1', { defaultValue: 'Spiking cells with published equations, run step by step at 0.5 ms, with noise in the membrane, the synapse and the timing.' }),
    t('lab.is.2', { defaultValue: 'Plans after published circuits, small enough to run in a browser, each naming what it leaves out.' }),
    t('lab.is.3-2', { defaultValue: 'A toy of selection. Controllers copy with mutations, and the ones that eat and escape leave more copies.' }),
    t('lab.is.4', { defaultValue: 'Seeded, so the same composition and seed give the same run on the same browser.' }),
  ];
  const not = [
    t('lab.not.1', { defaultValue: 'A history of the brain. Living animals are not ancestors of each other, and these plans are not a sequence that happened.' }),
    t('lab.not.2', { defaultValue: 'A model of any one animal. The cell counts, wiring and rates are chosen to show an idea, then tuned until it shows.' }),
    t('lab.not.3', { defaultValue: 'Evidence about how brains evolved. The world, the senses and the mutations are ours, and selection here only finds what they allow.' }),
    t('lab.not.4', { defaultValue: 'A mind. Nothing here thinks, feels or knows it is running.' }),
  ];
  return (
    <Band ground="paper" width="base" id="limits" labelledBy="limits-h">
      <SectionHead id="limits-h" title={t('lab.limits.title', { defaultValue: 'What this is and is not.' })} />
      <div className="lb-limits">
        <section aria-labelledby="limits-is">
          <h3 id="limits-is" className="lb-limits-h">
            {t('lab.limits.is', { defaultValue: 'What it is' })}
          </h3>
          <ul>
            {is.map((s, k) => (
              <li key={k}>{s}</li>
            ))}
          </ul>
        </section>
        <section aria-labelledby="limits-not">
          <h3 id="limits-not" className="lb-limits-h">
            {t('lab.limits.not', { defaultValue: 'What it is not' })}
          </h3>
          <ul>
            {not.map((s, k) => (
              <li key={k}>{s}</li>
            ))}
          </ul>
        </section>
      </div>
    </Band>
  );
}

function Sources() {
  const { t } = useTranslation('c-rmhtech');
  const notes = useSourceNotes();
  return (
    <Band ground="paper" width="base" id="sources" labelledBy="sources-h">
      <SectionHead
        id="sources-h"
        title={t('lab.sources.title', { defaultValue: 'Sources.' })}
        lede={t('lab.sources.lede', { defaultValue: 'The papers and books the cells, the plans and the selection follow, with what each is used for.' })}
      />
      <ol className="lb-sources" aria-label={t('lab.sources.label', { defaultValue: 'Sources' })}>
        {SOURCE_ORDER.map((id) => {
          const s = SOURCES[id];
          return (
            <li key={id} className="lb-source">
              <p className="lb-source-what">{notes[id]}</p>
              <p className="lb-source-cite">
                <a href={s.url} rel="noopener noreferrer" target="_blank" lang="en">
                  <bdi>
                    {s.authors} ({s.year}). {s.title}. <i>{s.venue}</i>.
                  </bdi>
                </a>
              </p>
            </li>
          );
        })}
      </ol>
    </Band>
  );
}

export default function LabPage() {
  const { t } = useTranslation('c-rmhtech');
  const still = useStill();
  const compose = useRef<ComposeHandle>(null);
  const toCompose = () => {
    document.getElementById('compose')?.scrollIntoView({ behavior: still ? 'auto' : 'smooth', block: 'start' });
  };
  const openPreset = (id: PresetId) => {
    compose.current?.loadPreset(id);
    toCompose();
  };
  const openComposition = (c: Composition) => {
    compose.current?.load(c);
    toCompose();
  };
  return (
    <AiPage id="lab" ground="paper">
      <Band ground="paper" width="wide" labelledBy="ai-h1">
        <Hero
          title={t('lab.hero.title-2', { defaultValue: 'Brain lab.' })}
          turn={t('lab.hero.turn', { defaultValue: 'Build a brain, or grow one.' })}
          lede={t('lab.hero.lede', {
            defaultValue:
              'Two tools that run in your browser. Compose wires populations of spiking cells by hand, from a nerve net to a balanced cortex. Evolve lets selection grow small spiking brains for creatures that hunt food and flee predators.',
          })}
          actions={
            <>
              <a href="#compose" className="ai-btn">
                {t('lab.hero.compose', { defaultValue: 'Compose' })}
              </a>
              <a href="#evolve" className="ai-btn ai-btn--ghost">
                {t('lab.hero.evolve', { defaultValue: 'Evolve' })}
              </a>
            </>
          }
          meta={t('lab.hero.meta', { defaultValue: 'Everything runs on this device. Nothing you build is sent anywhere.' })}
        />
      </Band>

      <Band ground="screen" width="wide" id="compose" labelledBy="compose-h" className="lb-stage">
        <SectionHead
          id="compose-h"
          title={t('lab.compose.title', { defaultValue: 'Compose.' })}
          turn={t('lab.compose.turn', { defaultValue: 'Wire a network, then run it.' })}
          lede={t('lab.compose.lede', {
            defaultValue:
              'Populations of excitatory and inhibitory cells, each leaky, two-variable or a smooth rate, with noise and a background drive. Connect them by chance, weight and delay, and let a connection learn from spike timing.',
          })}
        />
        <Compose ref={compose} titleId="compose-h" />
      </Band>

      <Presets onOpen={openPreset} />

      <Band ground="screen" width="wide" id="evolve" labelledBy="evolve-h" className="lb-stage">
        <SectionHead
          id="evolve-h"
          title={t('lab.evolve.title', { defaultValue: 'Evolve.' })}
          turn={t('lab.evolve.turn', { defaultValue: 'Selection over small brains.' })}
          lede={t('lab.evolve.lede', {
            defaultValue:
              'Each creature has two eyes for food, predators and light, two motors, and a spiking brain grown from its genome. The ones that eat and escape leave copies, with neurons and connections added, removed, reweighted or whole modules duplicated.',
          })}
        />
        <Evolve titleId="evolve-h" onOpen={openComposition} />
      </Band>

      <Limits />
      <Sources />

      <Band ground="sheet" width="base" labelledBy="lab-close-h">
        <Cta
          id="lab-close-h"
          title={t('lab.close.title', { defaultValue: 'These are sketches.' })}
          turn={t('lab.close.turn', { defaultValue: 'The fly brain is a wiring diagram.' })}
          body={t('lab.close.body', {
            defaultValue: 'Run a model built from a real connectome, or read how each of our models is made and checked.',
          })}
          actions={
            <>
              <Link to="/adaptive-intelligence/fly" className="ai-btn">
                {t('lab.close.fly', { defaultValue: 'Try the fly' })}
              </Link>
              <Link to="/adaptive-intelligence/models" className="ai-btn ai-btn--ghost">
                {t('lab.close.models', { defaultValue: 'See the models' })}
              </Link>
            </>
          }
        />
      </Band>
    </AiPage>
  );
}
