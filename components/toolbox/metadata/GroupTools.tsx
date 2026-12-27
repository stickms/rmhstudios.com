import { lazy, Suspense, useRef, useState } from 'react';
import { ArrowDownAZ, ArrowDownUp, Combine, FileInput, FileOutput, ListMinus, ListMusic, ListOrdered, MapPinOff, RotateCcw, Scissors, ShieldOff, Wrench, type LucideIcon } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { AnchoredMenu } from '@/components/ui/anchored-menu';
import { Button } from '@/components/ui/button';
import { MenuItem, MenuLabel, MenuSeparator } from '@/components/ui/menu';
import { LAYOUTS } from '@/lib/toolbox/metadata/fields';
import type { SortBy } from '@/lib/toolbox/metadata/batch';
import * as S from '@/lib/toolbox/metadata/session';
import { fieldLabel } from './copy';
import type { Tool } from './ToolDialogs';
import { useGroupTitle } from './group-title';
import { newId, type Metadata } from './use-metadata';

const ToolDialog = lazy(() => import('./ToolDialogs').then((m) => ({ default: m.ToolDialog })));

/** What can be done to a whole list, or to what is selected in it: sorting, tools that write many tags, and taking apart. */
export function GroupTools({
  group,
  title,
  targets,
  selected,
  m,
  onSplit,
}: {
  group: S.Group;
  title: string;
  /** The files a tool acts on. */
  targets: readonly string[];
  selected: readonly string[];
  m: Metadata;
  onSplit: () => void;
}) {
  const { t } = useTranslation('toolbox');
  const trigger = useRef<HTMLButtonElement>(null);
  const [open, setOpen] = useState(false);
  const [tool, setTool] = useState<Tool | null>(null);
  const layout = LAYOUTS[group.family];
  const several = group.files.length > 1;
  const supported = S.supportedBy(m.files, targets);
  const strippable = targets.some((id) => m.files.get(id)?.format.strip);
  const others = m.doc.groups.filter((g) => g !== group && g.family === group.family);

  const row = (icon: LucideIcon, label: string, act: () => void, danger = false) => (
    <MenuItem
      icon={icon}
      tone={danger ? 'danger' : 'default'}
      onSelect={() => {
        setOpen(false);
        act();
      }}
    >
      {label}
    </MenuItem>
  );
  const sort = (icon: LucideIcon, by: SortBy, label: string) => row(icon, label, () => m.sort(group.id, by));

  return (
    <>
      <Button ref={trigger} aria-haspopup="menu" aria-expanded={open} onClick={() => setOpen((now) => !now)}>
        <Wrench aria-hidden />
        {t('md-tools', { defaultValue: 'Tools' })}
      </Button>
      <AnchoredMenu open={open} onClose={() => setOpen(false)} anchorRef={trigger} label={t('md-tools', { defaultValue: 'Tools' })} className="w-64">
        {several && (
          <>
            <MenuLabel>{t('md-sort', { defaultValue: 'Sort by' })}</MenuLabel>
            {layout.order && sort(ListOrdered, 'number', fieldLabel(t, layout.order, group.family))}
            {sort(ArrowDownUp, 'name', t('md-file-name', { defaultValue: 'File name' }))}
            {sort(ArrowDownAZ, 'title', t('md-f-title', { defaultValue: 'Title' }))}
            <MenuSeparator />
            {row(ListMusic, t('md-tool-titles', { defaultValue: 'Paste a list of titles' }), () => setTool('titles'))}
          </>
        )}
        {row(FileInput, t('md-tool-from-names', { defaultValue: 'Fill in from file names' }), () => setTool('from-names'))}
        {row(FileOutput, t('md-tool-to-names', { defaultValue: 'Rename the files' }), () => setTool('to-names'))}
        {row(Wrench, t('md-tool-text', { defaultValue: 'Edit text in many fields' }), () => setTool('text'))}
        <MenuSeparator />
        {supported.has('gps') &&
          row(MapPinOff, t('md-tool-no-place', { defaultValue: 'Remove the location' }), () => m.apply((d, all) => S.setFields(d, all, targets, { gps: '', altitude: '' })))}
        {strippable && row(ShieldOff, t('md-tool-strip', { defaultValue: 'Remove all metadata' }), () => m.apply((d, all) => S.stripFiles(d, all, targets)))}
        {row(RotateCcw, t('md-tool-reset', { defaultValue: 'Undo all changes here' }), () => m.apply((d, all) => S.resetFiles(d, all, targets)))}
        <MenuSeparator />
        {selected.length > 0 && selected.length < group.files.length &&
          row(Scissors, t('md-split', { defaultValue: 'Move selected to a new group' }), () => {
            m.apply((d, all) => S.splitOff(d, all, group.id, new Set(selected), newId()));
            onSplit();
          })}
        {others.slice(0, 5).map((g) => (
          <MergeItem key={g.id} group={g} m={m} onMerge={() => {
            setOpen(false);
            m.apply((d, all) => S.mergeInto(d, all, group.id, g.id));
          }} />
        ))}
        {row(ListMinus, t('md-take-off', { defaultValue: 'Take off the list' }), () => m.apply((d, all) => S.removeFiles(d, all, new Set(targets))))}
      </AnchoredMenu>
      {tool && (
        <Suspense>
          <ToolDialog tool={tool} group={group} title={title} targets={targets} m={m} onClose={() => setTool(null)} />
        </Suspense>
      )}
    </>
  );
}

function MergeItem({ group, m, onMerge }: { group: S.Group; m: Metadata; onMerge: () => void }) {
  const { t } = useTranslation('toolbox');
  const name = useGroupTitle(m, group);
  return (
    <MenuItem icon={Combine} onSelect={onMerge}>
      {t('md-merge', { defaultValue: 'Add to {{name}}', name })}
    </MenuItem>
  );
}
