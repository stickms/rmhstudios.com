import { memo, useRef, useState, type KeyboardEvent } from 'react';
import { Reorder, useDragControls } from 'framer-motion';
import { ArrowDown, ArrowUp, Check, ChevronDown, ChevronUp, Disc3, GripVertical, ListMinus, MoreHorizontal, PencilLine, RotateCcw, Undo2 } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { AnchoredMenu } from '@/components/ui/anchored-menu';
import { Button } from '@/components/ui/button';
import { Checkbox } from '@/components/ui/checkbox';
import { IconButton } from '@/components/ui/icon-button';
import { Input } from '@/components/ui/input';
import { MenuItem, MenuSeparator } from '@/components/ui/menu';
import { transition } from '@/lib/motion';
import { LAYOUTS } from '@/lib/toolbox/metadata/fields';
import * as S from '@/lib/toolbox/metadata/session';
import type { FieldId } from '@/lib/toolbox/metadata/types';
import { fieldLabel } from './copy';
import { Thumb } from './CoverBox';
import { FileDetails } from './FileDetails';
import type { OpenFile } from './save';
import type { Editing } from './use-metadata';

/** What a row can ask of its list. */
export interface RowActions {
  select: (id: string, on: boolean, range: boolean) => void;
  toggle: (id: string) => void;
  /** The pointer took hold of a row. */
  grab: (id: string) => void;
  move: (id: string, to: number) => void;
  startDisc: (id: string) => void;
  joinDisc: (id: string) => void;
}

export const FileRow = memo(function FileRow({
  file,
  draft,
  index,
  count,
  numbered,
  selected,
  open,
  changed,
  saved,
  showThumb,
  startsDisc,
  m,
  actions,
}: {
  file: OpenFile;
  draft: S.Draft;
  index: number;
  count: number;
  /** The number follows the order, and is not typed. */
  numbered: boolean;
  selected: boolean;
  open: boolean;
  changed: boolean;
  saved: boolean;
  showThumb: boolean;
  /** First on its disc, with a disc before it. */
  startsDisc: boolean;
  m: Editing;
  actions: RowActions;
}) {
  const { t } = useTranslation('toolbox');
  const controls = useDragControls();
  const trigger = useRef<HTMLButtonElement>(null);
  const [menu, setMenu] = useState(false);
  const { id, family } = file;
  const layout = LAYOUTS[family];
  const fields = draft.tags.fields;
  const name = fields.title || file.name;
  const stem = file.name.replace(/\.[^.]{1,8}$/, '');
  const set = (field: FieldId, value: string) => m.apply((d, all) => S.setFields(d, all, [id], { [field]: value }), `${id}:${field}`);
  const pick = (act: () => void) => () => {
    setMenu(false);
    act();
  };
  const onGripKey = (e: KeyboardEvent) => {
    const step = e.key === 'ArrowUp' ? -1 : e.key === 'ArrowDown' ? 1 : 0;
    if (!step) return;
    e.preventDefault();
    actions.move(id, index + step);
  };
  const state = changed ? (saved ? t('md-saved', { defaultValue: 'Saved' }) : t('md-edited', { defaultValue: 'Edited' })) : null;

  return (
    <Reorder.Item value={id} as="li" dragListener={false} dragControls={controls} transition={transition} className="rule-row flex flex-col has-[[data-gesture]:active]:bg-site-bg">
      <div className="flex flex-wrap items-center gap-x-2 gap-y-1 py-2">
        <span className="flex min-w-0 flex-1 basis-60 items-center gap-2">
          <span className="flex size-6 items-center justify-center pointer-coarse:min-h-11">
            <Checkbox
              checked={selected}
              aria-label={t('md-select', { defaultValue: 'Select {{name}}', name })}
              onChange={() => undefined}
              onClick={(e) => actions.select(id, !selected, e.shiftKey)}
            />
          </span>
          {layout.order && (
            <Button
              variant="ghost"
              size="icon-sm"
              data-gesture=""
              className="w-6 cursor-grab touch-none text-site-text-muted active:cursor-grabbing pointer-coarse:w-8"
              aria-label={t('md-grip', { defaultValue: 'Move {{name}}. Arrow keys move it up and down.', name })}
              onPointerDown={(e) => {
                actions.grab(id);
                controls.start(e);
              }}
              onKeyDown={onGripKey}
            >
              <GripVertical aria-hidden />
            </Button>
          )}
          {layout.order &&
            (numbered ? (
              <span className="w-8 shrink-0 text-center font-mono text-sm tabular-nums">{fields[layout.order] ?? ''}</span>
            ) : (
              <Input
                aria-label={fieldLabel(t, layout.order, family)}
                placeholder="–"
                value={fields[layout.order] ?? ''}
                inputMode="numeric"
                dir="ltr"
                autoComplete="off"
                className="w-12 shrink-0 px-1 text-center font-mono"
                onChange={(e) => set(layout.order!, e.target.value)}
              />
            ))}
          {showThumb && <Thumb picture={S.coverOf(draft.tags.pictures) ?? file.preview} blob={family === 'image' ? file.blob : undefined} />}
          <Input
            aria-label={fieldLabel(t, 'title', family)}
            placeholder={stem}
            value={fields.title ?? ''}
            dir="auto"
            autoComplete="off"
            className="min-w-0 flex-1"
            onChange={(e) => set('title', e.target.value)}
          />
        </span>
        <span className="flex min-w-0 flex-1 basis-52 items-center gap-1 max-sm:ps-8">
          {layout.row.includes('artist') && (
            <Input
              aria-label={fieldLabel(t, 'artist', family)}
              placeholder={fields.albumArtist || fieldLabel(t, 'artist', family)}
              value={fields.artist ?? ''}
              dir="auto"
              autoComplete="off"
              className="min-w-0 flex-1"
              onChange={(e) => set('artist', e.target.value)}
            />
          )}
          {!layout.row.includes('artist') && (
            <span className="t-meta min-w-0 flex-1 truncate" dir="auto">
              {file.name}
            </span>
          )}
          <span className="flex w-4 shrink-0 justify-center text-site-text-muted" title={state ?? undefined}>
            {state && (
              <>
                {saved ? <Check className="size-4" aria-hidden /> : <PencilLine className="size-4" aria-hidden />}
                <span className="sr-only">{state}</span>
              </>
            )}
          </span>
          <IconButton
            icon={open ? ChevronUp : ChevronDown}
            aria-expanded={open}
            label={open ? t('md-close', { defaultValue: 'Close {{name}}', name }) : t('md-open', { defaultValue: 'All fields of {{name}}', name })}
            onClick={() => actions.toggle(id)}
          />
          <Button
            ref={trigger}
            variant="ghost"
            size="icon-sm"
            aria-haspopup="menu"
            aria-expanded={menu}
            aria-label={t('md-row-menu', { defaultValue: 'Actions for {{name}}', name })}
            onClick={() => setMenu((now) => !now)}
          >
            <MoreHorizontal aria-hidden />
          </Button>
        </span>
        {draft.name && (
          <span className="t-meta basis-full ps-8" dir="auto">
            {t('md-renamed', { defaultValue: 'Will be named {{name}}', name: draft.name })}
          </span>
        )}
      </div>
      <AnchoredMenu open={menu} onClose={() => setMenu(false)} anchorRef={trigger} label={t('md-row-menu', { defaultValue: 'Actions for {{name}}', name })} className="w-60">
        {layout.order && (
          <>
            <MenuItem icon={ArrowUp} disabled={index === 0} onSelect={pick(() => actions.move(id, index - 1))}>
              {t('md-move-up', { defaultValue: 'Move up' })}
            </MenuItem>
            <MenuItem icon={ArrowDown} disabled={index === count - 1} onSelect={pick(() => actions.move(id, index + 1))}>
              {t('md-move-down', { defaultValue: 'Move down' })}
            </MenuItem>
          </>
        )}
        {layout.part && index > 0 && !startsDisc && (
          <MenuItem icon={Disc3} onSelect={pick(() => actions.startDisc(id))}>
            {t('md-disc-start', { defaultValue: 'Start a new disc here' })}
          </MenuItem>
        )}
        {startsDisc && (
          <MenuItem icon={Undo2} onSelect={pick(() => actions.joinDisc(id))}>
            {t('md-disc-join', { defaultValue: 'Join the disc above' })}
          </MenuItem>
        )}
        {layout.order && <MenuSeparator />}
        <MenuItem icon={RotateCcw} disabled={!changed} onSelect={pick(() => m.apply((d, all) => S.resetFiles(d, all, [id])))}>
          {t('md-reset', { defaultValue: 'Undo all changes to it' })}
        </MenuItem>
        <MenuItem icon={ListMinus} onSelect={pick(() => m.apply((d, all) => S.removeFiles(d, all, new Set([id]))))}>
          {t('md-take-off', { defaultValue: 'Take off the list' })}
        </MenuItem>
      </AnchoredMenu>
      {open && (
        <div className="border-s-2 border-site-border pt-1 pb-6 ps-4">
          <FileDetails file={file} draft={draft} m={m} />
        </div>
      )}
    </Reorder.Item>
  );
});
