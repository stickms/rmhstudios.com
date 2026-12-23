import { useMemo, useState } from 'react';
import { Pin, PinOff } from 'lucide-react';
import { HubLinkRow } from '@/components/feed/HubLinkRow';
import { Cells, Section } from '@/components/ui/rules';
import { useTranslation } from 'react-i18next';
import { PageLayout } from '@/components/feed/PageLayout';
import { IconButton } from '@/components/ui/icon-button';
import { SearchField } from '@/components/ui/search-field';
import { categoryLabel, toolCopy } from '@/components/toolbox/tool-copy';
import { usePinnedTools } from '@/components/toolbox/use-pinned-tools';
import { TOOL_CATEGORIES, TOOLS, matchesToolQuery, type ToolEntry } from '@/lib/toolbox/catalog';
import { ToolboxSidebarTabs } from '@/components/toolbox/ToolboxSidebarTabs';

/**
 * `/tools` — the Toolbox hub. Every tool as a row on a rule, grouped by category,
 * with a filter that matches the translated name, the description and the
 * catalog's keywords. The list is plain links, so it works with scripting off; the
 * filter only narrows it.
 *
 * A visitor can pin the tools they use most: each row has a pin button, and the
 * pinned tools are listed first, in the order they were pinned (kept on the device,
 * `use-pinned-tools`), and listed under "Toolbox" in the sidebar too
 * (`ToolboxSidebarTabs`). The Toolbox itself is added to the sidebar in
 * Settings → Layout, not from this page (owner, 2026-12-18).
 *
 * A tile's pin sits inside the tile, at its end, and the tile's hover fill covers
 * both, so the fill never stops short of the pin (owner, 2026-12-18).
 */
export function ToolboxHub() {
  const { t } = useTranslation('toolbox');
  const [query, setQuery] = useState('');
  const { pins, toggle } = usePinnedTools();

  const groups = useMemo(() => {
    const visible = (tool: ToolEntry) => {
      const copy = toolCopy(t, tool.slug);
      return matchesToolQuery([copy.name, copy.description, ...tool.keywords].join(' '), query);
    };
    const pinned = pins
      .map((slug) => TOOLS.find((tool) => tool.slug === slug))
      .filter((tool): tool is ToolEntry => Boolean(tool) && visible(tool!));
    const byCategory = TOOL_CATEGORIES.map((category) => ({
      key: category as string,
      title: categoryLabel(t, category),
      tools: TOOLS.filter((tool) => tool.category === category && visible(tool)),
    }));
    return [
      { key: 'pinned', title: t('hub-pinned', { defaultValue: 'Pinned' }), tools: pinned },
      ...byCategory,
    ].filter((group) => group.tools.length > 0);
  }, [t, query, pins]);

  return (
    <PageLayout
      title={t('hub-title', { defaultValue: 'Toolbox' })}
      description={t('hub-description-exceptions', {
        defaultValue:
          'Small, private utilities that run on your device. Two of them use the server, the media downloader and an AI helper you start yourself, and each says what it sends.',
      })}
    >
      <ToolboxSidebarTabs />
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
            <Section key={group.key} title={group.title} className="mt-0">
              <Cells columns={2} className="mt-3">
                {group.tools.map((tool) => {
                  const copy = toolCopy(t, tool.slug);
                  const isPinned = pins.includes(tool.slug);
                  return (
                    <li
                      key={tool.slug}
                      className="flex items-start [@media(hover:hover)]:[&:hover>.hub-link-row]:before:bg-site-bg-subtle"
                    >
                      <HubLinkRow
                        href={`/tools/${tool.slug}`}
                        icon={copy.icon}
                        title={copy.name}
                        description={copy.description}
                        className="pe-10"
                      />
                      <IconButton
                        icon={isPinned ? PinOff : Pin}
                        size="icon-sm"
                        variant="ghost"
                        className="absolute end-[calc(var(--rule-inset)+0.25rem)] top-5 text-site-text-muted"
                        aria-pressed={isPinned}
                        onClick={() => toggle(tool.slug)}
                        label={
                          isPinned
                            ? t('hub-unpin-tool', { defaultValue: 'Unpin {{name}}', name: copy.name })
                            : t('hub-pin-tool', { defaultValue: 'Pin {{name}} to the top', name: copy.name })
                        }
                      />
                    </li>
                  );
                })}
              </Cells>
            </Section>
          ))
        )}
      </div>
    </PageLayout>
  );
}
