/**
 * Heritage: one road drawn from the 1600s to now, with the seven ancestors standing along it like milestones, each
 * with its date, its picture (what it is, said plainly), its name, its story and the body it became. The road is
 * wider where the age was (a coach road, a footpath for the draisine, a flight path for the balloon). Scroll draws it,
 * and one small vehicle drives it; the coach-house halls of the old page are the three groupings the milestones sit
 * in, and the lexicon is the last milestone, set as marginal glosses.
 *
 * Complete server HTML: the road is fully drawn and every glyph parked until a script says otherwise; under reduced
 * motion nothing moves and each milestone carries its own parked vehicle.
 */
import { useEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import type { ModelSlug } from '@/lib/rmh-cars/site';
import { CarsLink, Cta } from './shared';
import { Plan } from './Plan';
import { useModels } from './models';
import { LINEAGE } from './lineage';
import { ANCESTOR, pictureCaption } from './ancestors';
import { useStill } from './motion/still';

/** The road under each milestone, in px: wide for a coach road, a footpath for the draisine, a thin flight path for the balloon. */
const ROAD: Record<ModelSlug, number> = { x: 44, black: 50, heli: 3, bike: 10, comfort: 26, green: 38, xl: 58 };

/** The first words of a paragraph, set in small capitals (the old page's drop cap, retired). */
function lead(text: string): [string, string] {
  const words = text.split(' ');
  const n = Math.min(3, words.length);
  return [words.slice(0, n).join(' '), words.length > n ? ` ${words.slice(n).join(' ')}` : ''];
}

/**
 * Scroll progress for each milestone's stretch of road (`--p`, 0 to 1) and which milestone is under the middle of the
 * screen. One rAF-throttled scroll handler, attached only while the road is on screen; nothing under reduced motion.
 */
function useRoad(root: React.RefObject<HTMLElement | null>, onIndex: (i: number) => void) {
  const still = useStill();
  useEffect(() => {
    const el = root.current;
    if (!el) return;
    if (still) return;
    const stones = Array.from(el.querySelectorAll<HTMLElement>('.hr-stone'));
    let queued = 0;
    let visible = true;
    let last = -1;
    const paint = () => {
      queued = 0;
      const vh = window.innerHeight;
      stones.forEach((s, i) => {
        const r = s.getBoundingClientRect();
        const p = Math.min(1, Math.max(0, (vh * 0.8 - r.top) / Math.max(1, r.height * 0.85)));
        s.style.setProperty('--p', p.toFixed(3));
        if (r.top <= vh * 0.5 && r.bottom > vh * 0.5 && i !== last) {
          last = i;
          onIndex(i);
        }
      });
    };
    const schedule = () => {
      if (visible && !queued) queued = requestAnimationFrame(paint);
    };
    const io = new IntersectionObserver(([e]) => {
      visible = Boolean(e?.isIntersecting);
      schedule();
    });
    io.observe(el);
    el.dataset.road = 'live';
    paint();
    window.addEventListener('scroll', schedule, { passive: true });
    window.addEventListener('resize', schedule);
    return () => {
      io.disconnect();
      window.removeEventListener('scroll', schedule);
      window.removeEventListener('resize', schedule);
      if (queued) cancelAnimationFrame(queued);
      delete el.dataset.road;
    };
  }, [root, onIndex, still]);
}

export function HeritagePage() {
  const { t } = useTranslation('c-rmh-cars');
  const models = useModels();
  const road = useRef<HTMLDivElement>(null);
  const [at, setAt] = useState(0);
  useRoad(road, setAt);

  const halls = [
    { id: 'coach', title: t('fx-hall-coach', { defaultValue: 'The coach house' }), marks: ['1600s', '1700s'] },
    { id: 'early', title: t('fx-hall-early', { defaultValue: 'The workshop' }), marks: ['1783', '1817', '1838'] },
    { id: 'motor', title: t('fx-hall-motor', { defaultValue: 'The motor age' }), marks: ['1897', '1910s'] },
  ];
  const words = [
    {
      word: t('word-coach', { defaultValue: 'Coach' }),
      gloss: t('word-coach-gloss', {
        defaultValue:
          'From Kocs, a village in Hungary whose wheelwrights built a light, sprung carriage in the fifteenth century. The kocsi szekér, the cart of Kocs, gave the word to most of Europe.',
      }),
    },
    {
      word: t('word-cab', { defaultValue: 'Cab' }),
      gloss: t('word-cab-gloss', {
        defaultValue:
          'Short for cabriolet, a light two-wheeled carriage with a folding hood, let out for hire in Paris and then in London.',
      }),
    },
    {
      word: t('word-dashboard', { defaultValue: 'Dashboard' }),
      gloss: t('word-dashboard-gloss', {
        defaultValue:
          'A board across the front of a carriage that stopped the mud dashed up by the horses’ hooves. The name moved to the panel in front of the driver when the horses went.',
      }),
    },
    {
      word: t('word-chauffeur', { defaultValue: 'Chauffeur' }),
      gloss: t('word-chauffeur-gloss', {
        defaultValue:
          'French for one who heats: the stoker who kept up steam in an early steam car. The job outlived the boiler.',
      }),
    },
    {
      word: t('word-limousine', { defaultValue: 'Limousine' }),
      gloss: t('word-limousine-gloss', {
        defaultValue:
          'From the Limousin region of France, whose shepherds wore a hooded cloak. The covered compartment of the first limousines was thought to resemble it.',
      }),
    },
  ];
  const current = models.find((m) => m.slug === LINEAGE[at]!.slug)!;

  return (
    <div className="rmhc-pg hr-page" data-pg="heritage">
      <header className="hr-head rmhc-head">
        <p className="rmhc-head-kicker">{t('heritage-kicker', { defaultValue: 'Heritage' })}</p>
        <h1 className="rmhc-head-title">{t('heritage-title', { defaultValue: 'From coach-house to kerb' })}</h1>
        <p className="hr-line">
          {t('heritage-line', {
            defaultValue:
              'A mews was the row of stables and coach-houses behind a great house. Every body in ours is named for the carriage that did its job first.',
          })}
        </p>
        <p className="hr-hint" aria-hidden="true">
          {t('heritage-road-hint', { defaultValue: 'Seven milestones, 1600s to 1910s. Follow the road.' })}
        </p>
      </header>

      <div className="hr-book rmhc-paper">
        <div ref={road} className="hr-road-wrap">
          <div className="hr-traveller" aria-hidden="true">
            <Plan spec={current.body} livery={current.slug} className="hr-traveller-car" />
          </div>
          <ol
            className="hr-road"
            aria-label={t('heritage-chapters-label', { defaultValue: 'The lineage, in date order' })}
          >
            {LINEAGE.map(({ slug, mark }) => {
              const m = models.find((x) => x.slug === slug)!;
              const hall = halls.find((h) => h.marks[0] === mark);
              const photo = ANCESTOR[slug];
              const [first, rest] = lead(m.copy.ancestry);
              return (
                <li
                  key={slug}
                  className="hr-stone"
                  data-model={slug}
                  style={{ ['--road' as string]: `${ROAD[slug]}px` }}
                >
                  <svg
                    className="hr-seg hr-seg-route"
                    viewBox="0 0 60 100"
                    preserveAspectRatio="none"
                    aria-hidden="true"
                    focusable="false"
                  >
                    <path className="hr-route" d="M30 0C30 24 16 30 30 50S44 76 30 100" />
                  </svg>
                  <svg
                    className="hr-seg hr-seg-drawn"
                    viewBox="0 0 60 100"
                    preserveAspectRatio="none"
                    aria-hidden="true"
                    focusable="false"
                  >
                    <path className="hr-edge" d="M30 0C30 24 16 30 30 50S44 76 30 100" />
                    <path className="hr-bed" d="M30 0C30 24 16 30 30 50S44 76 30 100" />
                    <path className="hr-centre" d="M30 0C30 24 16 30 30 50S44 76 30 100" />
                  </svg>
                  <span className="hr-marker" aria-hidden="true">
                    <Plan spec={m.body} livery={slug} className="hr-parked" />
                  </span>
                  <div className="hr-plate">
                    {hall ? <p className="hr-hall">{hall.title}</p> : null}
                    <p className="hr-ghost" aria-hidden="true">
                      {mark}
                    </p>
                    <p className="hr-date">{mark}</p>
                    <h2 className="hr-name">{m.copy.ancestor}</h2>
                    <figure className="hr-fig">
                      <img
                        src={photo.src}
                        alt=""
                        width={photo.w}
                        height={photo.h}
                        loading="lazy"
                        decoding="async"
                        suppressHydrationWarning
                      />
                      <figcaption>{pictureCaption(t, slug)}</figcaption>
                    </figure>
                    <p className="hr-text">
                      <span className="hr-sc">{first}</span>
                      {rest}
                    </p>
                    <CarsLink to={`/rmh-cars/models/${slug}`} className="hr-became">
                      {t('heritage-became', { defaultValue: 'Became {{name}}', name: m.info.name })}
                    </CarsLink>
                  </div>
                </li>
              );
            })}
          </ol>
        </div>

        <section className="hr-lexicon" aria-labelledby="hr-words-h">
          <div className="hr-lex-head">
            <p className="hr-kicker">{t('heritage-words-kicker', { defaultValue: 'Lexicon' })}</p>
            <h2 className="hr-lex-title" id="hr-words-h">
              {t('heritage-words-title', { defaultValue: 'Words the coach-house left behind' })}
            </h2>
          </div>
          <dl className="hr-glosses">
            {words.map((w) => (
              <div key={w.word} className="hr-gloss">
                <dt>{w.word}</dt>
                <dd>{w.gloss}</dd>
              </div>
            ))}
          </dl>
        </section>
      </div>

      <footer className="hr-close">
        <p className="hr-close-line">
          {t('heritage-closing', { defaultValue: 'The horses have gone. The coach still comes to the door.' })}
        </p>
        <div className="hr-actions">
          <Cta to="/rmh-cars/models">{t('cta-showroom', { defaultValue: 'Tour the showroom' })}</Cta>
          <Cta to="/rmh-cars/ride" variant="line">
            {t('cta-ride', { defaultValue: 'Request a ride' })}
          </Cta>
        </div>
      </footer>
    </div>
  );
}
