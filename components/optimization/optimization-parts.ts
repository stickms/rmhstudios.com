import type { T } from './optimization-data';

/** The report's parts in order: the id each `OpPart` carries and the name the contents lists and the part wears. */
export function getOptParts(t: T): { id: string; label: string }[] {
  return [
    { id: 'opt-glance', label: t('pp-opt-part-glance', { ns: 'c-rmh-research', defaultValue: 'Performance at a glance' }) },
    { id: 'opt-philosophy', label: t('pp-opt-part-philosophy', { ns: 'c-rmh-research', defaultValue: 'The philosophy' }) },
    { id: 'opt-runtime', label: t('pp-opt-part-runtime', { ns: 'c-rmh-research', defaultValue: 'Instant, on purpose.' }) },
    { id: 'opt-render', label: t('pp-opt-part-render', { ns: 'c-rmh-research', defaultValue: 'Painted before you blink.' }) },
    { id: 'opt-bundle', label: t('pp-opt-part-bundle', { ns: 'c-rmh-research', defaultValue: 'Download only what this screen needs.' }) },
    { id: 'opt-build', label: t('pp-opt-part-build', { ns: 'c-rmh-research', defaultValue: 'Fast to build. Fast to ship.' }) },
    { id: 'opt-buildpipe', label: t('pp-opt-part-buildpipe', { ns: 'c-rmh-research', defaultValue: 'Forty seconds, measured.' }) },
    { id: 'opt-deploy', label: t('pp-opt-part-deploy', { ns: 'c-rmh-research', defaultValue: 'From commit to production, quickly.' }) },
    { id: 'opt-milestones', label: t('pp-opt-part-milestones', { ns: 'c-rmh-research', defaultValue: 'We optimize against numbers.' }) },
    { id: 'opt-measure', label: t('pp-opt-part-measure', { ns: 'c-rmh-research', defaultValue: 'Measured, not guessed.' }) },
    { id: 'opt-advanced', label: t('pp-opt-part-advanced', { ns: 'c-rmh-research', defaultValue: 'The clever bits.' }) },
    { id: 'opt-faq', label: t('pp-opt-part-faq', { ns: 'c-rmh-research', defaultValue: 'The things people ask.' }) },
    { id: 'opt-close', label: t('pp-opt-part-close', { ns: 'c-rmh-research', defaultValue: 'The fastest version is the next one.' }) },
  ];
}
