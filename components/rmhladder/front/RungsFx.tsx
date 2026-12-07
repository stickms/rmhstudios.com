/**
 * The rungs page's effects: the seven rungs on a turning cylinder (Cylinder), the two ways off the ladder as cards
 * that turn over (Flip3D), and the desk's note poured out of a point (Genie).
 */
import { useTranslation } from 'react-i18next';
import { Cylinder } from '@/components/venture-fx/Cylinder';
import { Flip3D } from '@/components/venture-fx/Flip3D';
import { Genie } from '@/components/venture-fx/Genie';
import { CLIMB_STAGES } from '../PipelineLadder';
import { Engrave } from '../motion/Engrave';
import { Plate, roman } from '../site/ornament';
import { SectionHead } from './shared';

export function RungCylinder() {
  const { t } = useTranslation('c-rmhladder');
  const names: Record<(typeof CLIMB_STAGES)[number], string> = {
    not_applied: t('fx.cyl.notApplied', { defaultValue: 'Not applied' }),
    planning: t('fx.cyl.planning', { defaultValue: 'Planning' }),
    applied: t('fx.cyl.applied', { defaultValue: 'Applied' }),
    networking: t('fx.cyl.networking', { defaultValue: 'Networking' }),
    interviewing: t('fx.cyl.interviewing', { defaultValue: 'Interviewing' }),
    final_round: t('fx.cyl.finalRound', { defaultValue: 'Final round' }),
    offer: t('fx.cyl.offer', { defaultValue: 'Offer' }),
  };
  const items = CLIMB_STAGES.map((s, i) => ({ id: s, name: names[s], n: roman(i + 1) }));
  return (
    <Engrave as="section" className="lx-band" aria-labelledby="lx-cyl-title">
      <SectionHead
        numeral="III½"
        id="lx-cyl-title"
        title={t('fx.cyl.title', { defaultValue: 'The stair, turned about' })}
        line={t('fx.cyl.line', {
          defaultValue: 'Drag or scroll sideways to turn it; the arrow keys step between rungs.',
        })}
      />
      <Cylinder
        items={items}
        getKey={(it) => it.id}
        label={t('fx.cyl.label', { defaultValue: 'The seven rungs, on a turning ring' })}
        className="lx-cyl"
        listClassName="lx-cyl__list"
        faceClassName="lx-cyl__face"
        renderItem={(it) => (
          <>
            <span className="lx-cyl__n" aria-hidden>
              {it.n}
            </span>
            <span className="lx-cyl__name">{it.name}</span>
          </>
        )}
      />
    </Engrave>
  );
}

/** Rejected and withdrawn: each card turns over to say what Insights learns from it. */
export function OffFlip() {
  const { t } = useTranslation('c-rmhladder');
  const cards = [
    {
      key: 'rejected',
      title: t('rungs.off.rejected', { defaultValue: 'Rejected' }),
      text: t('rungs.off.rejectedText', {
        defaultValue:
          'Mark it, with the rung it fell from. A rejection after a final round says something different from silence after applying.',
      }),
      back: t('fx.flip.rejectedBack', {
        defaultValue: 'Insights learns: which rung most of your applications fall from, by programme and source.',
      }),
    },
    {
      key: 'withdrawn',
      title: t('rungs.off.withdrawn', { defaultValue: 'Withdrawn' }),
      text: t('rungs.off.withdrawnText', {
        defaultValue:
          'You stepped off on purpose: another offer, a better fit, a bad loop. Your outcomes count withdrawals apart from rejections.',
      }),
      back: t('fx.flip.withdrawnBack', {
        defaultValue: 'Insights learns: that this one was your choice, so it never counts against your response rate.',
      }),
    },
  ];
  return (
    <div className="lx-pair">
      {cards.map((c, i) => (
        <Flip3D
          key={c.key}
          trigger="hover"
          label={t('fx.flip.label', { defaultValue: 'Turn the card over' })}
          className="lx-flip"
          front={
            <Plate numeral={`Tav. VIII ${i ? 'b' : 'a'}`}>
              <h3 className="lx-heading">{c.title}</h3>
              <p>{c.text}</p>
            </Plate>
          }
          back={
            <Plate numeral={`Tav. VIII ${i ? 'b' : 'a'}`} tone="vault">
              <h3 className="lx-heading">{c.title}</h3>
              <p>{c.back}</p>
            </Plate>
          }
        />
      ))}
    </div>
  );
}

/** A static note from the desk, poured out of the foot of the screen as it enters. */
export function DeskNote() {
  const { t } = useTranslation('c-rmhladder');
  return (
    <section className="lx-band">
      <Genie>
        <Plate numeral="Tav. III b">
          <h2 className="lx-heading">
            {t('fx.note.title', { defaultValue: 'One rung at a time, and back down if you must' })}
          </h2>
          <p>
            {t('fx.note.text', {
              defaultValue:
                'You can move an application down as well as up: a mis-click, a role reopened, a second round after a final. The ladder keeps the dates of every move.',
            })}
          </p>
        </Plate>
      </Genie>
    </section>
  );
}
