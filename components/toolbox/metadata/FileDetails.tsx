import { useCallback, useId, useMemo, useState } from 'react';
import { ChevronDown, ChevronUp, Download, Plus, Trash2 } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { Button } from '@/components/ui/button';
import { IconButton } from '@/components/ui/icon-button';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { Select } from '@/components/ui/select';
import { toast } from '@/lib/toast';
import { downloadBlob } from '@/lib/shared/download';
import { formatBytes } from '@/lib/toolbox/image-resize';
import { familyFields } from '@/lib/toolbox/metadata/fields';
import * as S from '@/lib/toolbox/metadata/session';
import { FRONT_COVER, type CustomTag, type FieldId, type Picture } from '@/lib/toolbox/metadata/types';
import { PasteFilesButton } from '../PasteFilesButton';
import { usePasteButton } from '../use-file-paste';
import { infoLine, pictureTypes } from './copy';
import { CoverBox, Thumb, useBlobUrl } from './CoverBox';
import { coverFrom, pictureBlob, pictureName } from './cover-image';
import { FieldControl } from './FieldControl';
import type { OpenFile } from './save';
import type { Editing } from './use-metadata';
import { useCoverEdits } from './use-cover';

/** Everything one file can hold: its cover, every field its format has a place for, other pictures and other tags. */
export function FileDetails({ file, draft, m }: { file: OpenFile; draft: S.Draft; m: Editing }) {
  const { t } = useTranslation('toolbox');
  const [more, setMore] = useState(false);
  const nameId = useId();
  const { id } = file;
  const { apply } = m;
  const ids = useMemo(() => [id], [id]);
  const lists = useMemo(() => familyFields(file.family, file.format.fields), [file]);
  const edited = useMemo(() => S.changedFields(file, draft), [file, draft]);
  const setField = useCallback((field: FieldId, value: string) => apply((d, all) => S.setFields(d, all, ids, { [field]: value }), `${id}:${field}`), [apply, id, ids]);
  const cover = useCoverEdits(m, ids);

  const { pictures, custom } = draft.tags;
  const main = S.coverOf(pictures);
  const others = pictures.filter((p) => p !== main);
  const hidden = lists.more.filter((f) => draft.tags.fields[f]).length + custom.length + others.length;
  const field = (f: FieldId) => (
    <FieldControl key={f} field={f} family={file.family} value={draft.tags.fields[f] ?? ''} edited={edited.has(f)} required={file.format.required.has(f)} onChange={setField} />
  );

  return (
    <div className="flex flex-col gap-4">
      <div className="flex flex-col gap-4 sm:flex-row">
        {file.format.pictures !== 'none' ? (
          <CoverBox covers={main ? [main] : []} without={0} count={1} onFile={cover.set} onRemove={cover.remove} onSquare={cover.square} />
        ) : file.preview ? (
          <CoverBox covers={[file.preview]} without={0} count={1} readOnly note={t('md-comic-cover', { defaultValue: 'The first page is the cover' })} />
        ) : file.family === 'image' ? (
          <Preview blob={file.blob} />
        ) : null}
        <div className="grid min-w-0 flex-1 grid-cols-2 content-start gap-3">{lists.main.map(field)}</div>
      </div>

      {more && (
        <>
          <div className="grid grid-cols-2 gap-3">{lists.more.map(field)}</div>
          {file.format.pictures === 'types' && <OtherPictures file={file} pictures={pictures} main={main} m={m} />}
          {file.format.custom && <CustomTags file={file} tags={custom} m={m} />}
        </>
      )}
      {(lists.more.length > 0 || file.format.custom) && (
        <div>
          <Button variant="ghost" aria-expanded={more} onClick={() => setMore((now) => !now)}>
            {more ? <ChevronUp aria-hidden /> : <ChevronDown aria-hidden />}
            {more
              ? t('md-less', { defaultValue: 'Fewer fields' })
              : hidden > 0
                ? t('md-more-filled', { count: hidden, defaultValue_one: 'More fields ({{count}} filled in)', defaultValue_other: 'More fields ({{count}} filled in)' })
                : t('md-more', { defaultValue: 'More fields' })}
          </Button>
        </div>
      )}

      <div className="flex flex-col gap-2">
        <Label htmlFor={nameId}>{t('md-file-name', { defaultValue: 'File name' })}</Label>
        <Input id={nameId} value={draft.name ?? file.name} spellCheck={false} autoComplete="off" dir="auto" onChange={(e) => apply((d) => S.setName(d, file, e.target.value), `${id}:name`)} />
        <p className="t-meta break-words">{infoLine(file.info, formatBytes(file.size))}</p>
        <p className="t-meta">{t('md-semicolons', { defaultValue: 'Separate several artists, genres or keywords with a semicolon.' })}</p>
      </div>
    </div>
  );
}

function Preview({ blob }: { blob: Blob }) {
  const url = useBlobUrl(blob);
  const [broken, setBroken] = useState(false);
  if (broken || !url) return null;
  return <img src={url} alt="" className="max-h-36 w-36 shrink-0 self-start rounded-site object-contain" onError={() => setBroken(true)} />;
}

/** Back covers, booklet pages and the rest, which stay with the file when its front cover changes. */
function OtherPictures({ file, pictures, main, m }: { file: OpenFile; pictures: readonly Picture[]; main: Picture | undefined; m: Editing }) {
  const { t } = useTranslation('toolbox');
  const types = pictureTypes(t);
  const headingId = useId();
  const pick = `${headingId}-file`;
  const others = pictures.filter((p) => p !== main);
  const set = (next: Picture[]) => m.apply((d) => S.setPictures(d, file.id, next));
  const add = async (blob: Blob) => {
    const p = await coverFrom(blob, { limit: m.coverLimit });
    m.apply((d) => S.setPictures(d, file.id, [...(d.drafts[file.id]?.tags.pictures ?? []), { ...p, type: 4 }]));
  };
  const take = (files: Iterable<File> | null) => {
    const chosen = [...(files ?? [])].find((f) => f.type.startsWith('image/'));
    if (chosen) add(chosen).catch(() => toast.error(t('md-cover-failed', { defaultValue: 'This browser cannot open that picture. Try a JPEG or PNG.' })));
    return Boolean(chosen);
  };
  const pasting = usePasteButton(take, 'image/*');
  return (
    <div
      role="group"
      aria-labelledby={headingId}
      className="flex flex-col gap-2"
      onPaste={(e) => {
        // The page itself takes pasted files as files to edit. Here a picture is one more for this file.
        if (take(e.clipboardData.files)) e.nativeEvent.stopPropagation();
      }}
    >
      <h3 id={headingId} className="t-label">
        {t('md-other-pictures', { defaultValue: 'Other pictures' })}
      </h3>
      {others.map((p, i) => (
        <div key={i} className="flex items-center gap-3">
          <Thumb picture={p} className="size-12" />
          <Select
            aria-label={t('md-picture-type', { defaultValue: 'What the picture shows' })}
            value={types.some((x) => x.value === String(p.type)) ? String(p.type) : '0'}
            onChange={(e) => {
              const type = Number(e.target.value);
              // Two front covers would leave it to each player which one shows.
              set(pictures.map((x) => (x === p ? { ...x, type } : type === FRONT_COVER && x.type === FRONT_COVER ? { ...x, type: 0 } : x)));
            }}
            className="min-w-0 flex-1"
          >
            {types.map((x) => (
              <option key={x.value} value={x.value}>
                {x.label}
              </option>
            ))}
          </Select>
          <IconButton icon={Download} label={t('md-cover-save', { defaultValue: 'Save the picture' })} onClick={() => downloadBlob(pictureBlob(p), pictureName(p, 'picture'))} />
          <IconButton icon={Trash2} label={t('md-picture-remove', { defaultValue: 'Remove the picture' })} onClick={() => set(pictures.filter((x) => x !== p))} />
        </div>
      ))}
      <div className="flex flex-wrap items-center gap-3">
        <Button onClick={() => document.getElementById(pick)?.click()}>
          <Plus aria-hidden />
          {t('md-picture-add', { defaultValue: 'Add a picture' })}
        </Button>
        <PasteFilesButton pasting={pasting} />
        <Input
          id={pick}
          type="file"
          accept="image/*"
          tabIndex={-1}
          aria-hidden
          className="sr-only"
          onChange={(e) => {
            take(e.target.files);
            e.target.value = '';
          }}
        />
      </div>
    </div>
  );
}

/** Tags by any name, for what the fields above have no place for. */
function CustomTags({ file, tags, m }: { file: OpenFile; tags: readonly CustomTag[]; m: Editing }) {
  const { t } = useTranslation('toolbox');
  const headingId = useId();
  const set = (next: CustomTag[], key: string | null) => m.apply((d) => S.setCustom(d, file.id, next), key);
  const change = (i: number, patch: Partial<CustomTag>, what: string) => set(tags.map((x, j) => (j === i ? { ...x, ...patch } : x)), `${file.id}:custom:${i}:${what}`);
  return (
    <div role="group" aria-labelledby={headingId} className="flex flex-col gap-2">
      <h3 id={headingId} className="t-label">
        {t('md-other-tags', { defaultValue: 'Other tags' })}
      </h3>
      {tags.map((tag, i) => (
        <div key={i} className="flex items-center gap-2">
          <Input
            aria-label={t('md-tag-name', { defaultValue: 'Tag name' })}
            placeholder={t('md-tag-name', { defaultValue: 'Tag name' })}
            value={tag.key}
            spellCheck={false}
            dir="ltr"
            className="w-2/5 font-mono"
            onChange={(e) => change(i, { key: e.target.value }, 'key')}
          />
          <Input
            aria-label={t('md-tag-value', { defaultValue: 'Tag value' })}
            placeholder={t('md-tag-value', { defaultValue: 'Tag value' })}
            value={tag.value}
            dir="auto"
            className="flex-1"
            onChange={(e) => change(i, { value: e.target.value }, 'value')}
          />
          <IconButton icon={Trash2} label={t('md-tag-remove', { defaultValue: 'Remove the tag' })} onClick={() => set(tags.filter((_, j) => j !== i), null)} />
        </div>
      ))}
      <div>
        <Button onClick={() => set([...tags, { key: '', value: '' }], null)}>
          <Plus aria-hidden />
          {t('md-tag-add', { defaultValue: 'Add a tag' })}
        </Button>
      </div>
    </div>
  );
}
