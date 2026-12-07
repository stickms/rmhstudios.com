/**
 * The landing page's three effects from the shared kit (components/venture-fx), skinned as engraving:
 * the survey drawn under the plan by a liquid trail (LiquidReveal), the three figures as stones to handle
 * (MomentumField), and the foot of the page as a hyperspace stair-well (Tunnel).
 */
import type { ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import { LiquidReveal } from '@/components/venture-fx/LiquidReveal';
import { MomentumField } from '@/components/venture-fx/MomentumField';
import { Tunnel } from '@/components/venture-fx/Tunnel';
import { Engrave } from '../motion/Engrave';
import { SectionHead } from './shared';

/** The plan of the vault, and under it the survey that numbers its rungs. */
export function SurveyBand() {
  const { t } = useTranslation('c-rmhladder');
  return (
    <Engrave as="section" className="lx-band" aria-labelledby="lx-survey-title">
      <SectionHead
        numeral="II½"
        id="lx-survey-title"
        title={t('fx.survey.title', { defaultValue: 'The plan, and the survey beneath it' })}
        line={t('fx.survey.line', {
          defaultValue: 'Move the lamp across the plan of the vault and the survey beneath it shows through.',
        })}
      />
      <LiquidReveal
        base="/images/rmhladder/vault-plan.svg"
        reveal="/images/rmhladder/vault-survey.svg"
        alt={t('fx.survey.alt', {
          defaultValue:
            'An engraved plan of a vaulted stair hall, with the survey marks of the rungs drawn beneath it.',
        })}
        tint="#8f2d1c"
        tintStrength={0.35}
        radius={0.11}
        className="lx-survey"
      />
    </Engrave>
  );
}

/** The three numbers, as stones: pick one up and throw it. */
export function StoneBand() {
  const { t } = useTranslation('c-rmhladder');
  return (
    <MomentumField
      label={t('fx.stones.label', { defaultValue: 'Three stones to handle: twice a day, 85 points, 30 days' })}
      className="lx-stones"
      gravity={0}
      float={0.35}
      bodies={[
        {
          shape: 'dodecahedron',
          color: '#9a7428',
          metalness: 1,
          roughness: 0.3,
          size: 0.17,
          label: t('fx.stones.runs', { defaultValue: '2× a day' }),
        },
        {
          shape: 'icosahedron',
          color: '#8f2d1c',
          metalness: 0.2,
          roughness: 0.35,
          clearcoat: 0.6,
          size: 0.15,
          label: t('fx.stones.points', { defaultValue: '85 points' }),
        },
        {
          shape: 'octahedron',
          color: '#c2ad8a',
          metalness: 0.1,
          roughness: 0.55,
          size: 0.16,
          label: t('fx.stones.days', { defaultValue: '30 days' }),
        },
      ]}
    />
  );
}

/** The foot of the page: streaks of gilt and sanguine rush down the stair-well and resolve into the close. */
export function StairwellTunnel({ children }: { children: ReactNode }) {
  return (
    <Tunnel colors={['#c9a55a', '#8f2d1c', '#f7f1e3']} background="#1b130c" className="lx-tunnel">
      {children}
    </Tunnel>
  );
}
