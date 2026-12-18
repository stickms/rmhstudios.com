import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { ChevronDown, ChevronUp, Eye, EyeOff, Pin, PinOff, Plus, Trash2 } from 'lucide-react';

import { IconButton } from '@/components/ui/icon-button';
import { Input } from '@/components/ui/input';
import { Select } from '@/components/ui/select';
import { SortableList } from '@/components/ui/sortable-list';
import { useLayoutStore } from '@/stores/layoutStore';
import { MAX_SIDEBAR_SEGMENTS, MAX_SIDEBAR_SEGMENT_NAME, type SidebarSegment } from '@/lib/home-widgets';
import {
  SIDEBAR_PINNABLE,
  SIDEBAR_WORD_NAV_IDS,
  isPinnablePlace,
  sidebarSegments,
  type NavLeaf,
} from '@/lib/sidebar-nav';
import { useSectionLabels } from '@/components/shell/use-section-labels';
import { currentSection } from '@/components/shell/sections';
import { Skeleton } from '@/components/ui/skeleton';
import { useArrival } from '@/components/ui/arrive';
import { useRiskSurfacesHidden } from '@/hooks/useRiskSurfacesHidden';
import { isRiskSurfacePath } from '@/lib/economy/risk-surfaces';
import { Button } from '@/components/ui/button';
import { cn } from '@/lib/utils';

/**
 * SidebarEditMode (§15) — the whole desktop sidebar, arranged by the viewer (owner, 2026-12-18: "let the segments or
 * sections be customized fully so the sidebar is entirely customizable"). The sidebar is a list of groups, a hairline
 * between each; here every group can be named, moved up or down, added and removed, and every place can be reordered
 * inside its group (G2 SortableList, so touch and keyboard reorder with the ▲/▼ buttons), moved to another group, or
 * hidden. The four section words (Feed, Inbox, Explore, Create) are places like the rest. Admin is never listed: it
 * closes the last group for an admin. Hidden places stay reachable from the globe, `/sections`, search and their URL
 * (§2.6, never strand a surface). Places that are off the sidebar until added (the Toolbox, `SIDEBAR_PINNABLE`) are
 * listed under the groups with a pin button each; once pinned they join the last group. This is the one place the
 * sidebar is arranged: pages do not carry their own pin buttons (owner, 2026-12-18).
 *
 * Backed by the cross-device layout store; `components/shell/Sidebar.tsx` reads the same `sidebarSegments()`.
 */

/** A new group's id: short and URL-safe, as `parseSidebarPref` requires. */
const newGroupId = () => `g${Date.now().toString(36).slice(-8)}`;

export function SidebarEditMode() {
  const { t } = useTranslation('feed');
  const { t: tl } = useTranslation('c-layout');
  const sectionLabels = useSectionLabels();
  const sidebar = useLayoutStore((s) => s.sidebar);
  const togglePin = useLayoutStore((s) => s.togglePin);
  const hydrated = useLayoutStore((s) => s.hydrated);
  const setSidebarSegments = useLayoutStore((s) => s.setSidebarSegments);
  const toggleHidden = useLayoutStore((s) => s.toggleHidden);
  const resetSidebar = useLayoutStore((s) => s.resetSidebar);
  // Steel M9: the saved arrangement is read on the client, so the list replaces a skeleton.
  const arrival = useArrival(hydrated);
  // A self-excluded member is not offered the coin games to arrange (W8); their saved place is kept.
  const riskHidden = useRiskSurfacesHidden();

  useEffect(() => {
    useLayoutStore.getState().hydrate();
  }, []);

  // Every group with every place in it, hidden ones too: the full model each edit starts from.
  const groups = sidebarSegments(sidebar, { includeHidden: true });
  const model: SidebarSegment[] = groups.map((g) => ({ id: g.id, name: g.name, items: g.items.map((l) => l.id) }));
  const shown = (leaf: NavLeaf) => !(riskHidden && isRiskSurfacePath(leaf.href));
  const unpinned = SIDEBAR_PINNABLE.filter((place) => !sidebar.pinned.includes(place.id));

  const nameFor = (leaf: NavLeaf) => {
    const section = SIDEBAR_WORD_NAV_IDS.has(leaf.id) ? currentSection(leaf.href) : null;
    return section ? sectionLabels[section] : t(leaf.tKey, { defaultValue: leaf.label });
  };
  const groupLabel = (i: number) =>
    model[i]?.name || tl('sidebar-group-untitled', { defaultValue: 'Group {{n}}', n: i + 1 });

  const save = (next: SidebarSegment[]) => setSidebarSegments(next);
  const moveItem = (id: string, to: number) =>
    save(
      model.map((g, i) => {
        const items = g.items.filter((x) => x !== id);
        return i === to ? { ...g, items: [...items, id] } : { ...g, items };
      }),
    );
  const moveGroup = (from: number, by: -1 | 1) => {
    const to = from + by;
    if (to < 0 || to >= model.length) return;
    const next = model.slice();
    [next[from], next[to]] = [next[to]!, next[from]!];
    save(next);
  };
  const removeGroup = (at: number) => {
    if (model.length <= 1) return;
    // Its places join the group before it (the one after, for the first), so removing a group hides nothing.
    const into = at === 0 ? 1 : at - 1;
    const next = model.map((g, i) => (i === into ? { ...g, items: [...g.items, ...model[at]!.items] } : g));
    next.splice(at, 1);
    save(next);
  };
  const renameGroup = (at: number, name: string) => {
    if ((model[at]?.name ?? '') === name) return;
    save(model.map((g, i) => (i === at ? { ...g, name } : g)));
  };
  const addGroup = () => save([...model, { id: newGroupId(), name: '', items: [] }]);

  return (
    <div className="space-y-5">
      <div className="flex items-center justify-between gap-3">
        <p className="min-w-0 text-xs text-site-text-muted">
          {tl('sidebar-groups-hint', {
            defaultValue:
              'Name and order the groups, drag places within a group, move them between groups, or hide them with the eye. Hidden places stay on the globe and in search.',
          })}
        </p>
        <Button variant="ghost" size="xs" onClick={resetSidebar}>
          {tl('reset', {
            defaultValue: 'Reset to default',
          })}
        </Button>
      </div>

      {hydrated ? (
        <div className={cn('space-y-5', arrival)}>
          {groups.map((group, gi) => {
            const rows = group.items.filter(shown).map((leaf) => ({ id: leaf.id, leaf }));
            const kept = group.items.filter((leaf) => !shown(leaf)).map((leaf) => leaf.id);
            const label = groupLabel(gi);
            return (
              <section key={group.id} className="space-y-2" aria-label={label}>
                <div className="flex items-center gap-1">
                  <GroupName
                    value={group.name}
                    placeholder={tl('sidebar-group-untitled', { defaultValue: 'Group {{n}}', n: gi + 1 })}
                    label={tl('sidebar-group-name', { defaultValue: 'Name of {{group}}', group: label })}
                    onCommit={(name) => renameGroup(gi, name)}
                  />
                  <IconButton
                    icon={ChevronUp}
                    size="icon-sm"
                    variant="ghost"
                    disabled={gi === 0}
                    onClick={() => moveGroup(gi, -1)}
                    label={tl('sidebar-group-up', { defaultValue: 'Move {{group}} up', group: label })}
                  />
                  <IconButton
                    icon={ChevronDown}
                    size="icon-sm"
                    variant="ghost"
                    disabled={gi === groups.length - 1}
                    onClick={() => moveGroup(gi, 1)}
                    label={tl('sidebar-group-down', { defaultValue: 'Move {{group}} down', group: label })}
                  />
                  <IconButton
                    icon={Trash2}
                    size="icon-sm"
                    variant="ghost"
                    disabled={groups.length <= 1}
                    onClick={() => removeGroup(gi)}
                    label={tl('sidebar-group-remove', {
                      defaultValue: 'Remove {{group}} (its places move to the group beside it)',
                      group: label,
                    })}
                  />
                </div>
                {rows.length === 0 ? (
                  <p className="py-2 text-sm text-site-text-muted">
                    {tl('sidebar-group-empty', {
                      defaultValue: 'No places yet. Move one here with “Move to”.',
                    })}
                  </p>
                ) : (
                  <SortableList
                    items={rows}
                    onReorder={(next) =>
                      save(model.map((g, i) => (i === gi ? { ...g, items: [...next.map((r) => r.id), ...kept] } : g)))
                    }
                    itemLabel={(r) => nameFor(r.leaf)}
                    renderItem={(r) => {
                      const { leaf } = r;
                      const Icon = leaf.icon;
                      const name = nameFor(leaf);
                      const isHidden = sidebar.hidden.includes(leaf.id);
                      return (
                        <div className="flex items-center gap-2">
                          <Icon className="h-4 w-4 shrink-0 text-site-text-muted" aria-hidden />
                          <span
                            className={cn(
                              'min-w-0 flex-1 truncate text-sm',
                              isHidden ? 'text-site-text-muted line-through' : 'text-site-text',
                            )}
                          >
                            {name}
                          </span>
                          {groups.length > 1 && (
                            <Select
                              controlSize="sm"
                              containerClassName="w-36 shrink-0"
                              value={String(gi)}
                              aria-label={tl('sidebar-move-to', { defaultValue: 'Move {{name}} to', name })}
                              onChange={(e) => moveItem(leaf.id, Number(e.target.value))}
                            >
                              {groups.map((g, i) => (
                                <option key={g.id} value={String(i)}>
                                  {groupLabel(i)}
                                </option>
                              ))}
                            </Select>
                          )}
                          {isPinnablePlace(leaf.id) ? (
                            <IconButton
                              icon={PinOff}
                              size="icon-sm"
                              variant="ghost"
                              onClick={() => togglePin(leaf.id)}
                              label={tl('unpin', {
                                defaultValue: 'Unpin {{name}}',
                                name,
                              })}
                            />
                          ) : (
                            <IconButton
                              icon={isHidden ? EyeOff : Eye}
                              size="icon-sm"
                              variant={isHidden ? 'default' : 'ghost'}
                              aria-pressed={isHidden}
                              onClick={() => toggleHidden(leaf.id)}
                              label={
                                isHidden
                                  ? tl('unhide', {
                                      defaultValue: 'Show {{name}}',
                                      name,
                                    })
                                  : tl('hide', {
                                      defaultValue: 'Hide {{name}}',
                                      name,
                                    })
                              }
                            />
                          )}
                        </div>
                      );
                    }}
                  />
                )}
              </section>
            );
          })}
          {groups.length < MAX_SIDEBAR_SEGMENTS && (
            <Button variant="default" size="sm" onClick={addGroup}>
              <Plus aria-hidden />
              {tl('sidebar-group-add', { defaultValue: 'Add a group' })}
            </Button>
          )}
        </div>
      ) : (
        <Skeleton className="h-48 w-full" />
      )}

      {hydrated && unpinned.length > 0 ? (
        <div className="space-y-2">
          <h3 className="t-label">{tl('sidebar-add-heading', { defaultValue: 'Add to the sidebar' })}</h3>
          <ul className="space-y-1">
            {unpinned.map((place) => {
              const Icon = place.icon;
              const name = nameFor(place);
              return (
                <li key={place.id} className="flex min-h-11 items-center gap-2">
                  <Icon className="h-4 w-4 shrink-0 text-site-text-muted" aria-hidden />
                  <span className="min-w-0 flex-1 truncate text-sm text-site-text">{name}</span>
                  <Button variant="default" size="xs" onClick={() => togglePin(place.id)}>
                    <Pin aria-hidden />
                    {tl('pin', { defaultValue: 'Pin' })}
                  </Button>
                </li>
              );
            })}
          </ul>
        </div>
      ) : null}
    </div>
  );
}

/**
 * A group's name, edited in place and saved when the field is left or Enter is pressed (not per keystroke: each save
 * is a request to the account, and the API allows 30 a minute).
 */
function GroupName({
  value,
  placeholder,
  label,
  onCommit,
}: {
  value: string;
  placeholder: string;
  label: string;
  onCommit: (name: string) => void;
}) {
  const [draft, setDraft] = useState(value);
  useEffect(() => setDraft(value), [value]);
  const commit = () => onCommit(draft.replace(/\s+/g, ' ').trim());
  return (
    <Input
      value={draft}
      maxLength={MAX_SIDEBAR_SEGMENT_NAME}
      placeholder={placeholder}
      aria-label={label}
      className="h-9 min-w-0 flex-1 font-semibold"
      onChange={(e) => setDraft(e.target.value)}
      onBlur={commit}
      onKeyDown={(e) => {
        if (e.key === 'Enter') {
          e.preventDefault();
          commit();
          e.currentTarget.blur();
        }
      }}
    />
  );
}
