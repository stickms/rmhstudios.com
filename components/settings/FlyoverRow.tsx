import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { FlyoverIcon, useFlyoverIconAmount } from '@/components/flyover/FlyoverIcon';
import { SettingsSelectRow } from '@/components/settings/SettingsSelectRow';
import { FLYOVER_LEVELS, isFlyoverSetting, type FlyoverSetting } from '@/lib/appearance/prefs';

/**
 * "Flyover" (Sprint 16, 03): long pages and feeds lift into a moving 3D drawing, or stay flat. Beside the name, the
 * flyover's icon morphs with the dropdown's hover and focus. When the setting is On but the flyover is off anyway,
 * a second line says why: the device asks for reduced motion, or Globe motion is Still (above it, in this section).
 */
export function FlyoverRow({
  value,
  still,
  onChange,
}: {
  value: FlyoverSetting;
  still: boolean;
  onChange: (value: FlyoverSetting) => void;
}) {
  const { t } = useTranslation('flyover-settings');
  const [active, setActive] = useState(false);
  const amount = useFlyoverIconAmount(active);
  // The OS signal, live: the row says so the moment the device's setting changes. False until mounted (SSR).
  const [reduced, setReduced] = useState(false);
  useEffect(() => {
    if (typeof window.matchMedia !== 'function') return;
    const query = window.matchMedia('(prefers-reduced-motion: reduce)');
    const sync = () => setReduced(query.matches);
    sync();
    query.addEventListener('change', sync);
    return () => query.removeEventListener('change', sync);
  }, []);
  const why =
    value !== 'on'
      ? null
      : reduced
        ? t('setting-off-reduced-motion', { defaultValue: 'Off on this device: it asks for reduced motion' })
        : still
          ? t('setting-off-still', { defaultValue: 'Off while Globe motion is Still' })
          : null;
  const labels: Record<FlyoverSetting, string> = {
    on: t('setting-on', { defaultValue: 'On' }),
    off: t('setting-off', { defaultValue: 'Off' }),
  };
  return (
    <SettingsSelectRow
      label={
        <span className="inline-flex items-center gap-2">
          <FlyoverIcon amount={amount} size={20} />
          {t('setting-label', { defaultValue: 'Flyover' })}
        </span>
      }
      hint={
        <>
          {t('setting-hint', {
            defaultValue: 'Long pages and feeds lift into a moving 3D drawing. Off shows the flat page.',
          })}
          {why ? <span className="t-meta block">{why}</span> : null}
        </>
      }
      value={value}
      onChange={(v) => {
        if (isFlyoverSetting(v)) onChange(v);
      }}
      onActiveChange={setActive}
      options={FLYOVER_LEVELS.map((id) => ({ value: id, label: labels[id] }))}
    />
  );
}
