import { Fragment, useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { Reorder } from 'framer-motion';
import { ChevronDown, ChevronUp } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { Button } from '@/components/ui/button';
import { Checkbox } from '@/components/ui/checkbox';
import { NumberField } from '@/components/toolbox/fields';
import { ToolSwitch } from '@/components/toolbox/ToolFrame';
import { familyFields, LAYOUTS } from '@/lib/toolbox/metadata/fields';
import * as S from '@/lib/toolbox/metadata/session';
import type { FieldId } from '@/lib/toolbox/metadata/types';
import { countLabel } from './copy';
import { CoverBox } from './CoverBox';
import { FieldControl } from './FieldControl';
import { FileDetails } from './FileDetails';
import { FileRow, type RowActions } from './FileRow';
import { useGroupTitle } from './group-title';
import { GroupTools } from './GroupTools';
import { useCoverEdits } from './use-cover';
import { isCoverName } from './cover-image';
import type { Metadata } from './use-metadata';

/**
 * An album, a season, or simply the pictures: what its files share on top, where one edit reaches all of them, and a
 * row for each file below. A single file has no list, only its own fields.
 */
export function FileGroup({ group, m }: { group: S.Group; m: Metadata }) {
  const { t } = useTranslation('toolbox');
  const title = useGroupTitle(m, group);
  const layout = LAYOUTS[group.family];
  const [picked, setPicked] = useState<ReadonlySet<string>>(new Set());
  const [open, setOpen] = useState<ReadonlySet<string>>(new Set());
  const [more, setMore] = useState(false);
  const anchor = useRef<string | null>(null);
  /** The row being dragged. */
  const held = useRef<string | null>(null);
  const { doc, files, apply } = m;

  // What the row callbacks read, so they stay the same functions and rows that did not change do not draw again.
  const now = useRef({ group, doc });
  useEffect(() => {
    now.current = { group, doc };
  }, [group, doc]);

  const selected = useMemo(() => group.files.filter((id) => picked.has(id)), [group.files, picked]);
  const targets = selected.length ? selected : group.files;
  const supported = useMemo(() => S.supportedBy(files, targets), [files, targets]);
  const cover = useCoverEdits(m.editing, targets);
  const covers = useMemo(() => S.sharedCovers(doc, targets), [doc, targets]);
  const parts = useMemo(() => S.partsOf(doc, group), [doc, group]);
  const discs = new Set(parts).size > 1;
  const groupId = group.id;

  const setShared = useCallback((field: FieldId, value: string) => apply((d, all) => S.setFields(d, all, targets, { [field]: value }), `${groupId}:${targets.length}:${field}`), [apply, groupId, targets]);

  /** Moving a file means its place is its number, so numbering comes on with the first move. */
  const move = useCallback(
    (id: string, to: number, key: string | null = null) =>
      apply((d, all) => {
        const g = d.groups.find((x) => x.id === groupId);
        const on = g && !g.numbering ? S.setNumbering(d, all, groupId, S.suggestNumbering(d, g)) : d;
        const moved = S.moveFile(on, all, groupId, id, to);
        return moved === on ? d : moved;
      }, key),
    [apply, groupId],
  );
  const actions = useMemo<RowActions>(() => {
    const disc = (id: string, change: typeof S.startDisc) =>
      apply((d, all) => {
        const g = d.groups.find((x) => x.id === groupId);
        return g ? change(d, all, g, g.files.indexOf(id)) : d;
      });
    return {
      grab: (id) => {
        held.current = id;
      },
      move,
      toggle: (id) => setOpen((s) => toggled(s, id)),
      startDisc: (id) => disc(id, S.startDisc),
      joinDisc: (id) => disc(id, S.joinDisc),
      select: (id, on, range) => {
        const list = now.current.group.files;
        const from = range && anchor.current ? list.indexOf(anchor.current) : -1;
        const to = list.indexOf(id);
        const some = from >= 0 ? list.slice(Math.min(from, to), Math.max(from, to) + 1) : [id];
        anchor.current = id;
        setPicked((s) => {
          const next = new Set(s);
          for (const x of some) {
            if (on) next.add(x);
            else next.delete(x);
          }
          return next;
        });
      },
    };
  }, [apply, groupId, move]);

  const onReorder = (next: string[]) => {
    const id = held.current;
    if (id) move(id, next.indexOf(id), `${groupId}:drag:${id}`);
  };

  const single = group.files.length === 1;
  const only = files.get(group.files[0]!);
  const lists = familyFields(group.family, supported);
  const perFile = new Set<FieldId>([...layout.row, ...(layout.order ? [layout.order] : []), ...(layout.total ? [layout.total] : [])]);
  const rest = [...lists.main, ...lists.more].filter((f) => !layout.shared.includes(f) && !perFile.has(f));
  const shared = (field: FieldId) => {
    const { value, mixed } = S.sharedValue(doc, files, targets, field);
    return <FieldControl key={field} field={field} family={group.family} value={value} mixed={mixed} onChange={setShared} />;
  };
  const offer = covers.without > 0 && targets.length === group.files.length ? [...m.offers].find(([folder]) => group.files.every((id) => S.albumFolder(files.get(id)?.folder ?? '') === S.albumFolder(folder)))?.[1] : undefined;
  const hasCover = group.family === 'audio' || group.family === 'video';
  const holdsPictures = group.files.some((id) => files.get(id)?.format.pictures !== 'none');
  const showThumbs = group.family === 'audio' ? covers.covers.length > 1 : group.family !== 'document' && (group.family !== 'video' || covers.covers.length > 0);
  const numbering = group.numbering;
  const setNumbering = (next: S.Group['numbering']) => apply((d, all) => S.setNumbering(d, all, groupId, next), `${groupId}:numbering`);

  return (
    <section className="rule-section mt-0 flex flex-col gap-3">
      <div className="flex min-h-9 items-center justify-between gap-3">
        <div className="min-w-0">
          <h2 className="t-heading truncate" dir="auto">
            {title}
          </h2>
          {!single && <p className="t-meta">{countLabel(t, group.family, group.files.length)}</p>}
        </div>
        <GroupTools group={group} title={title} targets={targets} selected={selected} m={m} onSplit={() => setPicked(new Set())} />
      </div>
      {single && only ? (
        <FileDetails file={only} draft={doc.drafts[only.id]!} m={m.editing} />
      ) : (
        <>
          <div className="flex min-h-9 flex-wrap items-center gap-x-4">
            <p className="t-body text-site-text-muted" aria-live="polite">
              {selected.length
                ? t('md-applies-some', { count: selected.length, defaultValue_one: 'Changes here go to the {{count}} selected', defaultValue_other: 'Changes here go to the {{count}} selected' })
                : t('md-applies-all', { count: group.files.length, defaultValue_one: 'Changes here go to {{count}} file', defaultValue_other: 'Changes here go to all {{count}}' })}
            </p>
            {selected.length > 0 && (
              <Button variant="ghost" onClick={() => setPicked(new Set())}>
                {t('md-clear-selection', { defaultValue: 'Clear selection' })}
              </Button>
            )}
          </div>
          <div className="flex flex-col gap-4 sm:flex-row">
            {hasCover && holdsPictures && (
              <CoverBox covers={covers.covers} without={covers.without} count={targets.length} onFile={cover.set} onRemove={cover.remove} onSquare={cover.square} />
            )}
            <div className="flex min-w-0 flex-1 flex-col gap-3">
              <div className="grid grid-cols-2 gap-3">
                {layout.shared.filter((f) => supported.has(f)).map(shared)}
                {more && rest.map(shared)}
              </div>
              {offer && isCoverName(offer.name) && (
                <div className="flex flex-wrap items-center gap-x-4 gap-y-1">
                  <p className="t-body">{t('md-cover-offer', { defaultValue: '{{name}} is in the same folder.', name: offer.name })}</p>
                  <Button variant="ghost" onClick={() => cover.set(offer)}>
                    {t('md-cover-offer-use', { defaultValue: 'Use as cover' })}
                  </Button>
                </div>
              )}
              <div>
                <Button variant="ghost" aria-expanded={more} onClick={() => setMore((x) => !x)}>
                  {more ? <ChevronUp aria-hidden /> : <ChevronDown aria-hidden />}
                  {more ? t('md-less', { defaultValue: 'Fewer fields' }) : t('md-more', { defaultValue: 'More fields' })}
                </Button>
              </div>
            </div>
          </div>

          {layout.order && (
            <div className="flex flex-col gap-3 pt-2">
              <ToolSwitch
                label={t('md-number-by-order', { defaultValue: 'Number by order' })}
                hint={numbering ? t('md-number-on', { defaultValue: 'Drag to reorder, and the numbers follow.' }) : t('md-number-off', { defaultValue: 'Numbers are typed by hand.' })}
                checked={numbering !== null}
                onCheckedChange={(on) => setNumbering(on ? S.suggestNumbering(doc, group) : null)}
              />
              {numbering && (
                <div className="flex flex-wrap items-end gap-x-6 gap-y-2">
                  <div className="w-24">
                    <NumberField
                      label={t('md-number-start', { defaultValue: 'Start at' })}
                      value={String(numbering.start)}
                      min={0}
                      step="1"
                      onChange={(v) => setNumbering({ ...numbering, start: Math.max(0, Math.floor(Number(v)) || 0) })}
                    />
                  </div>
                  {layout.total && (
                    <ToolSwitch label={t('md-number-totals', { defaultValue: 'Write the total too' })} checked={numbering.totals} onCheckedChange={(totals) => setNumbering({ ...numbering, totals })} />
                  )}
                  {discs && (
                    <ToolSwitch label={t('md-number-restart', { defaultValue: 'Start over on each disc' })} checked={numbering.restart} onCheckedChange={(restart) => setNumbering({ ...numbering, restart })} />
                  )}
                </div>
              )}
            </div>
          )}

          <div>
            {/* ui-handrolled-ok: a label around the shared Checkbox, so its words are part of the target */}
            <label className="flex min-h-11 w-fit cursor-pointer items-center gap-2">
              <span className="flex size-6 items-center justify-center">
                <Checkbox
                  checked={selected.length === group.files.length}
                  onChange={(e) => setPicked(e.target.checked ? new Set(group.files) : new Set())}
                />
              </span>
              <span className="t-meta">{t('md-select-all', { defaultValue: 'Select all' })}</span>
            </label>
            <Reorder.Group axis="y" as="ol" values={[...group.files]} onReorder={onReorder} className="flex flex-col">
              {group.files.map((id, i) => {
                const file = files.get(id);
                const draft = doc.drafts[id];
                if (!file || !draft) return null;
                const starts = i > 0 && parts[i] !== parts[i - 1];
                return (
                  <Fragment key={id}>
                    {discs && (i === 0 || starts) && (
                      <li className="t-label pt-4 pb-1">{t('md-disc-heading', { defaultValue: 'Disc {{number}}', number: parts[i] })}</li>
                    )}
                    <FileRow
                      file={file}
                      draft={draft}
                      index={i}
                      count={group.files.length}
                      numbered={numbering !== null}
                      selected={picked.has(id)}
                      open={open.has(id)}
                      changed={m.changed.has(id)}
                      saved={m.savedAs.get(id) === draft}
                      showThumb={showThumbs}
                      startsDisc={starts}
                      m={m.editing}
                      actions={actions}
                    />
                  </Fragment>
                );
              })}
            </Reorder.Group>
          </div>
        </>
      )}
    </section>
  );
}

function toggled(set: ReadonlySet<string>, id: string): Set<string> {
  const next = new Set(set);
  if (!next.delete(id)) next.add(id);
  return next;
}
