import { useId } from 'react';
import { Download, ExternalLink, Film, Images, Lock, Music, RotateCcw, X } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import type { TFunction } from 'i18next';
import { useArrival } from '@/components/ui/arrive';
import { Button } from '@/components/ui/button';
import { Checkbox } from '@/components/ui/checkbox';
import { IconButton } from '@/components/ui/icon-button';
import { Select } from '@/components/ui/select';
import { Skeleton } from '@/components/ui/skeleton';
import { formatClock } from '@/lib/toolbox/convert/settings';
import { formatBytes } from '@/lib/toolbox/image-resize';
import type { SocialPlatform } from '@/lib/toolbox/social/links';
import type { MediaItem, MediaSource } from '@/lib/toolbox/social/post';
import { cn } from '@/lib/utils';
import type { LookupFailure, PostEntry, SocialPosts } from './use-social-posts';

/** The sites' own names, which are not translated. */
export const PLATFORM_NAME: Record<SocialPlatform, string> = { x: 'X', instagram: 'Instagram', tiktok: 'TikTok' };

function lookupText(t: TFunction, reason: LookupFailure | undefined, platform: string): string {
  switch (reason) {
    case 'not-found':
      return t('sd-err-not-found', { ns: 'toolbox', defaultValue: 'This post was deleted or is not public.' });
    case 'private':
      return t('sd-err-private', { ns: 'toolbox', defaultValue: 'This post is private, so it cannot be downloaded here.' });
    case 'no-media':
      return t('sd-err-no-media', { ns: 'toolbox', defaultValue: 'This post has no pictures or video.' });
    case 'unsupported':
      return t('sd-err-unsupported', { ns: 'toolbox', defaultValue: 'This is not a link to a post.' });
    case 'busy':
      return t('sd-err-busy', { ns: 'toolbox', defaultValue: 'Too many posts at once. Wait a minute, then try again.' });
    case 'connection':
      return t('sd-err-connection', { ns: 'toolbox', defaultValue: 'The connection failed. Check it and try again.' });
    default:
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

/** One picture or video of a post: picked or not, its sizes, and a way to save it alone. */
function Tile({
  entry,
  item,
  index,
  posts,
  onSave,
  busy,
}: {
  entry: PostEntry;
  item: MediaItem;
  index: number;
  posts: SocialPosts;
  onSave: (index: number) => void;
  busy: boolean;
}) {
  const { t } = useTranslation('toolbox');
  const id = useId();
  const n = index + 1;
  const available = item.sources.length > 0;
  const picked = available && (entry.picked[index] ?? false);
  const name =
    item.kind === 'photo'
      ? t('sd-item-picture', { defaultValue: 'Picture {{n}}', n })
      : item.kind === 'gif'
        ? t('sd-item-gif', { defaultValue: 'GIF {{n}}', n })
        : t('sd-item-video', { defaultValue: 'Video {{n}}', n });
  const quality = entry.quality[index] ?? 0;
  return (
    <li className="flex min-w-0 flex-col gap-2">
      <label
        htmlFor={id}
        className={cn(
          'relative block aspect-square overflow-hidden rounded-site bg-site-bg-subtle',
          available && 'cursor-pointer',
          picked && 'outline-2 outline-offset-2 outline-site-text',
        )}
      >
        {item.thumb ? (
          <img src={item.thumb} alt={item.alt} loading="lazy" decoding="async" className={cn('size-full object-cover', !picked && 'opacity-60')} />
        ) : (
          <span className="flex size-full items-center justify-center text-site-text-muted">
            <Images className="size-7" aria-hidden />
          </span>
        )}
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
        {item.kind !== 'photo' && (
          <span className="t-meta absolute bottom-1.5 end-1.5 inline-flex items-center gap-1 rounded-site-sm bg-site-surface px-1.5 py-1 text-site-text">
            <Film className="size-3.5" aria-hidden />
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
          <IconButton icon={Download} label={t('sd-item-save', { defaultValue: 'Save {{name}}', name })} disabled={busy} onClick={() => onSave(index)} />
        </div>
      ) : (
        <p className="t-meta">
          {t('sd-item-kept', { defaultValue: '{{platform}} shows this only in its own app.', platform: PLATFORM_NAME[entry.link.platform] })}
        </p>
      )}
    </li>
  );
}

/** One pasted link: being looked up, not available, or its post split into the items it holds. */
export function PostView({
  entry,
  posts,
  onSave,
  busy,
}: {
  entry: PostEntry;
  posts: SocialPosts;
  onSave: (entry: PostEntry, index: number) => void;
  busy: boolean;
}) {
  const { t } = useTranslation('toolbox');
  const { post } = entry;
  const arrival = useArrival(entry.status !== 'loading');
  const platform = PLATFORM_NAME[entry.link.platform];
  const usable = post?.items.filter((i) => i.sources.length > 0).length ?? 0;
  const all = usable > 0 && entry.picked.filter(Boolean).length === usable;
  return (
    <li className="rule-row flex flex-col gap-3 py-4">
      <div className="flex items-start gap-3">
        <div className="min-w-0 flex-1">
          <p className="t-body truncate font-semibold">
            {post?.author ? <bdi dir="ltr">@{post.author}</bdi> : <bdi dir="ltr">{entry.link.url.replace(/^https:\/\/(?:www\.)?/, '')}</bdi>}
          </p>
          <p className={cn('t-meta', entry.status === 'failed' && 'text-site-danger')} role={entry.status === 'failed' ? 'alert' : undefined}>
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
          {entry.status === 'failed' && entry.reason !== 'unsupported' && (
            <IconButton icon={RotateCcw} label={t('fc-retry', { defaultValue: 'Try again' })} onClick={() => posts.retry(entry.key)} />
          )}
          {post && (
            <IconButton asChild label={t('sd-open-post', { defaultValue: 'Open the post' })}>
              <a href={post.url} target="_blank" rel="noopener noreferrer">
                <ExternalLink aria-hidden />
              </a>
            </IconButton>
          )}
          <IconButton icon={X} label={t('sd-remove-post', { defaultValue: 'Remove this post' })} onClick={() => posts.remove(entry.key)} />
        </div>
      </div>
      {entry.status === 'loading' && (
        <div className="grid grid-cols-2 gap-4 sm:grid-cols-3" aria-hidden>
          <Skeleton className="aspect-square w-full" />
        </div>
      )}
      {post && usable > 1 && (
        <Button
          variant="ghost"
          size="sm"
          className="self-start"
          onClick={() => posts.patch(entry.key, { picked: post.items.map((i) => !all && i.sources.length > 0) })}
        >
          {all ? t('sd-pick-none', { defaultValue: 'Pick none' }) : t('sd-pick-all', { defaultValue: 'Pick all' })}
        </Button>
      )}
      {post && (
        <ul className={cn('grid grid-cols-2 gap-4 sm:grid-cols-3', arrival)}>
          {post.items.map((item, index) => (
            <Tile key={index} entry={entry} item={item} index={index} posts={posts} busy={busy} onSave={(i) => onSave(entry, i)} />
          ))}
        </ul>
      )}
    </li>
  );
}
