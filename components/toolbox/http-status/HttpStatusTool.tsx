import { useMemo, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { SearchField } from '@/components/ui/search-field';
import { ToolFrame, ToolSection } from '@/components/toolbox/ToolFrame';
import { searchStatus, statusClass, type StatusClass } from '@/lib/toolbox/http-status';

const CLASSES: readonly StatusClass[] = ['1xx', '2xx', '3xx', '4xx', '5xx'];

export function HttpStatusTool() {
  const { t } = useTranslation('toolbox');
  const [query, setQuery] = useState('');
  const results = useMemo(() => searchStatus(query), [query]);

  const className = (c: StatusClass): string => {
    switch (c) {
      case '1xx':
        return t('http-1xx', { defaultValue: '1xx Informational' });
      case '2xx':
        return t('http-2xx', { defaultValue: '2xx Success' });
      case '3xx':
        return t('http-3xx', { defaultValue: '3xx Redirection' });
      case '4xx':
        return t('http-4xx', { defaultValue: '4xx Client error' });
      case '5xx':
        return t('http-5xx', { defaultValue: '5xx Server error' });
    }
  };

  return (
    <ToolFrame slug="http-status">
      <SearchField
        value={query}
        onValueChange={setQuery}
        placeholder={t('http-filter', { defaultValue: 'A code, a name, or a few words: 404, redirect, rate limit' })}
        aria-label={t('http-filter-label', { defaultValue: 'Search status codes' })}
      />
      {results.length === 0 && (
        <p className="t-body text-site-text-muted" role="status">
          {t('http-empty', { defaultValue: 'No status code matches that.' })}
        </p>
      )}
      {CLASSES.map((c) => {
        const group = results.filter((s) => statusClass(s.code) === c);
        if (group.length === 0) return null;
        return (
          <ToolSection key={c} title={className(c)}>
            <ul>
              {group.map((s) => (
                <li key={s.code} className="rule-row flex gap-4 py-2">
                  <span className="w-12 shrink-0 font-mono text-sm" dir="ltr">
                    {s.code}
                  </span>
                  <span className="flex min-w-0 flex-col">
                    <span className="t-body font-medium" dir="ltr">
                      {s.name}
                    </span>
                    <span className="t-body text-site-text-muted">{s.meaning}</span>
                  </span>
                </li>
              ))}
            </ul>
          </ToolSection>
        );
      })}
    </ToolFrame>
  );
}
