import { useEffect, useId, useState } from 'react';
import { ChevronDown, Crop as CropIcon, Scissors } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { Button } from '@/components/ui/button';
import { Label } from '@/components/ui/label';
import { Select } from '@/components/ui/select';
import { NumberField } from '@/components/toolbox/fields';
import { FieldError } from '@/components/toolbox/ToolFrame';
import { TARGETS, targetGroups, type TargetId } from '@/lib/toolbox/convert/formats';
import { detectHdr, type HdrCheck } from '@/lib/toolbox/convert/hdr-detect';
import type { ConvertSettings } from '@/lib/toolbox/convert/settings';
import { compressTarget, sameFormatTarget } from '@/lib/toolbox/convert/size-target';
import { maxBytesOf, takesSize, type ItemGroup, type ItemOptions } from '@/lib/toolbox/social/item-options';
import { cn } from '@/lib/utils';
import { groupLabel } from '../convert/copy';
import { ClipEditor } from '../convert/ui/ClipEditor';
import { CropEditor } from '../convert/ui/CropEditor';
import { useUnwritable } from '../convert/ui/QueueList';
import { SettingsPanel } from '../convert/ui/SettingsPanel';
import { hdrChoice } from '../convert/use-file-queue';
import { fetchMedia, type PickedItem } from './media-files';

/** The file's own format, as a value the list can hold. */
const OWN = 'own';

/** The platforms' videos are all MP4; a picture's format is known once it is fetched. A video joined here says its own. */
const ownFormat: Record<ItemGroup, TargetId | null> = { video: 'mp4', image: null, audio: 'm4a' };

/** Clipping and cropping one item, which need the file itself: it is fetched when the options are opened. */
function CutOptions({ group, item, options, onChange, onHdr }: { group: ItemGroup; item: PickedItem; options: ItemOptions; onChange: (next: ItemOptions) => void; onHdr: (hdr: HdrCheck) => void }) {
  const { t } = useTranslation('toolbox');
  const [file, setFile] = useState<File | null>(null);
  const [failed, setFailed] = useState(false);
  const [open, setOpen] = useState<'clip' | 'crop' | null>(null);
  const { url, stem } = item;
  useEffect(() => {
    const stop = new AbortController();
    setFile(null);
    setFailed(false);
    fetchMedia(url, stem, { signal: stop.signal }).then(
      (next) => {
        if (stop.signal.aborted) return;
        setFile(next);
        if (group === 'video') void detectHdr(next).then((hdr) => !stop.signal.aborted && hdr && onHdr(hdr));
      },
      () => !stop.signal.aborted && setFailed(true),
    );
    return () => stop.abort();
    // `onHdr` is a state setter.
  }, [url, stem, group, onHdr]);

  const output = options.target ? TARGETS[options.target].output : group;
  const canCrop = output !== 'audio' && options.target !== 'ico' && !options.fastCut;
  const same = sameFormatTarget(group, file?.name ?? '');
  if (failed) return <FieldError>{t('sd-cut-failed', { defaultValue: 'The file could not be fetched, so it cannot be clipped or cropped yet. Close these options and open them again.' })}</FieldError>;
  if (!file)
    return (
      <p className="t-meta" role="status">
        {t('sd-cut-loading', { defaultValue: 'Fetching the file' })}
      </p>
    );
  return (
    <>
      <div className="flex flex-wrap gap-3">
        {group !== 'image' && (
          <Button aria-expanded={open === 'clip'} onClick={() => setOpen(open === 'clip' ? null : 'clip')}>
            <Scissors aria-hidden />
            {open === 'clip' ? t('fc-clip-done', { defaultValue: 'Close clip' }) : t('fc-clip', { defaultValue: 'Clip' })}
          </Button>
        )}
        {canCrop && (
          <Button aria-expanded={open === 'crop'} onClick={() => setOpen(open === 'crop' ? null : 'crop')}>
            <CropIcon aria-hidden />
            {open === 'crop' ? t('fc-crop-done', { defaultValue: 'Close crop' }) : t('fc-crop', { defaultValue: 'Crop' })}
          </Button>
        )}
      </div>
      {open === 'clip' && (
        <ClipEditor
          file={file}
          kind={group}
          value={{ trim: options.trim, fastCut: options.fastCut }}
          allowFastCut={options.target === null || options.target === same}
          onChange={({ trim, fastCut }) => onChange({ ...options, trim, fastCut })}
        />
      )}
      {open === 'crop' && canCrop && <CropEditor file={file} kind={group} value={options.crop} onChange={(crop) => onChange({ ...options, crop })} />}
    </>
  );
}

/**
 * How a post's item is saved, or all of its items of one kind: the format, a size to stay under, and behind "Advanced
 * options" the quality settings and, for one item, clipping and cropping. Left alone, the file is saved as it came.
 */
export function SaveOptions({
  group,
  options,
  onChange,
  base,
  item,
  label,
  narrow = false,
  disabled,
  open,
  onOpenChange,
}: {
  group: ItemGroup;
  options: ItemOptions;
  onChange: (next: ItemOptions) => void;
  /** The settings kept on this device, which an item starts from. */
  base: ConvertSettings;
  /** The one item these are for; without it they are for several, which cannot be clipped or cropped together. */
  item?: PickedItem;
  /** What they are for, when there is more than one set to tell apart. */
  label?: string;
  /** Under a tile, where the fields stack. */
  narrow?: boolean;
  disabled: boolean;
  open: boolean;
  onOpenChange: (open: boolean) => void;
}) {
  const { t } = useTranslation('toolbox');
  const unwritable = useUnwritable();
  const [hdr, setHdr] = useState<HdrCheck | undefined>();
  const id = useId();
  const own = item?.item.streams?.pick.container ?? ownFormat[group];
  const settings = options.settings ?? base;
  const target = options.target ?? compressTarget(group, own ? `a.${own}` : 'a.jpg');
  const saveAs = t('fc-save-as', { defaultValue: 'Save as' });
  return (
    <div role="group" aria-label={label} className="flex min-w-0 flex-col gap-3">
      {label && <p className="t-body font-semibold">{label}</p>}
      <div className={cn('grid gap-3', narrow && !open ? 'grid-cols-1' : 'grid-cols-2')}>
        <div className="flex min-w-0 flex-col gap-2">
          <Label htmlFor={`${id}-format`}>{saveAs}</Label>
          <Select
            id={`${id}-format`}
            value={options.target ?? OWN}
            disabled={disabled}
            onChange={(e) => {
              const next = e.target.value === OWN ? null : (e.target.value as TargetId);
              // Copying the streams only works into the file's own format.
              onChange({ ...options, target: next, fastCut: next === null && options.fastCut });
            }}
          >
            <option value={OWN}>
              {own ? t('sd-format-own-named', { defaultValue: 'Original ({{format}})', format: TARGETS[own].label }) : t('sd-format-own', { defaultValue: 'Original' })}
            </option>
            {targetGroups(group).map(({ key, targets }) => (
              <optgroup key={key} label={groupLabel(t, key)}>
                {targets
                  .filter((one) => one !== own && !unwritable.has(one))
                  .map((one) => (
                    <option key={one} value={one}>
                      {TARGETS[one].label}
                    </option>
                  ))}
              </optgroup>
            ))}
          </Select>
        </div>
        {takesSize(options.target) && !options.fastCut && (
          <NumberField
            label={t('fc-max-size', { defaultValue: 'Max size (MB)' })}
            placeholder={t('sd-size-any', { defaultValue: 'Original size' })}
            value={options.maxMb}
            min={0}
            onChange={(maxMb) => !disabled && onChange({ ...options, maxMb })}
          />
        )}
      </div>
      <Button variant="ghost" size="sm" className="self-start" aria-expanded={open} aria-controls={`${id}-more`} disabled={disabled} onClick={() => onOpenChange(!open)}>
        {t('sd-advanced', { defaultValue: 'Advanced options' })}
        <ChevronDown aria-hidden className={cn('transition-transform', open && 'rotate-180')} />
      </Button>
      <div id={`${id}-more`} hidden={!open} className="flex flex-col gap-4">
        {open && !disabled && (
          <>
            {item ? (
              <CutOptions group={group} item={item} options={options} onChange={onChange} onHdr={setHdr} />
            ) : (
              <p className="t-meta">{t('sd-cut-each', { defaultValue: 'To clip or crop, set each item separately.' })}</p>
            )}
            <SettingsPanel
              settings={settings}
              onChange={(next) => onChange({ ...options, settings: next })}
              outputs={new Set([TARGETS[target].output])}
              sizeLimited={maxBytesOf(options.maxMb) !== null}
              singleFrame={target === 'frame'}
              hdr={hdr ? hdrChoice([{ target, hdr, fastCut: options.fastCut }], settings) : null}
            />
          </>
        )}
      </div>
    </div>
  );
}
