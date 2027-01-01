/**
 * Admin Dashboard Route
 */

import { AdminReleaseNotesLink } from '@/components/devplatform/AdminReleaseNotesLink';
import { AdminSafetyLink } from '@/components/safety/AdminSafetyLink';
import { useTranslation } from 'react-i18next';
import { createFileRoute } from '@tanstack/react-router';
import { AdminFeedbackCard } from '@/components/feedback/AdminFeedbackCard';
import { AdminHubCard } from '@/components/admin/AdminHubCard';
import { LookupField } from '@/components/admin/LookupField';
import { AdminBody } from '@/components/admin/AdminBody';
import { Badge } from '@/components/ui/badge';
import { PageLayout } from '@/components/feed/PageLayout';
import { useAdminReviewCount } from '@/hooks/useAdminReviewCount';
import { AdminQotdLink } from '@/components/posts-plus/AdminQotdLink';
import { AdminDelightLink } from '@/components/delight/AdminDelightLink';
import { AdminCanvasLink } from '@/components/canvas/admin/AdminCanvasLink';
import { AdminChallengeLink } from '@/components/admin/studio-challenges/AdminChallengeLink';
import { AdminReadingLink } from '@/components/reading/admin/AdminReadingLink';
import { InsightsLink } from '@/components/admin/InsightsLink';
import { PerformanceLink } from '@/components/admin/PerformanceLink';
import { GameReportsLink } from '@/components/admin/GameReportsLink';
import { DeepseekLink } from '@/components/admin/DeepseekLink';
import { OncallLink } from '@/components/admin/OncallLink';
import { AdminMedSchoolsLink } from '@/components/admin/medschools/AdminMedSchoolsLink';

export const Route = createFileRoute('/_site/admin/')({
  head: () => ({
    meta: [{ title: 'Admin Dashboard | RMH Studios' }],
  }),
  component: AdminDashboardPage,
});

function AdminDashboardPage() {
  const { t } = useTranslation('admin');
  // The ranked-pool card's strings live with the rest of Slice It's catalogue
  // rather than in `admin`, so the game's vocabulary ("ranked pool", "chart")
  // is translated once, in the namespace that already defines it.
  const { t: tSlice } = useTranslation('r-slice-it');
  // The dashboard is admin-gated (beforeLoad), so the viewer is always an admin.
  const { counts } = useAdminReviewCount(true);
  return (
    <PageLayout
      title={t('admin-dashboard', { defaultValue: 'Admin Dashboard' })}
      backTo="/"
    >
      <AdminBody>
        <LookupField />
        <ul className="rule-cells" data-columns={2}>
          <AdminHubCard
            to="/admin/users"
            title={t('users-title', { defaultValue: 'Users' })}
          />

          <AdminHubCard
            to="/admin/user-builds"
            title={t('user-builds-title', { defaultValue: 'All User Builds' })}
          />

          <AdminHubCard
            to="/admin/blog"
            title={t('blog-title', { defaultValue: 'Manage Blog Posts' })}
          />

          <AdminHubCard
            to="/admin/reports"
            title={t('moderation-queue-title', { defaultValue: 'Moderation Queue' })}
            badge={
              counts.reports > 0 ? (
                <Badge variant="danger" icon={false}>
                  {counts.reports}
                </Badge>
              ) : undefined
            }
          />

          <AdminHubCard
            to="/admin/email"
            title={t('email-title', { defaultValue: 'Email' })}
          />

          <AdminHubCard
            to="/admin/economy"
            title={t('economy-title', { defaultValue: 'Coin Economy' })}
            description={t('economy-card-description', {
              defaultValue:
                'Coins created versus destroyed, total float, and holder concentration. Watch the sink ratio for inflation.',
            })}
          />

          <AdminHubCard
            to="/admin/census"
            title={t('census-title', { defaultValue: 'Census' })}
            description={t('census-card-description', {
              defaultValue:
                'Every table with its rows and signs of writes, and every game and app with its 30-day actives. Live, plus one stored snapshot a month.',
            })}
          />

          <AdminHubCard
            to="/admin/appeals"
            title={t('appeals-title', { defaultValue: 'Strike Appeals' })}
            description={t('appeals-description', {
              defaultValue:
                'Users contesting a strike. Overturn to void the strike and lift any ban it triggered, or uphold it with a note.',
            })}
            badge={
              counts.appeals > 0 ? (
                <Badge variant="danger" icon={false}>
                  {counts.appeals}
                </Badge>
              ) : undefined
            }
          />

          <AdminHubCard
            to="/admin/emoji-packs"
            title={t('emoji-packs-review-title', { defaultValue: 'Emoji Pack Review' })}
            description={t('emoji-packs-review-description', {
              defaultValue:
                'Approve or remove new and edited emoji and sticker packs before other people can install them.',
            })}
            badge={
              counts.emojiPacks > 0 ? (
                <Badge variant="danger" icon={false}>
                  {counts.emojiPacks}
                </Badge>
              ) : undefined
            }
          />

          <AdminHubCard
            to="/admin/market"
            title={t('market-review-title', { defaultValue: 'Marketplace Review' })}
            description={t('market-review-card-description', {
              defaultValue:
                'Listings held after a buy far above the usual price. Release them back to sale, or cancel and return the item.',
            })}
            badge={
              counts.market > 0 ? (
                <Badge variant="danger" icon={false}>
                  {counts.market}
                </Badge>
              ) : undefined
            }
          />

          <AdminHubCard
            to="/admin/security-reports"
            title={t('security-reports-title', { defaultValue: 'Security Reports' })}
          />

          <AdminHubCard
            to="/admin/library-quota"
            title={t('library-quota-title', { defaultValue: 'Library Upload Appeals' })}
          />

          <AdminHubCard
            to="/admin/library-storage"
            title={t('library-storage-title', { defaultValue: 'Library Storage Health' })}
            description={t('library-storage-description', {
              defaultValue:
                'Check whether library uploads use durable object storage, and list any books whose file is missing.',
            })}
          />

          <AdminHubCard
            to="/admin/blog"
            title={t('announcements-sitewide-title', { defaultValue: 'Announcements' })}
            description={t('announcements-sitewide-description', {
              defaultValue:
                'Announce a blog post sitewide: it pops up once for every visitor and is pinned at the top of the feed.',
            })}
          />

          <AdminReleaseNotesLink />

          <AdminHubCard
            to="/admin/predictions"
            title={t('predictions-title', { defaultValue: 'Prediction Markets' })}
          />

          <InsightsLink />

          <GameReportsLink />

          <PerformanceLink />

          <DeepseekLink />

          <OncallLink />

          <AdminHubCard
            to="/admin/bots"
            title={t('bots-title', { defaultValue: 'AI Bots' })}
          />

          <AdminHubCard
            to="/admin/analytics"
            title={t('analytics-title', { defaultValue: 'Analytics' })}
          />

          <AdminHubCard
            to="/admin/rideshare"
            title={t('rideshare-title', { defaultValue: 'Rideshare Applications' })}
          />

          <AdminHubCard
            to="/admin/albums"
            title={t('albums-title', { defaultValue: 'Library Albums' })}
          />

          <AdminHubCard
            to="/admin/slice-it"
            title={tSlice('admin-rank-card-title', { defaultValue: 'Slice It Ranked Pool' })}
            description={tSlice('admin-rank-card-description', {
              defaultValue:
                "Review charts that passed the automatic qualification gate and promote them into the ranked pool, or take one back out. Only ranked charts feed players' skill ratings.",
            })}
          />

          <AdminHubCard
            to="/admin/slice-it-content"
            title={tSlice('admin-content-card-title', {
              defaultValue: 'Slice It Content & Storage',
            })}
            description={tSlice('admin-content-card-description', {
              defaultValue:
                'Quota headroom, upload rate, charts whose telemetry says they generated badly, and storage objects no song points at.',
            })}
          />

          <AdminHubCard
            to="/admin/audit"
            title={t('audit-log-title', { defaultValue: 'Audit Log' })}
          />

          <AdminHubCard
            to="/admin/flags"
            title={t('flags-card-title', { defaultValue: 'Feature flags' })}
          />

          <AdminSafetyLink />
          <AdminQotdLink />
          <AdminDelightLink />
          <AdminCanvasLink />
          <AdminChallengeLink />
          <AdminReadingLink />
          <AdminMedSchoolsLink />
          {/* Sprint 05 admin tools (docs/autonomous/sprint-05/plan.md §Anchors) */}
          {/* s05-02 admin-jobs */}
          <AdminHubCard
            to="/admin/jobs"
            title={t('card-title', { ns: 'admin-jobs', defaultValue: 'Background jobs' })}
          />

          {/* s05-03 admin-outbox */}
          <AdminHubCard
            to="/admin/outbox"
            title={t('card-title', { ns: 'admin-outbox', defaultValue: 'Outbox' })}
            description={t('card-description', {
              ns: 'admin-outbox',
              defaultValue: 'Events that gave up delivering: read the error, requeue or discard.',
            })}
          />

          {/* s05-10 admin-lookup */}
          <AdminHubCard
            to="/admin/lookup"
            title={t('card-title', { ns: 'admin-lookup', defaultValue: 'Lookup' })}
          />

          {/* Sprint 06 admin tools */}
          {/* s06-05 feedback-inbox */}
          <AdminFeedbackCard />

          {/* Sprint 07 admin tools */}
          {/* s07-13 admin-batch-lookup */}

          {/* Sprint 08 admin tools */}
          {/* s08-08 admin-api-oversight */}
          <AdminHubCard
            to="/admin/api-keys"
            title={t('card-title', { ns: 'admin-api-oversight', defaultValue: 'API keys' })}
          />

          {/* s08-18 admin-spam-sweep */}
          <AdminHubCard
            to="/admin/sweeps"
            title={t('card-title', { ns: 'admin-spam-sweep', defaultValue: 'Spam sweeps' })}
            description={t('card-description', {
              ns: 'admin-spam-sweep',
              defaultValue: 'Remove a spam account\'s recent posts and replies in one step, and undo it.',
            })}
          />

          {/* Sprint 09 admin tools */}
          {/* s09-12 media-sweep */}
          <AdminHubCard
            to="/admin/media-sweep"
            title={t('card-title', { ns: 'media-sweep', defaultValue: 'Media sweep' })}
            description={t('card-description', {
              ns: 'media-sweep',
              defaultValue: 'Uploads nobody uses, removed from storage. Preview what a run would delete, then run it.',
            })}
          />

          {/* Sprint 10 admin tools */}
          {/* s10-16 speedrun-queue */}
          <AdminHubCard
            to="/admin/speedruns"
            title={t('card-title', { ns: 'speedrun-queue', defaultValue: 'Speedrun review' })}
          />

          {/* s10-15 admin-webhooks */}
          <AdminHubCard
            to="/admin/webhooks"
            title={t('card-title', { ns: 'admin-webhooks', defaultValue: 'Webhooks' })}
          />

          {/* s10-17 admin-communities */}
          <AdminHubCard
            to="/admin/communities"
            title={t('card-title', { ns: 'admin-communities', defaultValue: 'Communities' })}
          />

          {/* Sprint 12 admin tools */}
          {/* s12-14 admin-deletions */}
          <AdminHubCard
            to="/admin/deletions"
            title={t('card-title', { ns: 'admin-deletions', defaultValue: 'Account deletions' })}
            description={t('card-description', {
              ns: 'admin-deletions',
              defaultValue:
                'Accounts waiting out their grace period, deletions that are overdue or failing, and a way to try an overdue one again.',
            })}
          />

          {/* s14-06 puzzle-reports */}
          <AdminHubCard
            to="/admin/daily-puzzles"
            title={t('card-title', { ns: 'puzzle-reports', defaultValue: 'Daily puzzles' })}
          />
        </ul>
      </AdminBody>
    </PageLayout>
  );
}
