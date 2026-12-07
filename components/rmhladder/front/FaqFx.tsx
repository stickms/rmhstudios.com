/**
 * Questions, laid out for the flythrough (components/venture-fx Flythrough): three bays (the board, your desk, your
 * data), flat and ordinary by default, a hall to fly down when the visitor turns it on.
 */
import { useTranslation } from 'react-i18next';
import { Flythrough, FlythroughSection } from '@/components/venture-fx/Flythrough';
import { CornerFiligree } from '../site/ornament';
import type { FaqItem } from './FaqPage';

export function FaqFlythrough({ items }: { items: FaqItem[] }) {
  const { t } = useTranslation('c-rmhladder');
  const bays = [
    {
      key: 'board',
      title: t('fx.bay.board', { defaultValue: 'The board' }),
      ids: ['source', 'verified', 'us', 'disappeared'],
    },
    { key: 'desk', title: t('fx.bay.desk', { defaultValue: 'Your desk' }), ids: ['apply', 'resume', 'own'] },
    { key: 'data', title: t('fx.bay.data', { defaultValue: 'Your data' }), ids: ['alerts', 'calendar', 'data'] },
  ];
  return (
    <Flythrough
      enterLabel={t('fx.fly.on', { defaultValue: 'Fly down the hall' })}
      exitLabel={t('fx.fly.off', { defaultValue: 'Back to the page' })}
      navLabel={t('fx.fly.nav', { defaultValue: 'Bays of questions' })}
      className="lx-fly"
      toggleClassName="lx-btn"
    >
      {bays.map((bay) => (
        <FlythroughSection key={bay.key} label={bay.title} className="lx-bay">
          <h2 className="lx-display lx-display--sm lx-bay__title">{bay.title}</h2>
          <div className="lx-faq">
            {bay.ids.map((id) => {
              const item = items.find((i) => i.id === id);
              if (!item) return null;
              return (
                <details key={id} id={id} className="lx-faq__item">
                  <summary className="lx-faq__q">
                    <CornerFiligree className="lx-faq__corner" />
                    <span>{item.q}</span>
                  </summary>
                  <p className="lx-faq__a">{item.a}</p>
                </details>
              );
            })}
          </div>
        </FlythroughSection>
      ))}
    </Flythrough>
  );
}
