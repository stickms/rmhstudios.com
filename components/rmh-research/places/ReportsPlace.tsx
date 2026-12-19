/**
 * /rmh-research/reports: the reports written here, as a place on the silo wall. Each report is a leaf sheet that opens
 * as a readable paper; the last sheet is Sources and credits. `reportsPlace` (reports-place.ts) makes the `Place` and
 * `PlaceSheet` draws it as the document and publishes it to the room. Nothing is fetched, so the place never loads.
 */
import { useTranslation } from 'react-i18next';
import PlaceSheet from '../paper/PlaceSheet';
import { reportsPlace } from './reports-place';

export default function ReportsPlace() {
  const { t } = useTranslation('c-rmh-research');
  const title = t('pp-nav-reports', { defaultValue: 'Reports' });
  const place = reportsPlace({
    title,
    line: t('pp-silo-line-reports', { defaultValue: 'Written here' }),
    lobby: t('lk-crumb-home', { defaultValue: 'RMH Research' }),
    researchers: t('pp-nav-register', { defaultValue: 'Researchers' }),
    reader: t('pp-nav-reader', { defaultValue: 'Free to read' }),
    report: t('rr-silo-kind-report', { defaultValue: 'Report' }),
    page: t('rr-silo-kind-page', { defaultValue: 'Page' }),
    psychology: t('rr-nav-psychology', { defaultValue: 'Psychology' }),
    featureLeak: t('rr-foot-leak', { defaultValue: 'The feature leak' }),
    optimization: t('rr-foot-speed', { defaultValue: 'Speed and optimization' }),
    sources: t('pp-foot-sources-credits', { defaultValue: 'Sources and credits' }),
  });
  return <PlaceSheet place={place} listLabel={title} />;
}
