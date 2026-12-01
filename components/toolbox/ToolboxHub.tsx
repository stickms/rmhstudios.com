import { useMemo, useState } from 'react';
import { HubLinkRow } from '@/components/feed/HubLinkRow';
import { Cells, Section } from '@/components/ui/rules';
import { useTranslation } from 'react-i18next';
import { PageLayout } from '@/components/feed/PageLayout';
import { SearchField } from '@/components/ui/search-field';
import { categoryLabel, toolCopy } from '@/components/toolbox/tool-copy';
import { TOOL_CATEGORIES, TOOLS, matchesToolQuery } from '@/lib/toolbox/catalog';

/**
 * `/tools` — the Toolbox hub. Every tool as a row on a rule, grouped by category,
 * with a filter that matches the translated name, the description and the
 * catalog's keywords. The list is plain links, so it works with scripting off; the
 * filter only narrows it.
 */
export function ToolboxHub() {
  const { t } = useTranslation('toolbox');
  const [query, setQuery] = useState('');

  const groups = useMemo(() => {
    return TOOL_CATEGORIES.map((category) => ({
      category,
      tools: TOOLS.filter((tool) => tool.category === category)
        .map((tool) => ({ tool, copy: toolCopy(t, tool.slug) }))
        .filter(({ tool, copy }) => matchesToolQuery([copy.name, copy.description, ...tool.keywords].join(' '), query)),
    })).filter((group) => group.tools.length > 0);
  }, [t, query]);

  return (
    <PageLayout
      title={t('hub-title', { defaultValue: 'Toolbox' })}
      description={t('hub-description-ai', {
        defaultValue:
          'Small, private utilities. Everything runs on your device. The one exception is an AI helper you start yourself, and it says what it sends.',
      })}
    >
      <div className="flex flex-col gap-6 pt-4 pb-12">
        <SearchField
          value={query}
          onValueChange={setQuery}
          placeholder={t('hub-filter-placeholder', { defaultValue: 'Filter tools' })}
          aria-label={t('hub-filter-label', { defaultValue: 'Filter tools' })}
        />
        {groups.length === 0 ? (
          <p className="t-body text-site-text-muted" role="status">
            {t('hub-empty', { defaultValue: 'No tool matches that filter.' })}
          </p>
        ) : (
          groups.map((group) => (
            <Section key={group.category} title={categoryLabel(t, group.category)} className="mt-0">
              <Cells columns={2} className="mt-3">
                {group.tools.map(({ tool, copy }) => (
                  <li key={tool.slug} className="flex">
                    <HubLinkRow
                      href={`/tools/${tool.slug}`}
                      icon={copy.icon}
                      title={copy.name}
                      description={copy.description}
                    />
                  </li>
                ))}
              </Cells>
            </Section>
          ))
        )}
      </div>
    </PageLayout>
  );
}
