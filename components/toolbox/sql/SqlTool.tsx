import { useMemo, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Tabs } from '@/components/ui/tabs';
import { AreaField, LabeledSelect } from '@/components/toolbox/fields';
import { FieldError, ToolFrame } from '@/components/toolbox/ToolFrame';
import { SQL_DIALECTS, formatSql, minifySql, type KeywordCase, type SqlDialect } from '@/lib/toolbox/sql';

type Mode = 'format' | 'minify';

export function SqlTool() {
  const { t } = useTranslation('toolbox');
  const [mode, setMode] = useState<Mode>('format');
  const [dialect, setDialect] = useState<SqlDialect>('sql');
  const [keywordCase, setKeywordCase] = useState<KeywordCase>('upper');
  const [indent, setIndent] = useState('2');
  const [text, setText] = useState("select u.id, u.name, count(o.id) as orders from users u left join orders o on o.user_id = u.id where u.active = true group by u.id, u.name having count(o.id) > 2 order by orders desc limit 10;");

  const dialectName = (d: SqlDialect): string => {
    switch (d) {
      case 'sql':
        return t('sql-dialect-sql', { defaultValue: 'Standard SQL' });
      case 'postgresql':
        return 'PostgreSQL';
      case 'mysql':
        return 'MySQL';
      case 'mariadb':
        return 'MariaDB';
      case 'sqlite':
        return 'SQLite';
      case 'transactsql':
        return 'SQL Server (T-SQL)';
      case 'bigquery':
        return 'BigQuery';
    }
  };

  const result = useMemo(
    () => (mode === 'format' ? formatSql(text, dialect, keywordCase, Number(indent)) : ({ ok: true, text: minifySql(text) } as const)),
    [mode, text, dialect, keywordCase, indent],
  );

  return (
    <ToolFrame slug="sql">
      <Tabs
        value={mode}
        onChange={(id) => setMode(id as Mode)}
        aria-label={t('sql-mode', { defaultValue: 'Mode' })}
        tabs={[
          { id: 'format', label: t('sql-format', { defaultValue: 'Format' }) },
          { id: 'minify', label: t('sql-minify', { defaultValue: 'Minify' }) },
        ]}
      />
      {mode === 'format' && (
        <div className="grid gap-4 sm:grid-cols-3">
          <LabeledSelect label={t('sql-dialect', { defaultValue: 'Dialect' })} value={dialect} onChange={setDialect} options={SQL_DIALECTS.map((d) => ({ value: d, label: dialectName(d) }))} />
          <LabeledSelect
            label={t('sql-case', { defaultValue: 'Keywords' })}
            value={keywordCase}
            onChange={setKeywordCase}
            options={[
              { value: 'upper', label: t('sql-case-upper', { defaultValue: 'UPPERCASE' }) },
              { value: 'lower', label: t('sql-case-lower', { defaultValue: 'lowercase' }) },
              { value: 'preserve', label: t('sql-case-keep', { defaultValue: 'As written' }) },
            ]}
          />
          <LabeledSelect
            label={t('sql-indent', { defaultValue: 'Indent' })}
            value={indent}
            onChange={setIndent}
            options={[
              { value: '2', label: t('sql-indent-2', { defaultValue: '2 spaces' }) },
              { value: '4', label: t('sql-indent-4', { defaultValue: '4 spaces' }) },
            ]}
          />
        </div>
      )}
      <AreaField label={t('sql-input', { defaultValue: 'SQL' })} value={text} onChange={setText} rows={8} invalid={!result.ok} />
      {!result.ok && <FieldError>{result.message}</FieldError>}
      {result.ok && <AreaField label={mode === 'format' ? t('sql-formatted', { defaultValue: 'Formatted' }) : t('sql-minified', { defaultValue: 'Minified' })} value={result.text} readOnly rows={10} />}
    </ToolFrame>
  );
}
