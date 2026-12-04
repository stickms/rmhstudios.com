import { useTranslation } from 'react-i18next';

/**
 * The one announcement a skeleton region makes: a visually hidden `role="status"` with a translated name. The skeleton
 * blocks themselves are `aria-hidden`, so this is all a screen reader hears while the region loads.
 *
 * It is a real `<span>`, never a role on a `display: contents` wrapper (some engines drop those from the tree). Put it
 * inside the region being replaced (the region can also carry `aria-busy="true"`), once per region.
 */
export function LoadingStatus({ label }: { label?: string }) {
  const { t } = useTranslation('c-ui');
  return (
    <span role="status" className="sr-only">
      {label ?? t('loading', { defaultValue: 'Loading…' })}
    </span>
  );
}
