import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { LabeledSelect, LabeledInput, AreaField } from '@/components/toolbox/fields';
import { FieldError, ResultRow, ToolFrame, ToolSection, ToolSwitch } from '@/components/toolbox/ToolFrame';
import { CopyButton } from '@/components/ui/copy-button';
import { BUMP_KINDS, bumpVersion, compareVersions, maxSatisfying, parseVersion, satisfiesRange, type BumpKind } from '@/lib/toolbox/semver-tool';

export function SemverTool() {
  const { t } = useTranslation('toolbox');
  const [version, setVersion] = useState('1.4.2');
  const [other, setOther] = useState('1.10.0');
  const [range, setRange] = useState('^1.2.0');
  const [pre, setPre] = useState(false);
  const [bump, setBump] = useState<BumpKind>('minor');
  const [list, setList] = useState('1.0.0\n1.4.9\n1.9.0\n2.0.0\n2.1.0-beta.1');

  const parsed = parseVersion(version);
  const cmp = compareVersions(version, other);
  const ok = satisfiesRange(version, range, pre);
  const bumped = bumpVersion(version, bump);
  const best = maxSatisfying(list.split(/\s+/).filter(Boolean), range);

  const bumpName = (k: BumpKind): string => {
    switch (k) {
      case 'major':
        return t('semver-major', { defaultValue: 'Major' });
      case 'minor':
        return t('semver-minor', { defaultValue: 'Minor' });
      case 'patch':
        return t('semver-patch', { defaultValue: 'Patch' });
      case 'premajor':
        return t('semver-premajor', { defaultValue: 'Pre-major' });
      case 'preminor':
        return t('semver-preminor', { defaultValue: 'Pre-minor' });
      case 'prepatch':
        return t('semver-prepatch', { defaultValue: 'Pre-patch' });
      case 'prerelease':
        return t('semver-prerelease', { defaultValue: 'Next pre-release' });
    }
  };

  return (
    <ToolFrame slug="semver">
      <LabeledInput label={t('semver-version', { defaultValue: 'Version' })} value={version} onChange={setVersion} mono invalid={version.trim() !== '' && !parsed} />
      {version.trim() !== '' && !parsed && <FieldError>{t('semver-error', { defaultValue: 'A version looks like 1.2.3, with an optional -beta.1 and +build.' })}</FieldError>}
      {parsed && (
        <ToolSection title={t('semver-parts', { defaultValue: 'Parts' })}>
          <div>
            <ResultRow label={t('semver-major', { defaultValue: 'Major' })} value={parsed.major} />
            <ResultRow label={t('semver-minor', { defaultValue: 'Minor' })} value={parsed.minor} />
            <ResultRow label={t('semver-patch', { defaultValue: 'Patch' })} value={parsed.patch} />
            {parsed.prerelease.length > 0 && <ResultRow label={t('semver-pre-label', { defaultValue: 'Pre-release' })} value={parsed.prerelease.join('.')} />}
            {parsed.build.length > 0 && <ResultRow label={t('semver-build', { defaultValue: 'Build' })} value={parsed.build.join('.')} />}
          </div>
        </ToolSection>
      )}
      <ToolSection title={t('semver-compare', { defaultValue: 'Compare' })}>
        <LabeledInput label={t('semver-other', { defaultValue: 'Against' })} value={other} onChange={setOther} mono invalid={other.trim() !== '' && !parseVersion(other)} />
        {cmp !== null && (
          <p className="t-body" aria-live="polite">
            {cmp === 0
              ? t('semver-equal', { defaultValue: 'The versions are equal.' })
              : cmp > 0
                ? t('semver-newer', { defaultValue: '{{a}} is newer than {{b}}.', a: parsed?.normalized ?? version, b: parseVersion(other)?.normalized ?? other })
                : t('semver-older', { defaultValue: '{{a}} is older than {{b}}.', a: parsed?.normalized ?? version, b: parseVersion(other)?.normalized ?? other })}
          </p>
        )}
      </ToolSection>
      <ToolSection title={t('semver-range', { defaultValue: 'Does it satisfy a range?' })}>
        <LabeledInput label={t('semver-range-input', { defaultValue: 'Range' })} value={range} onChange={setRange} mono placeholder="^1.2.0, ~1.2.3, >=1.0.0 <2.0.0, 1.x" invalid={ok === null && range.trim() !== ''} />
        <ToolSwitch label={t('semver-pre', { defaultValue: 'Allow pre-releases' })} checked={pre} onCheckedChange={setPre} />
        {ok !== null && (
          <p className="t-body" aria-live="polite">
            {ok ? t('semver-yes', { defaultValue: 'Yes, {{v}} satisfies {{r}}.', v: parsed?.normalized ?? version, r: range.trim() }) : t('semver-no', { defaultValue: 'No, {{v}} does not satisfy {{r}}.', v: parsed?.normalized ?? version, r: range.trim() })}
          </p>
        )}
        <AreaField label={t('semver-list', { defaultValue: 'Versions to choose from, one per line' })} value={list} onChange={setList} rows={5} />
        {best && <ResultRow label={t('semver-best', { defaultValue: 'Highest that satisfies the range' })} value={best} action={<CopyButton value={best} />} />}
      </ToolSection>
      <ToolSection title={t('semver-bump', { defaultValue: 'Bump' })}>
        <LabeledSelect label={t('semver-bump-kind', { defaultValue: 'Bump the' })} value={bump} onChange={setBump} options={BUMP_KINDS.map((k) => ({ value: k, label: bumpName(k) }))} />
        {bumped && <ResultRow label={t('semver-bumped', { defaultValue: 'Next version' })} value={bumped} action={<CopyButton value={bumped} />} />}
      </ToolSection>
    </ToolFrame>
  );
}
