import { useTranslation } from 'react-i18next';
import { Eye, LockKeyhole } from 'lucide-react';
import { Label } from '@/components/ui/label';
import { Select } from '@/components/ui/select';
import { Switch } from '@/components/ui/switch';
import { DmRequestsSwitch } from './DmRequestsSwitch';
import { FollowListSection } from './FollowListSection';

export function PrivacySection({
  showLikes,
  onShowLikesChange,
  dmPrivacy,
  onDmPrivacyChange,
  followListVisibility,
  onFollowListVisibilityChange,
  dmRequests,
  onDmRequestsChange,
}: {
  showLikes: boolean;
  onShowLikesChange: (value: boolean) => void;
  dmPrivacy: string;
  onDmPrivacyChange: (value: string) => void;
  followListVisibility: string;
  onFollowListVisibilityChange: (value: string) => void;
  dmRequests: boolean;
  onDmRequestsChange: (value: boolean) => void;
}) {
  const { t } = useTranslation('feed');
  return (
    <div role="tabpanel" className="space-y-4">
      <section className="py-5">
        <div className="flex items-center justify-between gap-4">
          <div className="flex min-w-0 items-start gap-3">
            <span className="flex size-9 shrink-0 items-center justify-center rounded-full bg-site-bg-subtle text-site-accent">
              <Eye className="size-4" aria-hidden />
            </span>
            <div>
              <Label htmlFor="profile-show-likes">
                {t('show-liked-posts', { defaultValue: 'Show liked posts' })}
              </Label>
            </div>
          </div>
          <Switch
            id="profile-show-likes"
            checked={showLikes}
            onCheckedChange={onShowLikesChange}
          />
        </div>
      </section>

      <section className="py-5">
        <div className="mb-4 flex items-start gap-3">
          <span className="flex size-9 shrink-0 items-center justify-center rounded-full bg-site-bg-subtle text-site-accent">
            <LockKeyhole className="size-4" aria-hidden />
          </span>
          <div>
            <h3 className="font-semibold text-site-text">
              {t('direct-messages', { defaultValue: 'Direct messages' })}
            </h3>
          </div>
        </div>
        <Label htmlFor="profile-dm-privacy">
          {t('dm-privacy-label', { defaultValue: 'Who can message you' })}
        </Label>
        <Select
          id="profile-dm-privacy"
          value={dmPrivacy}
          onChange={(event) => onDmPrivacyChange(event.target.value)}
          className="mt-2"
        >
          <option value="EVERYONE">{t('dm-everyone', { defaultValue: 'Everyone' })}</option>
          <option value="FOLLOWERS">
            {t('dm-followers', { defaultValue: 'People I follow' })}
          </option>
          <option value="NONE">{t('dm-none', { defaultValue: 'Nobody' })}</option>
        </Select>
        <DmRequestsSwitch
          dmPrivacy={dmPrivacy}
          checked={dmRequests}
          onChange={onDmRequestsChange}
        />
      </section>

      <FollowListSection
        value={followListVisibility}
        onChange={onFollowListVisibilityChange}
      />
    </div>
  );
}
