import { useId, useState, type ReactNode } from 'react';
import { ChevronDown } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { Button } from '@/components/ui/button';
import { Checkbox } from '@/components/ui/checkbox';
import { Slider } from '@/components/ui/slider';
import { LabeledInput, LabeledSelect, NumberField } from '@/components/toolbox/fields';
import { ToolSection, ToolSwitch } from '@/components/toolbox/ToolFrame';
import type { OutputKind } from '@/lib/toolbox/convert/formats';
import {
  AUDIO_BITRATES,
  ENCODER_SPEEDS,
  FRAME_RATES,
  GIF_FPS,
  GIF_WIDTHS,
  ICO_SIZES,
  IMAGE_SIDES,
  QUALITIES,
  RESOLUTIONS,
  SAMPLE_RATES,
  VIDEO_CODECS,
  formatClock,
  parseTime,
  type ConvertSettings,
  type Quality,
} from '@/lib/toolbox/convert/settings';
import { cn } from '@/lib/utils';
import type { HdrChoice } from '../use-file-queue';

/** A set of settings with its few common choices on show and the rest behind "Advanced settings". */
function Group({ title, simple, advanced }: { title: string; simple: ReactNode; advanced?: ReactNode }) {
  const { t } = useTranslation('toolbox');
  const [open, setOpen] = useState(false);
  const id = useId();
  return (
    <ToolSection title={title}>
      <div className="grid gap-4 sm:grid-cols-2">{simple}</div>
      {advanced && (
        <>
          <Button
            variant="ghost"
            size="sm"
            className="self-start"
            aria-expanded={open}
            aria-controls={id}
            onClick={() => setOpen((o) => !o)}
          >
            {t('fc-advanced', { defaultValue: 'Advanced settings' })}
            <ChevronDown aria-hidden className={cn('transition-transform', open && 'rotate-180')} />
          </Button>
          <div id={id} hidden={!open} className="grid gap-4 sm:grid-cols-2">
            {advanced}
          </div>
        </>
      )}
    </ToolSection>
  );
}

function SliderField({
  label,
  value,
  min,
  max,
  onChange,
  disabled,
}: {
  label: string;
  value: number;
  min: number;
  max: number;
  onChange: (v: number) => void;
  disabled?: boolean;
}) {
  const id = useId();
  return (
    <div className="flex flex-col gap-2">
      {/* Set like a field's Label, so a slider's name lines up with the selects beside it. */}
      <span id={id} className="text-sm leading-snug font-medium tracking-[-0.01em] text-site-text">
        {label}
      </span>
      <div className="flex h-10 items-center">
        <Slider
          value={[value]}
          min={min}
          max={max}
          step={1}
          onValueChange={([v]) => onChange(v ?? value)}
          aria-labelledby={id}
          disabled={disabled}
        />
      </div>
    </div>
  );
}

/**
 * The settings for every kind of output in the queue, one group each, shown only for the kinds that are there. The
 * defaults (`DEFAULT_SETTINGS`) give a small, widely playable file; nothing here has to be touched.
 */
export function SettingsPanel({
  settings,
  onChange,
  outputs,
  sizeLimited = false,
  singleFrame = false,
  hdr = null,
}: {
  settings: ConvertSettings;
  onChange: (next: ConvertSettings) => void;
  outputs: ReadonlySet<OutputKind>;
  /** A file in the queue is taking one frame from a video, so the time to take it at is offered. */
  singleFrame?: boolean;
  /** A size limit sets the bitrates and quality, so those choices are hidden. */
  sizeLimited?: boolean;
  /** Set when a video in the queue is, or could be, HDR. */
  hdr?: HdrChoice | null;
}) {
  const { t } = useTranslation('toolbox');
  const set = <K extends keyof ConvertSettings>(key: K, patch: Partial<ConvertSettings[K]>) =>
    onChange({ ...settings, [key]: { ...settings[key], ...patch } });

  const qualityOptions = QUALITIES.map((q) => ({
    value: q,
    label:
      q === 'small'
        ? t('fc-q-small', { defaultValue: 'Smaller file' })
        : q === 'balanced'
          ? t('fc-q-balanced', { defaultValue: 'Balanced' })
          : t('fc-q-high', { defaultValue: 'Higher quality' }),
  }));
  const original = t('fc-original', { defaultValue: 'Original' });
  const automatic = t('fc-automatic', { defaultValue: 'Automatic' });
  const v = settings.video;
  const a = settings.audio;
  const n = settings.animation;
  const f = settings.frames;
  const img = settings.image;
  const d = settings.data;

  return (
    <div className="flex flex-col gap-6">
      {hdr && (
        <ToolSection title={t('fc-set-hdr', { defaultValue: 'HDR video' })}>
          {hdr.removable && (
            <ToolSwitch
              label={t('fc-remove-hdr', { defaultValue: 'Remove HDR' })}
              hint={
                hdr.certain
                  ? t('fc-remove-hdr-hint', {
                      defaultValue: 'Gives standard colours that look right on every screen. HDR left in can look grey and washed out.',
                    })
                  : t('fc-remove-hdr-maybe', {
                      defaultValue: 'A video here does not say if it is HDR. It is checked as it converts, and standard video keeps its colours.',
                    })
              }
              checked={v.removeHdr}
              onCheckedChange={(removeHdr) => set('video', { removeHdr })}
            />
          )}
          {hdr.copied && (
            <p className="t-meta">
              {t('fc-hdr-copied', { defaultValue: 'Videos cut or copied without re-encoding stay in HDR.' })}
            </p>
          )}
        </ToolSection>
      )}

      {outputs.has('video') && (
        <Group
          title={t('fc-set-video', { defaultValue: 'Video settings' })}
          simple={
            <>
              {!sizeLimited && (
                <LabeledSelect
                  label={t('fc-quality', { defaultValue: 'Quality' })}
                  value={v.quality}
                  onChange={(quality: Quality) => set('video', { quality })}
                  options={qualityOptions}
                />
              )}
              <LabeledSelect
                label={t('fc-resolution', { defaultValue: 'Resolution' })}
                value={String(v.resolution)}
                onChange={(r) => set('video', { resolution: Number(r) })}
                options={RESOLUTIONS.map((r) => ({
                  value: String(r),
                  label: r === 0 ? original : r === 2160 ? '4K (2160p)' : `${r}p`,
                }))}
              />
            </>
          }
          advanced={
            <>
              <LabeledSelect
                label={t('fc-codec', { defaultValue: 'Video codec' })}
                value={v.codec}
                onChange={(codec) => set('video', { codec })}
                options={VIDEO_CODECS.map((c) => ({
                  value: c,
                  label:
                    c === 'auto'
                      ? automatic
                      : c === 'h264'
                        ? 'H.264'
                        : c === 'vp8'
                          ? t('fc-codec-vp8', { defaultValue: 'VP8 (MKV and WebM)' })
                          : t('fc-codec-copy', { defaultValue: 'Copy streams (fast, no re-encoding)' }),
                }))}
              />
              <LabeledSelect
                label={t('fc-speed', { defaultValue: 'Encoder speed' })}
                value={v.speed}
                onChange={(speed) => set('video', { speed })}
                options={ENCODER_SPEEDS.map((s) => ({
                  value: s,
                  label:
                    s === 'fastest'
                      ? t('fc-speed-fastest', { defaultValue: 'Fastest (larger file)' })
                      : s === 'fast'
                        ? t('fc-speed-fast', { defaultValue: 'Fast' })
                        : s === 'medium'
                          ? t('fc-speed-medium', { defaultValue: 'Medium' })
                          : t('fc-speed-slow', { defaultValue: 'Slow (smaller file)' }),
                }))}
              />
              {!sizeLimited && (
                <NumberField
                  label={t('fc-crf', { defaultValue: 'Constant quality (CRF)' })}
                  value={v.crf == null ? '' : String(v.crf)}
                  onChange={(text) =>
                    set('video', {
                      crf: text.trim() === '' ? null : Math.max(0, Math.min(51, Math.round(Number(text)) || 0)),
                    })
                  }
                  min={0}
                  max={51}
                  step="1"
                  hint={t('fc-crf-hint', { defaultValue: 'Lower is better and larger. Empty follows the quality.' })}
                />
              )}
              <LabeledSelect
                label={t('fc-fps', { defaultValue: 'Frame rate' })}
                value={String(v.fps)}
                onChange={(fps) => set('video', { fps: Number(fps) })}
                options={[0, 15, 24, 25, 30, 50, 60].map((r) => ({
                  value: String(r),
                  label: r === 0 ? original : `${r} fps`,
                }))}
              />
              {!sizeLimited && (
                <LabeledSelect
                  label={t('fc-audio-bitrate', { defaultValue: 'Sound bitrate' })}
                  value={String(v.audioBitrate)}
                  onChange={(b) => set('video', { audioBitrate: Number(b) })}
                  options={AUDIO_BITRATES.map((b) => ({ value: String(b), label: `${b} kbps` }))}
                />
              )}
              <div className="flex flex-col">
                <ToolSwitch
                  label={t('fc-remove-audio', { defaultValue: 'Remove the sound' })}
                  checked={v.removeAudio}
                  onCheckedChange={(removeAudio) => set('video', { removeAudio })}
                />
                <ToolSwitch
                  label={t('fc-strip-meta', { defaultValue: 'Remove metadata (place, device)' })}
                  checked={v.stripMetadata}
                  onCheckedChange={(stripMetadata) => set('video', { stripMetadata })}
                />
              </div>
            </>
          }
        />
      )}

      {outputs.has('audio') && (
        <Group
          title={t('fc-set-audio', { defaultValue: 'Audio settings' })}
          simple={
            !sizeLimited ? (
              <LabeledSelect
                label={t('fc-quality', { defaultValue: 'Quality' })}
                value={a.quality}
                onChange={(quality: Quality) => set('audio', { quality })}
                options={qualityOptions}
              />
            ) : (
              <LabeledSelect
                label={t('fc-channels', { defaultValue: 'Channels' })}
                value={a.channels}
                onChange={(channels) => set('audio', { channels })}
                options={[
                  { value: 'original', label: original },
                  { value: 'mono', label: t('fc-mono', { defaultValue: 'Mono' }) },
                  { value: 'stereo', label: t('fc-stereo', { defaultValue: 'Stereo' }) },
                ]}
              />
            )
          }
          advanced={
            <>
              {!sizeLimited && (
                <LabeledSelect
                  label={t('fc-bitrate', { defaultValue: 'Bitrate (lossy formats)' })}
                  value={a.bitrate == null ? 'auto' : String(a.bitrate)}
                  onChange={(b) => set('audio', { bitrate: b === 'auto' ? null : Number(b) })}
                  options={[
                    { value: 'auto', label: automatic },
                    ...AUDIO_BITRATES.map((b) => ({ value: String(b), label: `${b} kbps` })),
                  ]}
                />
              )}
              <LabeledSelect
                label={t('fc-sample-rate', { defaultValue: 'Sample rate' })}
                value={String(a.sampleRate)}
                onChange={(r) => set('audio', { sampleRate: Number(r) })}
                options={SAMPLE_RATES.map((r) => ({
                  value: String(r),
                  label: r === 0 ? original : `${(r / 1000).toFixed(r % 1000 ? 2 : 0)} kHz`,
                }))}
              />
              {!sizeLimited && (
                <LabeledSelect
                  label={t('fc-channels', { defaultValue: 'Channels' })}
                  value={a.channels}
                  onChange={(channels) => set('audio', { channels })}
                  options={[
                    { value: 'original', label: original },
                    { value: 'mono', label: t('fc-mono', { defaultValue: 'Mono' }) },
                    { value: 'stereo', label: t('fc-stereo', { defaultValue: 'Stereo' }) },
                  ]}
                />
              )}
              <LabeledSelect
                label={t('fc-bit-depth', { defaultValue: 'Bit depth (WAV and FLAC)' })}
                value={String(a.bitDepth)}
                onChange={(b) => set('audio', { bitDepth: Number(b) === 24 ? 24 : 16 })}
                options={[
                  { value: '16', label: '16-bit' },
                  { value: '24', label: '24-bit' },
                ]}
              />
              <div className="flex flex-col">
                <ToolSwitch
                  label={t('fc-normalize', { defaultValue: 'Even out the loudness' })}
                  checked={a.normalize}
                  onCheckedChange={(normalize) => set('audio', { normalize })}
                />
                <ToolSwitch
                  label={t('fc-strip-tags', { defaultValue: 'Remove tags (title, artist)' })}
                  checked={a.stripMetadata}
                  onCheckedChange={(stripMetadata) => set('audio', { stripMetadata })}
                />
              </div>
            </>
          }
        />
      )}

      {outputs.has('animation') && (
        <Group
          title={t('fc-set-animation', { defaultValue: 'GIF and animation settings' })}
          simple={
            <>
              <LabeledSelect
                label={t('fc-fps', { defaultValue: 'Frame rate' })}
                value={String(n.fps)}
                onChange={(fps) => set('animation', { fps: Number(fps) })}
                options={GIF_FPS.map((r) => ({ value: String(r), label: `${r} fps` }))}
              />
              <LabeledSelect
                label={t('fc-width', { defaultValue: 'Width' })}
                value={String(n.width)}
                onChange={(w) => set('animation', { width: Number(w) })}
                options={GIF_WIDTHS.map((w) => ({ value: String(w), label: w === 0 ? original : `${w} px` }))}
              />
            </>
          }
          advanced={
            <>
              <LabeledSelect
                label={t('fc-colors', { defaultValue: 'Colours (GIF)' })}
                value={String(n.colors)}
                onChange={(c) => set('animation', { colors: Number(c) })}
                options={[256, 128, 64, 32, 16].map((c) => ({ value: String(c), label: String(c) }))}
              />
              <LabeledSelect
                label={t('fc-dither', { defaultValue: 'Dithering (GIF)' })}
                value={n.dither}
                onChange={(dither) => set('animation', { dither })}
                options={[
                  { value: 'sierra2_4a', label: t('fc-dither-smooth', { defaultValue: 'Smooth (Sierra)' }) },
                  { value: 'floyd_steinberg', label: 'Floyd–Steinberg' },
                  { value: 'bayer', label: t('fc-dither-pattern', { defaultValue: 'Patterned (Bayer, smaller)' }) },
                  { value: 'none', label: t('fc-dither-none', { defaultValue: 'None (flat colour)' }) },
                ]}
              />
              <SliderField
                label={t('fc-webp-quality', { defaultValue: 'WebP quality: {{q}}', q: n.quality })}
                value={n.quality}
                min={1}
                max={100}
                onChange={(quality) => set('animation', { quality })}
              />
              <NumberField
                label={t('fc-seconds-per-image', { defaultValue: 'Seconds per picture (when combining)' })}
                value={String(n.secondsPerImage)}
                onChange={(s) => set('animation', { secondsPerImage: Math.max(0.05, Math.min(10, Number(s) || 0.5)) })}
                min={0.05}
                max={10}
                step="0.05"
              />
              <ToolSwitch
                label={t('fc-loop', { defaultValue: 'Loop forever' })}
                checked={n.loop}
                onCheckedChange={(loop) => set('animation', { loop })}
              />
            </>
          }
        />
      )}

      {outputs.has('frames') && (
        <Group
          title={t('fc-set-frames', { defaultValue: 'Frame settings' })}
          simple={
            <>
              <LabeledSelect
                label={t('fc-frames-rate', { defaultValue: 'Frames to take' })}
                value={String(f.fps)}
                onChange={(r) => set('frames', { fps: Number(r) })}
                options={FRAME_RATES.map((r) => ({
                  value: String(r),
                  label:
                    r === 0
                      ? t('fc-frames-all', { defaultValue: 'Every frame' })
                      : r < 1
                        ? t('fc-frames-every', { defaultValue: 'One every {{s}} seconds', s: Math.round(1 / r) })
                        : t('fc-frames-per-second', { defaultValue: '{{n}} per second', n: r }),
                }))}
              />
              <LabeledSelect
                label={t('fc-width', { defaultValue: 'Width' })}
                value={String(f.width)}
                onChange={(w) => set('frames', { width: Number(w) })}
                options={GIF_WIDTHS.map((w) => ({ value: String(w), label: w === 0 ? original : `${w} px` }))}
              />
            </>
          }
          advanced={
            <>
              <NumberField
                label={t('fc-max-frames', { defaultValue: 'Most frames' })}
                value={String(f.maxFrames)}
                onChange={(m) =>
                  set('frames', { maxFrames: Math.max(1, Math.min(5000, Math.round(Number(m)) || 500)) })
                }
                min={1}
                max={5000}
                step="1"
              />
            </>
          }
        />
      )}

      {outputs.has('image') && (
        <Group
          title={t('fc-set-image', { defaultValue: 'Picture settings' })}
          simple={
            <>
              {!sizeLimited && (
                <SliderField
                  label={t('fc-image-quality', { defaultValue: 'Quality: {{q}}', q: img.quality })}
                  value={img.quality}
                  min={10}
                  max={100}
                  onChange={(quality) => set('image', { quality })}
                />
              )}
              <LabeledSelect
                label={t('fc-longest-side', { defaultValue: 'Longest side' })}
                value={String(img.maxSide)}
                onChange={(s) => set('image', { maxSide: Number(s) })}
                options={IMAGE_SIDES.map((s) => ({ value: String(s), label: s === 0 ? original : `${s} px` }))}
              />
            </>
          }
          advanced={
            <>
              <NumberField
                label={t('fc-exact-width', { defaultValue: 'Exact width (px, 0 for auto)' })}
                value={String(img.width)}
                onChange={(w) => set('image', { width: Math.max(0, Math.round(Number(w)) || 0) })}
                min={0}
                step="1"
              />
              <NumberField
                label={t('fc-exact-height', { defaultValue: 'Exact height (px, 0 for auto)' })}
                value={String(img.height)}
                onChange={(h) => set('image', { height: Math.max(0, Math.round(Number(h)) || 0) })}
                min={0}
                step="1"
              />
              <LabeledInput
                type="color"
                label={t('fc-background', { defaultValue: 'Background for JPEG and BMP' })}
                value={img.background}
                onChange={(background) => set('image', { background })}
              />
              {singleFrame && <FrameAt settings={settings} onChange={onChange} />}
              <fieldset className="flex flex-col gap-2 sm:col-span-2">
                <legend className="t-label">{t('fc-ico-sizes', { defaultValue: 'Icon sizes (ICO)' })}</legend>
                <div className="flex flex-wrap gap-x-4">
                  {ICO_SIZES.map((size) => (
                    <label key={size} className="flex min-h-11 items-center gap-2 t-body">
                      <Checkbox
                        checked={img.icoSizes.includes(size)}
                        onChange={(e) => {
                          const next = e.target.checked
                            ? [...img.icoSizes, size]
                            : img.icoSizes.filter((s) => s !== size);
                          if (next.length) set('image', { icoSizes: [...next].sort((x, y) => x - y) });
                        }}
                      />
                      {size}
                    </label>
                  ))}
                </div>
              </fieldset>
            </>
          }
        />
      )}

      {outputs.has('data') && (
        <Group
          title={t('fc-set-data', { defaultValue: 'Data settings' })}
          simple={
            <LabeledSelect
              label={t('fc-indent', { defaultValue: 'Indent' })}
              value={String(d.indent)}
              onChange={(i) => set('data', { indent: i === '4' ? 4 : i === '0' ? 0 : 2 })}
              options={[
                { value: '2', label: t('fc-indent-2', { defaultValue: '2 spaces' }) },
                { value: '4', label: t('fc-indent-4', { defaultValue: '4 spaces' }) },
                { value: '0', label: t('fc-indent-0', { defaultValue: 'One line (JSON)' }) },
              ]}
            />
          }
          advanced={
            <>
              <LabeledSelect
                label={t('fc-delimiter', { defaultValue: 'CSV separator' })}
                value={d.csvDelimiter}
                onChange={(csvDelimiter) => set('data', { csvDelimiter })}
                options={[
                  { value: ',', label: t('fc-delim-comma', { defaultValue: 'Comma' }) },
                  { value: ';', label: t('fc-delim-semicolon', { defaultValue: 'Semicolon' }) },
                  { value: '\t', label: t('fc-delim-tab', { defaultValue: 'Tab' }) },
                  { value: '|', label: t('fc-delim-pipe', { defaultValue: 'Pipe' }) },
                ]}
              />
              <div className="flex flex-col">
                <ToolSwitch
                  label={t('fc-csv-header', { defaultValue: 'First CSV row names the columns' })}
                  checked={d.csvHeader}
                  onCheckedChange={(csvHeader) => set('data', { csvHeader })}
                />
                <ToolSwitch
                  label={t('fc-csv-infer', { defaultValue: 'Read numbers and true or false' })}
                  checked={d.csvInfer}
                  onCheckedChange={(csvInfer) => set('data', { csvInfer })}
                />
                <ToolSwitch
                  label={t('fc-csv-guard', { defaultValue: 'Keep spreadsheets from running formulas in the CSV' })}
                  checked={d.csvGuard}
                  onCheckedChange={(csvGuard) => set('data', { csvGuard })}
                />
              </div>
            </>
          }
        />
      )}
    </div>
  );
}

/** The time a single frame is taken at (the "One frame" target). */
function FrameAt({ settings, onChange }: { settings: ConvertSettings; onChange: (next: ConvertSettings) => void }) {
  const { t } = useTranslation('toolbox');
  const [text, setText] = useState(settings.frames.at ? formatClock(settings.frames.at) : '');
  const parsed = parseTime(text);
  return (
    <LabeledInput
      label={t('fc-frame-at', { defaultValue: 'One frame: time to take it at' })}
      value={text}
      placeholder="0:00"
      mono
      invalid={parsed != null && !Number.isFinite(parsed)}
      onChange={(next) => {
        setText(next);
        const s = parseTime(next);
        if (s == null || Number.isFinite(s)) onChange({ ...settings, frames: { ...settings.frames, at: s ?? 0 } });
      }}
    />
  );
}
