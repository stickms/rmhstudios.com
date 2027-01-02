import { useTranslation } from 'react-i18next';
import { Select } from '@/components/ui/select';

export function VersionFilter({
  value,
  versions,
  onChange,
}: {
  value: string;
  versions: string[];
  onChange: (version: string) => void;
}) {
  const { t } = useTranslation('f-ops');
  return (
    <label className="flex flex-wrap items-center gap-2 t-body">
      <span>{t('gr-version', { defaultValue: 'Version' })}</span>
      <Select value={value} onChange={(e) => onChange(e.target.value)}>
        <option value="">{t('gr-all-versions', { defaultValue: 'All versions' })}</option>
        {versions.map((v) => (
          <option key={v} value={v}>
            {v}
          </option>
        ))}
      </Select>
    </label>
  );
}
