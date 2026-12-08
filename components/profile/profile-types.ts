import type { ProfilePresence } from '@/lib/presence-types';
import type { AchievementStripData } from '@/lib/achievements/strip';
import type { ProfileModule } from '@/lib/profile/modules';
import type { UserStatus } from '@/lib/profile/status';

/** What the profile menu changed about the viewer's relation to the account (mute and block). */
export interface ProfileViewerPatch {
  viewerHasMuted?: boolean;
  viewerHasBlocked?: boolean;
}

export interface ProfileData {
  id: string;
  /**
   * The header's achievement strip, when the server sent it with the page
   * (profile route loader). Absent on client refetches; the strip then fetches
   * its own.
   */
  achievementStrip?: AchievementStripData;
  /**
   * Posts per day for the activity heatmap, when the server sent it with the page (profile route loader), so the grid
   * is in the first paint instead of arriving above the tab bar. Absent on client refetches; the heatmap fetches it.
   */
  activity?: { days: Record<string, number>; total: number } | null;
  name: string | null;
  username: string | null;
  handle: string | null;
  image: string | null;
  isVerified: boolean;
  isAdmin: boolean;
  /** Synthetic account posted by the bot-worker, not a person. */
  isBot?: boolean;
  createdAt: string;
  bio: string | null;
  location: string | null;
  website: string | null;
  links?: {
    label: string;
    url: string;
  }[];
  bannerUrl?: string | null;
  showLikes: boolean;
  /** Owner only: show supporter marks on replies under own posts (older payloads omit it; default on). */
  showSupporterMarks?: boolean;
  /** Plan U15 — 'off' | 'following' | 'everyone'. Older payloads omit it. */
  guestbookMode?: string;
  /** G1 — true only on the owner's opted-in birthday. */
  birthdayToday?: boolean;
  dmPrivacy: string;
  /** Whether this member takes message requests when DM privacy refuses a sender (owner only; older payloads omit it). */
  dmRequests?: boolean;
  /** Who may browse the followers and following lists: 'everyone' | 'mutuals' | 'me'. */
  followListVisibility?: string;
  /** Whether this viewer may open the lists; the counts are public regardless. Older payloads omit it. */
  canSeeFollowLists?: boolean;
  profileSongSpotifyId: string | null;
  profileSongTitle: string | null;
  profileSongArtist: string | null;
  profileSongPreviewUrl: string | null;
  profileSongAlbumArt: string | null;
  status?: UserStatus | null;
  modules?: ProfileModule[];
  /** P05 identity extras — absent on older payloads. */
  pronouns?: string | null;
  timezone?: string | null;
  pronunciationUrl?: string | null;
  followerCount: number;
  followingCount: number;
  rmharkCount: number;
  isFollowing: boolean;
  /** This person follows the viewer. Optional: a profile from an older payload has no such field. */
  followsYou?: boolean;
  /** The viewer has an active mute on this account (the profile menu reads "Unmute"). Older payloads omit it. */
  viewerHasMuted?: boolean;
  /** The viewer has blocked this account (the profile menu reads "Unblock"). Older payloads omit it. */
  viewerHasBlocked?: boolean;
  isOwnProfile: boolean;
  handleCooldownMs?: number;
  hasCustomAvatar?: boolean;
  coins: number;
  isOnline?: boolean;
  /** The presence dot on the profile head (lib/presence-types.ts). */
  presence?: ProfilePresence;
  tipGoal?: number | null;
  tipGoalLabel?: string | null;
  tipsThisMonth?: number;
  membershipPriceCoins?: number | null;
  memberCount?: number;
  isMember?: boolean;
  cosmetics?: {
    nameColor?: {
      color?: string;
      gradient?: string;
    };
    avatarFrame?: {
      color?: string;
      gradient?: string;
    };
    badge?: {
      emoji?: string;
    };
    banner?: {
      gradient?: string;
    };
    pet?: {
      emoji?: string;
    };
    theme?: {
      id: string;
      accent?: string;
      accentHover?: string;
      accentFg?: string;
      accentDim?: string;
      gradient?: string;
    };
  };
}
