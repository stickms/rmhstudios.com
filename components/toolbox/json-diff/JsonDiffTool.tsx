import { useMemo, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { AreaField } from '@/components/toolbox/fields';
import { FieldError, ToolFrame, ToolSection } from '@/components/toolbox/ToolFrame';
import { diffJson } from '@/lib/toolbox/json-diff';
import { cn } from '@/lib/utils';

function read(text: string): { ok: true; value: unknown } | { ok: false } {
  try {
    return { ok: true, value: JSON.parse(text) as unknown };
  } catch {
    return { ok: false };
  }
}

const show = (v: unknown) => JSON.stringify(v);

export function JsonDiffTool() {
  const { t } = useTranslation('toolbox');
  const [left, setLeft] = useState('{\n  "name": "toolbox",\n  "tools": ["json", "csv"],\n  "version": 1\n}');
  const [right, setRight] = useState('{\n  "name": "toolbox",\n  "tools": ["json", "csv", "yaml"],\n  "version": 2,\n  "beta": true\n}');
  const a = useMemo(() => read(left), [left]);
  const b = useMemo(() => read(right), [right]);
  const changes = useMemo(() => (a.ok && b.ok ? diffJson(a.value, b.value) : []), [a, b]);
  const mark = (kind: 'added' | 'removed' | 'changed') => (kind === 'added' ? '+' : kind === 'removed' ? '−' : '~');

  return (
    <ToolFrame slug="json-diff">
      <AreaField label={t('jsondiff-before', { defaultValue: 'Before' })} value={left} onChange={setLeft} rows={9} invalid={!a.ok && left.trim() !== ''} />
      {!a.ok && left.trim() !== '' && <FieldError>{t('jsondiff-error-before', { defaultValue: 'The first side is not valid JSON.' })}</FieldError>}
      <AreaField label={t('jsondiff-after', { defaultValue: 'After' })} value={right} onChange={setRight} rows={9} invalid={!b.ok && right.trim() !== ''} />
      {!b.ok && right.trim() !== '' && <FieldError>{t('jsondiff-error-after', { defaultValue: 'The second side is not valid JSON.' })}</FieldError>}
      {a.ok && b.ok && (
        <ToolSection
          title={
            changes.length === 0
              ? t('jsondiff-same', { defaultValue: 'No differences' })
              : t('jsondiff-count', { defaultValue_one: '{{count}} difference', defaultValue: '{{count}} differences', count: changes.length })
          }
        >
          <ul>
            {changes.map((c, i) => (
              <li key={i} className="rule-row flex flex-col gap-1 py-2">
                <span className="flex items-baseline gap-2">
                  <span aria-hidden className="w-4 font-mono">
                    {mark(c.kind)}
                  </span>
                  <code dir="ltr" className="min-w-0 break-all font-mono text-sm">
                    {c.path}
                  </code>
                  <span className="t-meta shrink-0">
                    {c.kind === 'added' ? t('jsondiff-added', { defaultValue: 'added' }) : c.kind === 'removed' ? t('jsondiff-removed', { defaultValue: 'removed' }) : t('jsondiff-changed', { defaultValue: 'changed' })}
                  </span>
                </span>
                <span dir="ltr" className="ps-6 font-mono text-sm break-all">
                  {c.kind !== 'added' && <span className={cn('text-site-danger')}>{show(c.before)}</span>}
                  {c.kind === 'changed' && <span className="text-site-text-muted"> → </span>}
                  {c.kind !== 'removed' && <span className={cn('text-site-success')}>{show(c.after)}</span>}
                </span>
              </li>
            ))}
          </ul>
        </ToolSection>
      )}
    </ToolFrame>
  );
}
