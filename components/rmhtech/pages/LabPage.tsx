/** Placeholder: the lab page is being built (see components/rmhtech/lab/). */
import { useTranslation } from 'react-i18next';
import { AiPage } from '../Shell';
import { Band, Hero } from '../kit';
import './lab.css';

export default function LabPage() {
  const { t } = useTranslation('c-rmhtech');
  return (
    <AiPage id="lab" ground="paper">
      <Band ground="paper" width="wide">
        <Hero title={t('lab.hero.title', { defaultValue: 'Brain lab' })} />
      </Band>
    </AiPage>
  );
}
