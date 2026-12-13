/** Placeholder: the fly page is being built (see components/rmhtech/fly/). */
import { useTranslation } from 'react-i18next';
import { AiPage } from '../Shell';
import { Band, Hero } from '../kit';
import './fly.css';

export default function FlyPage() {
  const { t } = useTranslation('c-rmhtech');
  return (
    <AiPage id="fly" ground="screen">
      <Band ground="screen" width="wide">
        <Hero title={t('fly.hero.title', { defaultValue: 'Fly brain' })} />
      </Band>
    </AiPage>
  );
}
