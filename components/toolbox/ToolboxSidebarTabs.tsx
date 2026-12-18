import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { SidebarLocal } from '@/components/shell/sidebar-slot';
import { toolCopy } from '@/components/toolbox/tool-copy';
import { usePinnedTools } from '@/components/toolbox/use-pinned-tools';
import { TOOLS } from '@/lib/toolbox/catalog';

/**
 * The visitor's pinned tools, under "Toolbox" in the site's sidebar while a Toolbox page is open (owner, 2026-12-18:
 * "similar to when the explore page is opened how it shows tabs, show tabs of pinned tools when the toolbox is opened").
 * Portalled into the place's slot (`SidebarLocal`, components/shell/sidebar-slot.tsx), so it shows only while the
 * Toolbox is one of the viewer's sidebar places (Settings → Layout). The tool on screen is marked.
 *
 * The pins are kept on the device (`use-pinned-tools`), so the list arrives after hydration; with none pinned it is not
 * drawn. It is a copy of the hub's Pinned group, never the only way to a tool.
 */
export function ToolboxSidebarTabs({ current }: { current?: string }) {
  const { t } = useTranslation('toolbox');
  const { pins } = usePinnedTools();
  const tools = pins.flatMap((slug) => TOOLS.filter((tool) => tool.slug === slug));
  if (tools.length === 0) return null;
  return (
    <SidebarLocal section="tools">
      <ul className="site-sidebar__sub" aria-label={t('hub-pinned', { defaultValue: 'Pinned' })}>
        {tools.map((tool) => {
          const copy = toolCopy(t, tool.slug);
          const Icon = copy.icon;
          // A plain string: the router's own types take a known path or any string, not a `/tools/${string}` template.
          const href: string = `/tools/${tool.slug}`;
          return (
            <li key={tool.slug}>
              <Link
                to={href}
                className="site-sidebar__sub-link"
                aria-current={tool.slug === current ? 'page' : undefined}
              >
                <Icon aria-hidden />
                <span>{copy.name}</span>
              </Link>
            </li>
          );
        })}
      </ul>
    </SidebarLocal>
  );
}
