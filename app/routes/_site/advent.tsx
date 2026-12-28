import { createFileRoute } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { PageLayout } from '@/components/feed/PageLayout';
import AdventCalendar from '@/components/gifting/AdventCalendar';
import { Gift } from 'lucide-react';
import { SignedOutPrompt } from '@/components/ui/signed-out-prompt';
import { useSession } from '@/components/Providers';
import { noindexHead } from '@/lib/seo';

export const Route = createFileRoute('/_site/advent')({
  head: () => noindexHead('Advent Calendar', 'One door a day from December 1 to the 24th. Open today\'s for coins, and see the doors you have opened.'),
  component: AdventPage,
});

function AdventPage() {
  const { t } = useTranslation('f-gifting');
  const { data: session } = useSession();
  return (
    <PageLayout
      title={t('advent-title', { defaultValue: 'Advent calendar' })}
    >
      {session?.user ? (
        <div className="pt-2 pb-12">
          <AdventCalendar />
        </div>
      ) : (
        <SignedOutPrompt
          icon={Gift}
          title={t('advent-signin', { defaultValue: 'Sign in to open your doors.' })}
          callbackURL="/advent"
        />
      )}
    </PageLayout>
  );
}
