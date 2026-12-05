import { useMemo, useState } from 'react';
import { Plus, Trash2 } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { Button } from '@/components/ui/button';
import { CopyButton } from '@/components/ui/copy-button';
import { IconButton } from '@/components/ui/icon-button';
import { Input } from '@/components/ui/input';
import { LabeledInput } from '@/components/toolbox/fields';
import { FieldError, ResultRow, ToolFrame, ToolSection } from '@/components/toolbox/ToolFrame';
import { parseUrl, withParams, type QueryParam } from '@/lib/toolbox/url-parse';

export function UrlTool() {
  const { t } = useTranslation('toolbox');
  const [text, setText] = useState('https://example.com:8080/search/results?q=toolbox&page=2&tag=a&tag=b#top');
  // After the first edit to the rows, they own the query; until then it comes from the URL.
  const [edited, setEdited] = useState<QueryParam[] | null>(null);
  const parsed = useMemo(() => parseUrl(text), [text]);
  const params = edited ?? (parsed.ok ? parsed.params : []);
  const rebuilt = parsed.ok ? withParams(parsed.parts.href, params) : '';

  const update = (next: QueryParam[]) => setEdited(next);
  const rows: [string, string][] = parsed.ok
    ? [
        [t('url-protocol', { defaultValue: 'Scheme' }), parsed.parts.protocol],
        [t('url-host', { defaultValue: 'Host' }), parsed.parts.hostname],
        [t('url-port', { defaultValue: 'Port' }), parsed.parts.port],
        [t('url-path', { defaultValue: 'Path' }), parsed.parts.pathname],
        [t('url-fragment', { defaultValue: 'Fragment' }), parsed.parts.hash],
        [t('url-user', { defaultValue: 'User' }), parsed.parts.username],
        [t('url-password', { defaultValue: 'Password' }), parsed.parts.password],
        [t('url-origin', { defaultValue: 'Origin' }), parsed.parts.origin],
      ]
    : [];

  return (
    <ToolFrame slug="url">
      <LabeledInput
        label={t('url-input', { defaultValue: 'URL' })}
        value={text}
        onChange={(v) => {
          setText(v);
          setEdited(null);
        }}
        mono
        invalid={text.trim() !== '' && !parsed.ok}
      />
      {text.trim() !== '' && !parsed.ok && <FieldError>{t('url-error', { defaultValue: 'This is not a URL the browser can read.' })}</FieldError>}
      {parsed.ok && (
        <>
          <ToolSection title={t('url-parts', { defaultValue: 'Parts' })}>
            <div>
              {rows
                .filter(([, v]) => v !== '')
                .map(([label, value]) => (
                  <ResultRow key={label} label={label} value={value} action={<CopyButton value={value} />} />
                ))}
            </div>
          </ToolSection>
          <ToolSection
            title={t('url-query', { defaultValue: 'Query parameters' })}
            action={
              <Button variant="default" size="sm" onClick={() => update([...params, { key: '', value: '' }])}>
                <Plus aria-hidden />
                {t('url-add', { defaultValue: 'Add' })}
              </Button>
            }
          >
            {params.length === 0 && <p className="t-body text-site-text-muted">{t('url-no-params', { defaultValue: 'This URL has no query parameters.' })}</p>}
            {params.map((p, i) => (
              <div key={i} className="flex items-center gap-2">
                <Input
                  aria-label={t('url-key', { defaultValue: 'Name' })}
                  value={p.key}
                  onChange={(e) => update(params.map((q, j) => (j === i ? { ...q, key: e.target.value } : q)))}
                  className="font-mono"
                  dir="ltr"
                  spellCheck={false}
                />
                <Input
                  aria-label={t('url-value', { defaultValue: 'Value' })}
                  value={p.value}
                  onChange={(e) => update(params.map((q, j) => (j === i ? { ...q, value: e.target.value } : q)))}
                  className="font-mono"
                  dir="ltr"
                  spellCheck={false}
                />
                <IconButton icon={Trash2} label={t('url-remove', { defaultValue: 'Remove parameter' })} variant="ghost" onClick={() => update(params.filter((_, j) => j !== i))} />
              </div>
            ))}
          </ToolSection>
          <ToolSection title={t('url-result', { defaultValue: 'Rebuilt URL' })} action={<CopyButton value={rebuilt} />}>
            <p dir="ltr" className="break-all font-mono text-sm">
              {rebuilt}
            </p>
          </ToolSection>
        </>
      )}
    </ToolFrame>
  );
}
