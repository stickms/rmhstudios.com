import { useId, useState, type CSSProperties } from 'react';
import { Download, ExternalLink, Files, Film, Images, Lock, Music, RotateCcw, Square, X } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import type { TFunction } from 'i18next';
import { useArrival } from '@/components/ui/arrive';
import { Button } from '@/components/ui/button';
import { Checkbox } from '@/components/ui/checkbox';
import { IconButton } from '@/components/ui/icon-button';
import { Select } from '@/components/ui/select';
import { Skeleton } from '@/components/ui/skeleton';
import { ToolSwitch } from '@/components/toolbox/ToolFrame';
import { formatClock, type ConvertSettings } from '@/lib/toolbox/convert/settings';
import { formatBytes } from '@/lib/toolbox/image-resize';
import { groupOf, type ItemGroup, type ItemOptions } from '@/lib/toolbox/social/item-options';
import type { SocialPlatform } from '@/lib/toolbox/social/links';
import type { MediaItem, MediaSource } from '@/lib/toolbox/social/post';
import { cn } from '@/lib/utils';
import { stageLabel } from '../convert/copy';
import { FailureDetail, ProgressBar, StatusLine } from '../convert/ui/QueueList';
import { ResultPreview } from '../convert/ui/ResultPreview';
import type { QueueItem } from '../convert/use-file-queue';
import { itemAt, pickedItems, type PickedItem } from './media-files';
import { SaveOptions } from './SaveOptions';
import { StreamPicker, YouTubeSetup } from './YouTubePanels';
import { optionsAt, type LookupFailure, type PostEntry, type SocialPosts } from './use-social-posts';

/** The sites' own names, which are not translated. */
export const PLATFORM_NAME: Record<SocialPlatform, string> = { x: 'X', instagram: 'Instagram', tiktok: 'TikTok', youtube: 'YouTube' };

function lookupText(t: TFunction, reason: LookupFailure | undefined, platform: string): string {
  switch (reason) {
    case 'not-found':
      return t('sd-err-not-found', { ns: 'toolbox', defaultValue: 'This post was deleted or is not public.' });
    case 'private':
      if (platform === PLATFORM_NAME.youtube) return t('sd-yt-private-video', { ns: 'toolbox', defaultValue: 'This video is private or needs a signed-in viewer, so it cannot be downloaded here.' });
      return t('sd-err-private', { ns: 'toolbox', defaultValue: 'This post is private, so it cannot be downloaded here.' });
    case 'no-media':
      return t('sd-err-no-media', { ns: 'toolbox', defaultValue: 'This post has no pictures or video.' });
    case 'unsupported':
      return t('sd-err-unsupported', { ns: 'toolbox', defaultValue: 'This is not a link to a post.' });
    case 'busy':
      return t('sd-err-busy', { ns: 'toolbox', defaultValue: 'Too many posts at once. Wait a minute, then try again.' });
    case 'connection':
      return t('sd-err-connection', { ns: 'toolbox', defaultValue: 'The connection failed. Check it and try again.' });
    case 'tab':
      return t('sd-yt-no-tab', { ns: 'toolbox', defaultValue: 'Not linked to a YouTube tab yet' });
    case 'check':
      return t('sd-yt-check', { ns: 'toolbox', defaultValue: 'YouTube wants to check that you are a person. Play the video on YouTube for a moment, then try again.' });
    case 'live':
      return t('sd-yt-live', { ns: 'toolbox', defaultValue: 'This is a live or upcoming video. It can be saved once the broadcast is over.' });
    case 'withheld':
      return t('sd-yt-withheld', {
        ns: 'toolbox',
        defaultValue: 'YouTube does not hand this video out. It may be deleted, made for kids, for renting or members only, or not shown in your country.',
      });
    default:
      if (platform === PLATFORM_NAME.instagram) return t('sd-err-instagram', { ns: 'toolbox', defaultValue: 'Instagram did not let this site open the post.' });
      return t('sd-err-refused', { ns: 'toolbox', defaultValue: '{{platform}} did not answer. Try again in a few minutes.', platform });
  }
}

function sourceLabel(t: TFunction, s: MediaSource): string {
  const parts = [
    s.width && s.height ? `${s.width} × ${s.height}` : t('sd-size-original', { ns: 'toolbox', defaultValue: 'Original' }),
    s.bytes ? formatBytes(s.bytes) : s.bitrate ? `${(s.bitrate / 1e6).toFixed(1)} Mbps` : null,
    s.hevc ? 'H.265' : null,
  ];
  return parts.filter(Boolean).join(' · ');
}

/** What the converter is doing with an item, or made of it. */
function JobStatus({ job, preview }: { job: QueueItem; preview: boolean }) {
  const { t } = useTranslation('toolbox');
  return (
    <div className="flex min-w-0 flex-col gap-2">
      <p className={cn('t-meta', job.status === 'done' && 'text-site-text', job.status === 'failed' && 'text-site-danger')} aria-live="polite">
        <StatusLine item={job} />
      </p>
      {job.status === 'running' && <ProgressBar value={job.progress} label={stageLabel(t, job.stage, job.attempt)} />}
      {job.status === 'failed' && job.errorDetail && <FailureDetail detail={job.errorDetail} />}
      {preview && job.status === 'done' && job.result && <ResultPreview item={job} />}
    </div>
  );
}

/**
 * Every preview is this tall and as wide as its shape makes it, up to twice its height. A wider one is shown whole
 * inside that. The tile is never narrower than its controls need.
 */
const PREVIEW_HEIGHT = '[--preview-h:10.5rem] sm:[--preview-h:12.5rem]';
const WIDEST = 2;

/** One picture or video of a post: picked or not, its sizes, and, when items are set separately, how to save it. */
function Tile({
  entry,
  item,
  index,
  posts,
  base,
  job,
  onSave,
  busy,
}: {
  entry: PostEntry;
  item: MediaItem;
  index: number;
  posts: SocialPosts;
  base: ConvertSettings;
  job: QueueItem | undefined;
  onSave: () => void;
  busy: boolean;
}) {
  const { t } = useTranslation('toolbox');
  const id = useId();
  const [open, setOpen] = useState(false);
  const n = index + 1;
  const available = item.sources.length > 0;
  const several = entry.post!.items.length > 1;
  const picked = available && (entry.picked[index] ?? false);
  const name =
    item.kind === 'photo'
      ? t('sd-item-picture', { defaultValue: 'Picture {{n}}', n })
      : item.kind === 'gif'
        ? t('sd-item-gif', { defaultValue: 'GIF {{n}}', n })
        : t('sd-item-video', { defaultValue: 'Video {{n}}', n });
  const quality = entry.quality[index] ?? 0;
  const wide = entry.each && open;
  // The file's own shape, or its preview's when the platform does not say.
  const [seen, setSeen] = useState<number | null>(null);
  const source = item.sources[quality];
  const shape = source?.width && source.height ? source.width / source.height : (seen ?? 1);
  const width = `calc(var(--preview-h) * ${Math.min(shape, WIDEST).toFixed(4)})`;
  return (
    <li
      className={cn('flex max-w-full min-w-0 flex-col gap-3', PREVIEW_HEIGHT, wide ? 'rule-row w-full pb-4' : 'w-(--tile-w)')}
      style={{ '--tile-w': `max(10rem, ${width})` } as CSSProperties}
    >
      <div className="flex w-(--tile-w) max-w-full min-w-0 flex-col gap-2">
        <label
          htmlFor={several ? id : undefined}
          className={cn(
            'relative block h-(--preview-h) max-w-full overflow-hidden rounded-site bg-site-bg-subtle',
            several && available && 'cursor-pointer',
            several && picked && 'outline-2 outline-offset-2 outline-site-text',
          )}
          style={{ width }}
        >
          {item.thumb ? (
            <img
              src={item.thumb}
              alt={item.alt}
              loading="lazy"
              decoding="async"
              onLoad={({ currentTarget: { naturalWidth, naturalHeight } }) => naturalHeight > 0 && setSeen(naturalWidth / naturalHeight)}
              className={cn('size-full', shape > WIDEST ? 'object-contain' : 'object-cover', !picked && 'opacity-60')}
            />
          ) : (
            <span className="flex size-full items-center justify-center text-site-text-muted">
              <Images className="size-7" aria-hidden />
            </span>
          )}
          {(several || !available) && (
            <span className="absolute start-1.5 top-1.5 flex size-8 items-center justify-center rounded-site-sm bg-site-surface">
              {available ? (
                <Checkbox
                  id={id}
                  checked={picked}
                  aria-label={name}
                  onChange={(e) => posts.patch(entry.key, { picked: entry.picked.map((on, i) => (i === index ? e.target.checked : on)) })}
                />
              ) : (
                <Lock className="size-4" aria-hidden />
              )}
            </span>
          )}
          {item.kind !== 'photo' && (
            <span className="t-meta absolute bottom-1.5 end-1.5 inline-flex items-center gap-1 rounded-site-sm bg-site-surface px-1.5 py-1 text-site-text">
              {item.kind === 'audio' ? <Music className="size-3.5" aria-hidden /> : <Film className="size-3.5" aria-hidden />}
              {item.kind === 'gif' ? 'GIF' : item.duration ? formatClock(item.duration) : null}
            </span>
          )}
        </label>
        {available ? (
          <div className="flex items-center gap-1">
            {item.sources.length > 1 ? (
              <Select
                className="min-w-0 flex-1"
                aria-label={t('sd-item-size', { defaultValue: 'Size of {{name}}', name })}
                value={String(quality)}
                disabled={busy}
                onChange={(e) => posts.patch(entry.key, { quality: entry.quality.map((q, i) => (i === index ? Number(e.target.value) : q)) })}
              >
                {item.sources.map((s, i) => (
                  <option key={s.url} value={i}>
                    {sourceLabel(t, s)}
                  </option>
                ))}
              </Select>
            ) : (
              <span dir="ltr" className="t-meta min-w-0 flex-1 truncate rtl:text-right">
                {sourceLabel(t, item.sources[0]!)}
              </span>
            )}
            {several && <IconButton icon={Download} label={t('sd-item-save', { defaultValue: 'Save {{name}}', name })} disabled={busy} onClick={onSave} />}
          </div>
        ) : (
          <p className="t-meta">
            {t('sd-item-kept', { defaultValue: '{{platform}} shows this only in its own app.', platform: PLATFORM_NAME[entry.link.platform] })}
          </p>
        )}
      </div>
      {available && several && entry.each && (
        <SaveOptions
          group={groupOf(item)}
          options={optionsAt(entry, index)}
          onChange={(next) => posts.setOptions(entry.key, index, next)}
          base={base}
          item={itemAt(entry, index) ?? undefined}
          narrow
          disabled={busy}
          open={open}
          onOpenChange={setOpen}
        />
      )}
      {job && several && <JobStatus job={job} preview={wide} />}
    </li>
  );
}

/**
 * Instagram turned this server away, and lets no other site's script read its page. The visitor's own browser can open
 * the post's embed page, and its source has everything, so they are shown how to bring it here.
 */
function InstagramByHand({ url }: { url: string }) {
  const { t } = useTranslation('toolbox');
  return (
    <div className="flex flex-col items-start gap-3">
      <p className="t-body">{t('sd-hand-intro', { defaultValue: 'Your own browser can still open it. On a computer:' })}</p>
      <ol className="t-body flex list-decimal flex-col gap-1 ps-5">
        <li>{t('sd-hand-open', { defaultValue: 'Open the embed page of the post.' })}</li>
        <li>{t('sd-hand-source', { defaultValue: 'Show its source: Ctrl+U, or on a Mac Command+U in Firefox and Option+Command+U in Chrome or Safari.' })}</li>
        <li>{t('sd-hand-paste', { defaultValue: 'Select all of it, copy it, and paste it on this page.' })}</li>
      </ol>
      <Button asChild>
        <a href={`${url}embed/captioned/`} target="_blank" rel="noopener noreferrer">
          <ExternalLink aria-hidden />
          {t('sd-hand-button', { defaultValue: 'Open the embed page' })}
        </a>
      </Button>
      <p className="t-meta">{t('sd-hand-private', { defaultValue: 'The source is read in this browser. Only the addresses of the files in it are sent to this site.' })}</p>
    </div>
  );
}

/** Files on their way for a download: how far, and a way to stop. */
export interface Work {
  /** The post being worked on. */
  key: string;
  done: number;
  total: number;
  /** Of the file being fetched, 0 to 1; null while it is converted, which the item itself shows. */
  fraction: number | null;
}

/** One pasted link: being looked up, not available, or its post with how each of its items is saved. */
export function PostView({
  entry,
  posts,
  base,
  jobs,
  work,
  lead,
  onSave,
  onStop,
}: {
  entry: PostEntry;
  posts: SocialPosts;
  base: ConvertSettings;
  /** The current conversion of each item, by its id. */
  jobs: ReadonlyMap<string, QueueItem>;
  work: Work | null;
  /** The only post on the page, so its download is the page's main action. */
  lead: boolean;
  /** Several items are one ZIP, or with `apart` a file each. */
  onSave: (items: PickedItem[], apart?: boolean) => void;
  onStop: () => void;
}) {
  const { t } = useTranslation('toolbox');
  const { post } = entry;
  // Not an error: the next step is shown under it.
  const unlinked = entry.reason === 'tab';
  const arrival = useArrival(entry.status !== 'loading');
  const [open, setOpen] = useState<ItemGroup | null>(null);
  const platform = PLATFORM_NAME[entry.link.platform];
  const busy = work !== null;
  const usable = post?.items.filter((i) => i.sources.length > 0) ?? [];
  const several = (post?.items.length ?? 0) > 1;
  const chosen = pickedItems([entry]);
  const all = usable.length > 0 && chosen.length === usable.length;
  const groups = [...new Set(usable.map(groupOf))];
  const block = (group: ItemGroup, at: number | ItemGroup, options: ItemOptions, item?: PickedItem) => (
    <SaveOptions
      key={group}
      group={group}
      options={options}
      onChange={(next) => posts.setOptions(entry.key, at, next)}
      base={base}
      item={item}
      label={groups.length > 1 ? (group === 'image' ? t('sd-group-pictures', { defaultValue: 'Pictures' }) : t('sd-group-videos', { defaultValue: 'Videos' })) : undefined}
      disabled={busy}
      open={open === group}
      onOpenChange={(next) => setOpen(next ? group : null)}
    />
  );
  const only = several ? null : itemAt(entry, 0);
  const onlyJob = only && jobs.get(only.id);
  return (
    <li className="rule-row flex flex-col gap-4 py-4">
      <div className="flex items-start gap-3">
        <div className="min-w-0 flex-1">
          <p className="t-body truncate font-semibold">
            {post?.author ? <bdi dir={post.platform === 'youtube' ? 'auto' : 'ltr'}>{post.platform === 'youtube' ? post.author : `@${post.author}`}</bdi> : <bdi dir="ltr">{entry.link.url.replace(/^https:\/\/(?:www\.)?/, '')}</bdi>}
          </p>
          <p className={cn('t-meta', entry.status === 'failed' && !unlinked && 'text-site-danger')} role={entry.status === 'failed' ? (unlinked ? 'status' : 'alert') : undefined}>
            {entry.status === 'loading' && t('sd-looking', { defaultValue: 'Opening the {{platform}} post', platform })}
            {entry.status === 'failed' && lookupText(t, entry.reason, platform)}
            {post && `${platform} · ${t('sd-items', { defaultValue_one: '{{count}} item', defaultValue_other: '{{count}} items', count: post.items.length })}`}
          </p>
          {post?.text && (
            <p dir="auto" className="t-body mt-1 line-clamp-2 text-site-text-muted">
              {post.text}
            </p>
          )}
          {post?.sound?.title && (
            <p className="t-meta mt-1 flex min-w-0 items-center gap-1.5">
              <Music className="size-3.5 shrink-0" aria-hidden />
              <span className="truncate">{[post.sound.title, post.sound.artist].filter(Boolean).join(' · ')}</span>
            </p>
          )}
        </div>
        <div className="flex shrink-0 items-center gap-1">
          {entry.status === 'failed' && entry.reason !== 'unsupported' && !unlinked && (
            <IconButton icon={RotateCcw} label={t('fc-retry', { defaultValue: 'Try again' })} onClick={() => posts.retry(entry.key)} />
          )}
          {post && (
            <IconButton asChild label={t('sd-open-post', { defaultValue: 'Open the post' })}>
              <a href={post.url} target="_blank" rel="noopener noreferrer">
                <ExternalLink aria-hidden />
              </a>
            </IconButton>
          )}
          <IconButton icon={X} label={t('sd-remove-post', { defaultValue: 'Remove this post' })} disabled={work?.key === entry.key} onClick={() => posts.remove(entry.key)} />
        </div>
      </div>
      {entry.status === 'failed' && entry.reason === 'refused' && entry.link.platform === 'instagram' && <InstagramByHand url={entry.link.url} />}
      {unlinked && <YouTubeSetup url={entry.link.url} />}
      {entry.status === 'loading' && (
        <div className={PREVIEW_HEIGHT} aria-hidden>
          <Skeleton className="size-(--preview-h)" />
        </div>
      )}
      {post && (
        <div className={cn('flex flex-col gap-4', arrival)}>
          {usable.length > 1 && (
            <div className="flex flex-wrap items-center justify-between gap-x-6 gap-y-1">
              <ToolSwitch
                label={t('sd-each', { defaultValue: 'Set each item separately' })}
                checked={entry.each}
                onCheckedChange={(on) => !busy && posts.setEach(entry.key, on)}
              />
              <Button variant="ghost" size="sm" onClick={() => posts.patch(entry.key, { picked: post.items.map((i) => !all && i.sources.length > 0) })}>
                {all ? t('sd-pick-none', { defaultValue: 'Pick none' }) : t('sd-pick-all', { defaultValue: 'Pick all' })}
              </Button>
            </div>
          )}
          <ul className={cn('flex flex-wrap gap-x-4', entry.each ? 'gap-y-8' : 'gap-y-4')}>
            {post.items.map((item, index) => {
              const one = itemAt(entry, index);
              return (
                <Tile
                  key={index}
                  entry={entry}
                  item={item}
                  index={index}
                  posts={posts}
                  base={base}
                  job={one ? jobs.get(one.id) : undefined}
                  busy={busy}
                  onSave={() => one && onSave([one])}
                />
              );
            })}
          </ul>
          {only?.item.streams && <StreamPicker set={only.item.streams} disabled={busy} onChange={(change) => posts.setStreams(entry.key, 0, change)} />}
          {only ? block(groupOf(only.item), 0, optionsAt(entry, 0), only) : !entry.each && groups.map((group) => block(group, group, entry.shared[group]))}
          {onlyJob && <JobStatus job={onlyJob} preview />}
          {usable.length > 0 && (
            <div className="flex flex-wrap items-center gap-3">
              <Button variant={lead ? 'primary' : 'default'} disabled={busy || chosen.length === 0} onClick={() => onSave(chosen)}>
                <Download aria-hidden />
                {!several
                  ? t('fc-download', { defaultValue: 'Download' })
                  : chosen.length < 2
                    ? t('sd-save-picked', { defaultValue: 'Download picked item' })
                    : t('sd-save-zip', { defaultValue: 'Download {{n}} as ZIP', n: chosen.length })}
              </Button>
              {chosen.length > 1 && (
                <Button disabled={busy} onClick={() => onSave(chosen, true)}>
                  <Files aria-hidden />
                  {t('sd-save-apart', { defaultValue: 'Download separately' })}
                </Button>
              )}
              {work?.key === entry.key && <WorkStatus work={work} onStop={onStop} />}
            </div>
          )}
        </div>
      )}
    </li>
  );
}

export function WorkStatus({ work, onStop }: { work: Work; onStop: () => void }) {
  const { t } = useTranslation('toolbox');
  const at = { n: work.done + 1, total: work.total };
  return (
    <>
      <p className="t-meta" role="status">
        {work.fraction === null
          ? t('sd-converting', { defaultValue: 'Converting {{n}} of {{total}}', ...at })
          : t('sd-fetching', { defaultValue: 'Fetching {{n}} of {{total}}', ...at })}
        {work.fraction ? ` · ${Math.round(work.fraction * 100)}%` : ''}
      </p>
      <Button variant="ghost" size="sm" onClick={onStop}>
        <Square aria-hidden />
        {t('fc-stop', { defaultValue: 'Stop' })}
      </Button>
    </>
  );
}
