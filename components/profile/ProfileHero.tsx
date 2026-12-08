import { useState, type ReactNode } from 'react';
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { ArrowLeft, BadgeCheck, CalendarDays, Link2, MapPin, MessageCircle, ShieldCheck } from 'lucide-react';
import { AutomatedBadge } from '@/components/feed/AutomatedBadge';

import { AchievementBadgeStrip } from '@/components/feed/AchievementBadgeStrip';
import { EmojiText } from '@/components/ui/emoji';
import { StatusBadge } from '@/components/feed/StatusBadge';
import { StatusEditor } from '@/components/feed/StatusEditor';
import { VinylRecord } from '@/components/feed/VinylRecord';
import { AnimatedCount } from '@/components/ui/AnimatedCount';
import { Button } from '@/components/ui/button';
import { ProfileStorefrontStrip } from '@/components/profile/ProfileStorefrontStrip';
import { buildOptimizedUrl } from '@/components/ui/OptimizedImage';
import { safeHref } from '@/lib/url-safety';
import { getFeaturedProfileLink } from '@/lib/profile/featured-links';
import { SITE_URL } from '@/lib/seo';
import { ProfileIdentityExtras } from './plus/ProfileIdentityExtras';
import { PresenceDot } from './PresenceDot';
import { AwayStatusLine } from '@/components/messages/AwayLine';
import { BadgeMark } from '@/components/shop/art/BadgeMark';
import { PetMark } from '@/components/shop/art/PetMark';
import type { ProfileData, ProfileViewerPatch } from './profile-types';
import { ProfileMoreMenu } from './ProfileMoreMenu';
import { ProfileBanner } from './ProfileBanner';
import './profile.css';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';

import { Handle } from '@/components/ui/handle';
import { initialsOf } from '@/components/ui/UserAvatar';
import { isolateText } from '@/lib/i18n/user-text';
const DEFAULT_AVATAR = '/images/social/default_avatar.png';

/**
 * The face: 112px in a pearl ring with a 6px moat, so the ring runs concentric with the picture (Meniscus, profile
 * pool). An equipped avatar frame takes the ring's place in its own colours. With no picture of the person's own (the
 * site's default flower included), their initials on a deeper pool, as every list of people shows them.
 */
function ProfileAvatar({
  image,
  name,
  frame,
}: {
  image: string | null;
  name: string | null;
  frame?: { color?: string; gradient?: string };
}) {
  const { t } = useTranslation('feed');
  const [imgError, setImgError] = useState(false);
  const own = image && image !== DEFAULT_AVATAR && !imgError ? image : null;
  const initials = initialsOf(name ?? '') || 'U';
  return (
    <div
      className={frame ? 'lq-profile__face lq-profile__face--frame' : 'lq-profile__face lq-pearl'}
      style={frame ? { background: frame.gradient ?? frame.color } : undefined}
    >
      {own ? (
        <img
          src={buildOptimizedUrl(own, 224, 112)}
          alt={name || t('user', { defaultValue: 'User' })}
          width={112}
          height={112}
          decoding="async"
          className="lq-profile__pic"
          onError={() => setImgError(true)}
        />
      ) : (
        <span className="lq-profile__pic lq-initials" role="img" aria-label={name || t('user', { defaultValue: 'User' })}>
          {initials}
        </span>
      )}
    </div>
  );
}

function IdentityBadges({ profile }: { profile: ProfileData }) {
  const { t } = useTranslation('feed');
  return (
    <>
      <BadgeMark
        badge={profile.cosmetics?.badge}
        size={24}
        title={t('equipped-badge', { defaultValue: 'Equipped badge' })}
        className="shrink-0"
      />
      {profile.isVerified ? (
        <BadgeCheck
          className="size-5 shrink-0 text-site-success"
          aria-label={t('verified', { defaultValue: 'Verified' })}
        />
      ) : null}
      {profile.isAdmin ? (
        <ShieldCheck
          className="size-5 shrink-0 text-site-accent"
          aria-label={t('admin', { defaultValue: 'Admin' })}
        />
      ) : null}
      {profile.isBot ? (
        <AutomatedBadge
          className="size-5"
          tip={t('bot-account-hint', {
            defaultValue: 'Automated account — its posts are AI-generated.',
          })}
        />
      ) : null}
    </>
  );
}

export interface ProfileHeroProps {
  profile: ProfileData;
  displayName: string | null | undefined;
  displayImage: string | null | undefined;
  signedIn: boolean;
  isPlaying: boolean;
  membershipBusy: boolean;
  messageSending: boolean;
  messageError: string | null;
  onTogglePlay: () => void;
  onEdit: () => void;
  onFollow: () => void;
  onMessage: () => void;
  onTip: () => void;
  onGift: () => void;
  onJoinMembership: () => void;
  onShowSocial: (type: 'followers' | 'following') => void;
  onShowAchievements: () => void;
  /** The profile menu changed the viewer's mute or block of this account (the page's copy of the profile follows). */
  onViewerChange?: (patch: ProfileViewerPatch) => void;
  /** The posting activity: the pool's last row, under a rule, so the tab track keeps its 24px of clear ground. */
  activity?: ReactNode;
}

/** A public count. It opens its list only when `onOpen` is given: a viewer who may not browse the list sees the number as text. */
function SocialCount({
  value,
  label,
  format,
  onOpen,
}: {
  value: number;
  label: string;
  format: (n: number) => string;
  onOpen?: () => void;
}) {
  const body = (
    <>
      <AnimatedCount value={value} format={format} className="font-semibold text-site-text" />{' '}
      <span className="text-site-text-muted">{label}</span>
    </>
  );
  return onOpen ? (
    <button type="button" onClick={onOpen} className="lq-profile__count text-start">
      {body}
    </button>
  ) : (
    <span>{body}</span>
  );
}

export function ProfileHero({
  profile,
  displayName,
  displayImage,
  signedIn,
  isPlaying,
  membershipBusy,
  messageSending,
  messageError,
  onTogglePlay,
  onEdit,
  onFollow,
  onMessage,
  onTip,
  onGift,
  onJoinMembership,
  onShowSocial,
  onShowAchievements,
  onViewerChange,
  activity,
}: ProfileHeroProps) {
  const fmt = useLocaleFormat();
  const { t } = useTranslation('feed');
  const name = displayName || profile.username || t('user', { defaultValue: 'User' });
  // The banner box holds the uploaded picture; without one, the equipped banner cosmetic, or else the equipped theme's
  // backdrop. Steel phase 5 dropped the element that drew this value and left the line that computed it.
  const headerBackdrop = profile.cosmetics?.banner?.gradient ?? profile.cosmetics?.theme?.gradient;
  const joined = fmt.date(new Date(profile.createdAt), { month: 'long', year: 'numeric' });
  const shareUrl = `${SITE_URL}/u/${profile.handle || profile.id}`;
  // A link the site pins to this profile, distinct from the owner-editable
  // `profile.links`. Null for everyone who isn't in the registry.
  const featuredLink = getFeaturedProfileLink(profile.handle);
  const progress = profile.tipGoal
    ? Math.min(100, ((profile.tipsThisMonth ?? 0) / profile.tipGoal) * 100)
    : 0;

  const nameStyle = profile.cosmetics?.nameColor?.gradient
    ? {
        background: profile.cosmetics.nameColor.gradient,
        WebkitBackgroundClip: 'text',
        backgroundClip: 'text',
        color: 'transparent',
      }
    : profile.cosmetics?.nameColor?.color
      ? { color: profile.cosmetics.nameColor.color }
      : undefined;
  const count = (n: number) => fmt.number(n);

  // Meniscus, profile (docs/design-language.md section 11): one pool holds the person. The face in its pearl ring and
  // the name beside it (the share card and link copy at the row's end), then the bio, the facts, the counts as one plain
  // tabular line, and the actions: Follow is the page's one ink droplet, Message a quiet pill, the rest round icon acts.
  // What the person has added (status, links, badges, shop, membership) follows inside the pool, quieter.
  return (
    <>
    {/* The page's bar (the mock's): the way back, and at its end the one "…" that holds every other act. */}
    <div className="lq-profile-bar">
      <Link
        to="/"
        className="page-heading__back"
        onClick={(e) => {
          // Back where the reader came from when there is somewhere on the site to go back to; else Home.
          if (window.history.length > 1) {
            e.preventDefault();
            window.history.back();
          }
        }}
      >
        <ArrowLeft aria-hidden />
        <span>{t('back', { defaultValue: 'Back' })}</span>
      </Link>
      <ProfileMoreMenu
        profile={profile}
        name={name}
        shareUrl={shareUrl}
        signedIn={signedIn}
        onTip={onTip}
        onGift={onGift}
        onChange={onViewerChange}
      />
    </div>
    <header className="profile-head lq-profile">
      {profile.bannerUrl || headerBackdrop ? (
        <ProfileBanner src={profile.bannerUrl} backdrop={headerBackdrop} className="profile-head__banner" />
      ) : null}

      <div className="lq-profile__id">
        <div className="relative shrink-0">
          <ProfileAvatar image={displayImage ?? null} name={name} frame={profile.cosmetics?.avatarFrame} />
          {profile.presence ? (
            <PresenceDot presence={profile.presence} className="lq-profile__presence absolute" />
          ) : null}
        </div>
        <div className="min-w-0 flex-1">
          <div className="flex min-w-0 items-center gap-2">
            <h1 dir="auto" className="lq-profile__name" style={nameStyle}>
              <EmojiText>{name}</EmojiText>
            </h1>
            <IdentityBadges profile={profile} />
            {/* The equipped pet sits after the name and its badges, in the row, not on the avatar's edge. */}
            <PetMark
              pet={profile.cosmetics?.pet}
              size={28}
              title={t('equipped-pet', { defaultValue: 'Equipped pet' })}
              className="pointer-events-none shrink-0"
            />
          </div>
          {profile.handle || profile.followsYou ? (
            <p className="lq-profile__handle">
              {profile.handle ? <Handle handle={profile.handle} /> : null}
              {profile.handle && profile.followsYou ? <span aria-hidden> · </span> : null}
              {profile.followsYou ? <span>{t('follows-you', { defaultValue: 'Follows you' })}</span> : null}
            </p>
          ) : null}
          {profile.isOwnProfile ? null : <AwayStatusLine userId={profile.id} context="profile" />}
        </div>
        {profile.profileSongSpotifyId && profile.profileSongAlbumArt ? (
        <div className="lq-profile__tools">
          {profile.profileSongSpotifyId && profile.profileSongAlbumArt ? (
            <VinylRecord
              albumArt={profile.profileSongAlbumArt}
              title={profile.profileSongTitle ?? t('unknown', { defaultValue: 'Unknown' })}
              artist={profile.profileSongArtist ?? t('unknown', { defaultValue: 'Unknown' })}
              isPlaying={isPlaying}
              onToggle={onTogglePlay}
            />
          ) : null}
        </div>
        ) : null}
      </div>

      {profile.bio ? (
        <p dir="auto" className="lq-profile__bio">
          <EmojiText>{profile.bio}</EmojiText>
        </p>
      ) : profile.isOwnProfile ? (
        <div className="mt-4">
          <Button variant="ghost" size="sm" onClick={onEdit}>
            {t('add-profile-bio', {
              defaultValue: 'Add a bio so people know what you make and love.',
            })}
          </Button>
        </div>
      ) : null}

      <ProfileIdentityExtras profile={profile} name={name} />

      <div className="lq-profile__facts">
        {profile.location ? (
          <span className="inline-flex min-w-0 items-center gap-1.5">
            <MapPin aria-hidden className="size-4 shrink-0" />
            <EmojiText>{profile.location}</EmojiText>
          </span>
        ) : null}
        {profile.website ? (
          <span className="inline-flex min-w-0 items-center gap-1.5">
            <Link2 aria-hidden className="size-4 shrink-0" />
            <a
              href={safeHref(profile.website)}
              target="_blank"
              rel="noopener noreferrer"
              className="max-w-64 truncate text-site-accent"
            >
              <bdi>{profile.website.replace(/^https?:\/\//, '').replace(/\/$/, '')}</bdi>
            </a>
          </span>
        ) : null}
        <span className="inline-flex items-center gap-1.5">
          <CalendarDays aria-hidden className="size-4 shrink-0" />
          {/* The date is isolated, so an Arabic month in an English fallback sentence keeps its own order. */}
          <span dir="auto">{t('joined-date', { date: isolateText(joined), defaultValue: 'Joined {{date}}' })}</span>
        </span>
      </div>

      <div className="lq-profile__stats" aria-label={t('profile-stats', { defaultValue: 'Profile stats' })}>
        <SocialCount
          value={profile.followerCount}
          label={t('followers-count-label', {
            count: profile.followerCount,
            defaultValue_one: 'Follower',
            defaultValue: 'Followers',
          })}
          format={count}
          onOpen={profile.canSeeFollowLists === false ? undefined : () => onShowSocial('followers')}
        />
        <SocialCount
          value={profile.followingCount}
          label={t('following-label', { defaultValue: 'Following' })}
          format={count}
          onOpen={profile.canSeeFollowLists === false ? undefined : () => onShowSocial('following')}
        />
        <span>
          <AnimatedCount value={profile.rmharkCount} format={count} className="font-semibold text-site-text" />{' '}
          <span className="text-site-text-muted">{t('rmharks-count-label', {
              count: profile.rmharkCount,
              defaultValue_one: 'RMHark',
              defaultValue: 'RMHarks',
            })}</span>
        </span>
      </div>

      <div className="lq-profile__actions">
        {profile.isOwnProfile ? (
          <Button variant="default" onClick={onEdit}>
            {t('edit-profile', { defaultValue: 'Edit profile' })}
          </Button>
        ) : signedIn ? (
          <>
            {/* The two choices most people make (Hick): Follow, the page's one ink droplet until you follow, and
                Message, a quiet pill. Every other act is a named row in the "…" above the pool. */}
            <Button
              variant={profile.isFollowing ? 'default' : 'primary'}
              onClick={onFollow}
              aria-pressed={profile.isFollowing}
            >
              {profile.isFollowing
                ? t('following', { defaultValue: 'Following' })
                : t('follow', { defaultValue: 'Follow' })}
            </Button>
            <Button variant="default" onClick={onMessage} loading={messageSending}>
              <MessageCircle aria-hidden />
              {t('message', { defaultValue: 'Message' })}
            </Button>
          </>
        ) : (
          <Button asChild variant="primary">
            <Link to="/login" search={{ callbackURL: `/u/${profile.handle || profile.id}` }}>
              {t('sign-in-to-follow', { defaultValue: 'Sign in to follow' })}
            </Link>
          </Button>
        )}
      </div>

      {messageError ? (
        <p role="alert" className="t-body mt-3 text-site-danger">
          {messageError}
        </p>
      ) : null}

      {profile.isOwnProfile || profile.status ? (
        <div className="mt-4">
          {profile.isOwnProfile ? (
            <StatusEditor initial={profile.status ?? null} />
          ) : (
            <StatusBadge status={profile.status!} />
          )}
        </div>
      ) : null}

      {featuredLink || profile.links?.length ? (
        <p
          className="lq-profile__links"
          aria-label={t('profile-links', { defaultValue: 'Profile links' })}
        >
          {featuredLink ? (
            <Link to={featuredLink.to} className="max-w-48 truncate text-site-accent">
              {featuredLink.label}
            </Link>
          ) : null}
          {profile.links?.map((link, index) => (
            <a
              key={`${link.url}-${index}`}
              href={safeHref(link.url)}
              target="_blank"
              rel="noopener noreferrer"
              className="max-w-48 truncate text-site-accent"
            >
              {link.label}
            </a>
          ))}
        </p>
      ) : null}

      <div className="mt-3">
        <AchievementBadgeStrip
          userId={profile.id}
          initial={profile.achievementStrip}
          onShowAll={onShowAchievements}
        />
      </div>

      <ProfileStorefrontStrip
        userKey={profile.handle || profile.id}
        isOwnProfile={!!profile.isOwnProfile}
      />

      {profile.membershipPriceCoins && profile.membershipPriceCoins > 0 ? (
        <section className="profile-head__block" aria-labelledby="profile-membership-title">
          <h2 id="profile-membership-title" className="t-label">
            {t('creator-membership', { defaultValue: 'Creator membership' })}
          </h2>
          {profile.isOwnProfile ? (
            <p className="t-body mt-1 text-site-text-muted">
              {t('creator-member-summary', {
                count: profile.memberCount ?? 0,
                price: profile.membershipPriceCoins,
                defaultValue_one: '{{count}} member · {{price}} coins/month', defaultValue: '{{count}} members · {{price}} coins/month',
              })}
            </p>
          ) : profile.isMember ? (
            <p className="t-body mt-1 font-semibold">
              {t('you-are-a-member', { defaultValue: "You're a member" })}
            </p>
          ) : (
            <>
              <p className="t-body mt-1 text-site-text-muted">
                {t('membership-pitch', {
                  price: profile.membershipPriceCoins,
                  count: Number(profile.membershipPriceCoins), defaultValue_one: 'Support this creator for {{price}} coin/month.', defaultValue: 'Support this creator for {{price}} coins/month.',
                })}
              </p>
              <Button
                variant="default"
                className="mt-2"
                loading={membershipBusy}
                disabled={!signedIn}
                onClick={onJoinMembership}
              >
                {t('become-a-member', { defaultValue: 'Become a member' })}
              </Button>
            </>
          )}
        </section>
      ) : null}

      {profile.tipGoal && profile.tipGoal > 0 ? (
        <section className="profile-head__block" aria-labelledby="profile-tip-goal-title">
          <div className="flex items-baseline justify-between gap-3">
            <h2 id="profile-tip-goal-title" className="t-label">
              {profile.tipGoalLabel || t('tip-goal', { defaultValue: 'Tip goal' })}
            </h2>
            <span className="t-meta tabular-nums">
              {fmt.number((profile.tipsThisMonth ?? 0))} / {fmt.number(profile.tipGoal)}
            </span>
          </div>
          <div
            className="mt-2 h-1 rounded-site-sm bg-site-border"
            role="progressbar"
            aria-valuemin={0}
            aria-valuemax={100}
            aria-valuenow={Math.round(progress)}
          >
            <div
              className="h-full rounded-site-sm bg-site-text"
              style={{ inlineSize: `${progress}%` }}
            />
          </div>
        </section>
      ) : null}

      {activity}
    </header>
    </>
  );
}
